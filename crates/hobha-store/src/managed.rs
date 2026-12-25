//! A Postgres that Hobha starts and stops itself, so that nobody has to install one (PRD section 4.3).
//!
//! The data is never deleted or made again here, whatever goes wrong. Postgres can outlive an app that
//! was killed, so each start first looks for one that was left behind.

use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use sqlx::postgres::{PgConnectOptions, PgSslMode};
use sqlx::{Connection, PgConnection};
use tokio::process::Command;
use tokio::time::{Instant, sleep, timeout};

/// The data of one major version cannot be read by another (M10.2).
const MAJOR: &str = "18";
const USER: &str = "postgres";
const DATABASE: &str = "hobha";
/// Recovering after a crash can take a while.
const START_LIMIT: Duration = Duration::from_secs(60);
const CONNECT_LIMIT: Duration = Duration::from_secs(5);
/// How long a process that was left behind may take to answer, or to disappear.
const LEFTOVER_LIMIT: Duration = Duration::from_secs(10);
const RETRY: Duration = Duration::from_millis(100);

/// Error codes of Postgres.
const NOT_READY_YET: &str = "57P03";
const WRONG_PASSWORD: &str = "28P01";

#[derive(Debug, thiserror::Error)]
pub enum ManagedError {
    #[error("Hobha is already open")]
    AlreadyOpen,
    #[error("the Postgres programs are missing. They should be in {0}")]
    ProgramsMissing(PathBuf),
    #[error("the saved password does not open the database")]
    WrongPassword,
    #[error("this Hobha needs Postgres {MAJOR}, but found version {0}")]
    WrongVersion(String),
    /// With the end of the log, which explains it.
    #[error("{what}\n{log}")]
    Failed { what: &'static str, log: String },
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// A running Postgres. Call `stop` when done with it.
pub struct ManagedPostgres {
    folders: Folders,
    port: u16,
    password: String,
    stopped: bool,
    /// Held as long as this exists, so that a second Hobha does not touch the same data.
    _lock: File,
}

#[derive(Clone)]
struct Folders {
    programs: PathBuf,
    home: PathBuf,
}

/// What `postmaster.pid` says about a Postgres that was left behind.
struct Leftover {
    port: u16,
}

impl ManagedPostgres {
    /// Is there a database in this folder already? If so, `start` needs the password it was made with.
    #[must_use]
    pub fn exists(home: &Path) -> bool {
        data_folder(home).exists()
    }

    /// Starts Postgres, whatever state the last run left it in, and creates the database the first time.
    ///
    /// `programs` holds Postgres's own `bin`, `lib` and `share`. Everything else goes into `home`. The
    /// password may only have letters and digits.
    pub async fn start(
        programs: &Path,
        home: &Path,
        password: &str,
    ) -> Result<ManagedPostgres, ManagedError> {
        assert!(
            !password.is_empty() && password.bytes().all(|b| b.is_ascii_alphanumeric()),
            "it becomes part of an address"
        );
        let folders = Folders {
            programs: std::path::absolute(programs)?,
            home: std::path::absolute(home)?,
        };
        if !folders.program("pg_ctl").exists() {
            return Err(ManagedError::ProgramsMissing(folders.programs));
        }
        fs::create_dir_all(&folders.home)?;
        // Before anything else. A second Hobha would take the first one's Postgres for a leftover, and
        // stop it.
        let lock = lock(&folders.home.join("hobha.lock"))?;
        folders.stop_leftover(password).await?;
        folders.start_new_log();
        folders.create_data(password).await?;
        let port = folders.start().await?;
        let postgres = ManagedPostgres {
            folders,
            port,
            password: password.to_owned(),
            stopped: false,
            _lock: lock,
        };
        match postgres.make_ready().await {
            Ok(()) => Ok(postgres),
            Err(error) => {
                let _ = postgres.stop().await; // the first error is the one that matters
                Err(error)
            }
        }
    }

    /// For [`crate::PgStore::open`]. It contains the password, so never print it.
    #[must_use]
    pub fn url(&self) -> String {
        let (password, port) = (&self.password, self.port);
        format!("postgres://{USER}:{password}@127.0.0.1:{port}/{DATABASE}?sslmode=disable")
    }

    /// Saves everything and returns when Postgres is gone. Close the store before this.
    pub async fn stop(mut self) -> Result<(), ManagedError> {
        self.stopped = true;
        self.folders.stop().await
    }

    /// Waits until it can be used, and makes Hobha's own database in it if there is none.
    async fn make_ready(&self) -> Result<(), ManagedError> {
        let deadline = Instant::now() + START_LIMIT;
        let failed = |_| self.folders.failed("Postgres started, but cannot be used.");
        let mut connection = loop {
            // "Started" does not always mean ready: Postgres refuses connections while it recovers.
            match connect(self.port, &self.password).await {
                Answer::Connected(connection) => break connection,
                Answer::WrongPassword => return Err(ManagedError::WrongPassword),
                Answer::NotReady | Answer::Nothing if Instant::now() < deadline => {
                    sleep(RETRY).await;
                }
                Answer::NotReady | Answer::Nothing => return Err(failed(())),
            }
        };
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT FROM pg_database WHERE datname = $1)")
                .bind(DATABASE)
                .fetch_one(&mut connection)
                .await
                .map_err(|_| failed(()))?;
        if !exists {
            sqlx::query("CREATE DATABASE hobha")
                .execute(&mut connection)
                .await
                .map_err(|_| failed(()))?;
        }
        let _ = connection.close().await;
        Ok(())
    }
}

/// The last resort, for example after a panic: asks Postgres to stop, and does not wait for it.
impl Drop for ManagedPostgres {
    fn drop(&mut self) {
        if !self.stopped {
            let mut command = std::process::Command::new(self.folders.program("pg_ctl"));
            command.args(["stop", "-m", "fast", "-W", "-D"]);
            command.arg(self.folders.data());
            hide_window(&mut command);
            let _ = command.stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
    }
}

impl Folders {
    fn data(&self) -> PathBuf {
        data_folder(&self.home)
    }

    /// Outside the data folder. After a crash Postgres saves every file in there again, and on Windows
    /// it waited 30 seconds for its own open log.
    fn log(&self) -> PathBuf {
        self.home.join("postgres.log")
    }

    fn program(&self, name: &str) -> PathBuf {
        let name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        self.programs.join("bin").join(name)
    }

    /// Runs one of Postgres's programs and says whether it worked. Its output goes to the log and never
    /// through a pipe: Postgres itself would keep the pipe open, and reading it would never end.
    async fn run<S: AsRef<OsStr>>(&self, program: &str, arguments: &[S]) -> io::Result<bool> {
        let log = File::options().create(true).append(true).open(self.log())?;
        let mut command = std::process::Command::new(self.program(program));
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log);
        hide_window(&mut command);
        Ok(Command::from(command).status().await?.success())
    }

    /// Creates the data folder in one step: it either has everything or does not exist, even if the app
    /// is closed halfway.
    async fn create_data(&self, password: &str) -> Result<(), ManagedError> {
        let data = self.data();
        if !data.exists() {
            let unfinished = self.home.join(format!("postgres-{MAJOR}.new"));
            if unfinished.exists() {
                fs::remove_dir_all(&unfinished)?; // never used: it still has its first name
            }
            let password = PasswordFile::new(self.home.join("password.tmp"), password)?;
            let arguments: [&OsStr; 13] = [
                "-D".as_ref(),
                unfinished.as_ref(),
                "--username".as_ref(),
                USER.as_ref(),
                "--pwfile".as_ref(),
                password.0.as_ref(),
                // Without this, every user of the computer could connect without a password.
                "--auth=scram-sha-256".as_ref(),
                // The same on every computer, whatever its language. Windows would choose an encoding
                // that cannot hold every letter.
                "--encoding=UTF8".as_ref(),
                "--locale=C".as_ref(),
                "--locale-provider=builtin".as_ref(),
                "--builtin-locale=C.UTF-8".as_ref(),
                "--no-instructions".as_ref(),
                "--data-checksums".as_ref(),
            ];
            if !self.run("initdb", &arguments).await? {
                return Err(self.failed("The database could not be created."));
            }
            drop(password);
            rename(&unfinished, &data).await?;
        }
        let version = fs::read_to_string(data.join("PG_VERSION"))?;
        if version.trim() != MAJOR {
            return Err(ManagedError::WrongVersion(version.trim().to_owned()));
        }
        Ok(())
    }

    /// Returns the port it listens on.
    async fn start(&self) -> Result<u16, ManagedError> {
        let (data, log) = (self.data(), self.log());
        let deadline = Instant::now() + START_LIMIT;
        loop {
            // A new port each time, because another program may have taken the last one.
            let port = free_port()?;
            let mut options = format!("-p {port} -c listen_addresses=127.0.0.1");
            if cfg!(unix) {
                options.push_str(" -c unix_socket_directories=");
            }
            let arguments: [&OsStr; 10] = [
                "start".as_ref(),
                "-D".as_ref(),
                data.as_ref(),
                "-l".as_ref(),
                log.as_ref(),
                "-w".as_ref(),
                "-t".as_ref(),
                "60".as_ref(),
                "-o".as_ref(),
                options.as_ref(),
            ];
            if self.run("pg_ctl", &arguments).await? {
                return Ok(port);
            }
            // It may still be recovering when `pg_ctl` gives up waiting.
            let is_this_one = self.leftover().is_some_and(|found| found.port == port);
            if is_this_one && self.is_running().await? {
                return Ok(port);
            }
            // After a kill, the old processes may need a moment to notice and go away.
            if Instant::now() > deadline {
                return Err(self.failed("Postgres did not start."));
            }
            sleep(RETRY).await;
        }
    }

    async fn stop(&self) -> Result<(), ManagedError> {
        let data = self.data();
        // "fast" saves everything and cuts off connections. "immediate" does not save, but nothing that
        // was confirmed is lost: Postgres recovers it at the next start.
        for mode in ["fast", "immediate"] {
            let arguments: [&OsStr; 8] = [
                "stop".as_ref(),
                "-D".as_ref(),
                data.as_ref(),
                "-m".as_ref(),
                mode.as_ref(),
                "-w".as_ref(),
                "-t".as_ref(),
                "20".as_ref(),
            ];
            if self.run("pg_ctl", &arguments).await? || !self.is_running().await? {
                return Ok(());
            }
        }
        Err(self.failed("Postgres did not stop."))
    }

    /// Does the process named in `postmaster.pid` exist? It may be another program that was given the
    /// same number.
    async fn is_running(&self) -> io::Result<bool> {
        let data = self.data();
        let arguments: [&OsStr; 3] = ["status".as_ref(), "-D".as_ref(), data.as_ref()];
        self.run("pg_ctl", &arguments).await
    }

    /// Stops a Postgres that outlived its app.
    async fn stop_leftover(&self, password: &str) -> Result<(), ManagedError> {
        let deadline = Instant::now() + LEFTOVER_LIMIT;
        while self.data().exists() && self.is_running().await? {
            let answer = match self.leftover() {
                Some(leftover) => connect(leftover.port, password).await,
                None => Answer::Nothing,
            };
            match answer {
                Answer::Connected(connection) => {
                    let ours = self.is_ours(connection).await;
                    if ours {
                        // It fails if Postgres was killed a moment ago and is still disappearing. What
                        // counts is that it is gone in the end.
                        let _ = self.stop().await;
                    } else {
                        self.forget_leftover()?;
                    }
                }
                Answer::WrongPassword => return Err(ManagedError::WrongPassword),
                // It is a Postgres that is still starting or already stopping.
                Answer::NotReady if Instant::now() < deadline + START_LIMIT => {}
                Answer::Nothing if Instant::now() < deadline => {}
                // Nobody answers there. After a power cut, the number in the file can belong to any
                // program that was started since, and Postgres would refuse to start because of it.
                Answer::Nothing | Answer::NotReady => self.forget_leftover()?,
            }
            sleep(RETRY).await;
        }
        Ok(())
    }

    fn leftover(&self) -> Option<Leftover> {
        let file = fs::read_to_string(self.data().join("postmaster.pid")).ok()?;
        let port = file.lines().nth(3)?.trim().parse().ok()?;
        Some(Leftover { port })
    }

    async fn is_ours(&self, mut connection: PgConnection) -> bool {
        let folder: Result<String, _> = sqlx::query_scalar("SHOW data_directory")
            .fetch_one(&mut connection)
            .await;
        let _ = connection.close().await;
        let same = |folder: String| {
            Some(fs::canonicalize(folder).ok()? == fs::canonicalize(self.data()).ok()?)
        };
        folder.ok().and_then(same).unwrap_or(false)
    }

    /// Removes the note that Postgres is running. Should one still run after all, it holds on to memory
    /// that belongs to this folder, and a second one refuses to start.
    fn forget_leftover(&self) -> io::Result<()> {
        fs::remove_file(self.data().join("postmaster.pid"))
    }

    /// Keeps one older log. An error here is no reason not to start.
    fn start_new_log(&self) {
        let _ = fs::rename(self.log(), self.home.join("postgres.old.log"));
    }

    fn failed(&self, what: &'static str) -> ManagedError {
        let log = fs::read(self.log()).unwrap_or_default();
        let log = String::from_utf8_lossy(&log[log.len().saturating_sub(2000)..]).into_owned();
        ManagedError::Failed { what, log }
    }
}

enum Answer {
    Connected(PgConnection),
    /// A Postgres that is starting, recovering or stopping.
    NotReady,
    WrongPassword,
    Nothing,
}

async fn connect(port: u16, password: &str) -> Answer {
    let options = PgConnectOptions::new_without_pgpass()
        .host("127.0.0.1")
        .port(port)
        .username(USER)
        .password(password)
        .database("postgres")
        .ssl_mode(PgSslMode::Disable);
    match timeout(CONNECT_LIMIT, PgConnection::connect_with(&options)).await {
        Ok(Ok(connection)) => Answer::Connected(connection),
        Ok(Err(sqlx::Error::Database(error))) => match error.code().as_deref() {
            Some(NOT_READY_YET) => Answer::NotReady,
            Some(WRONG_PASSWORD) => Answer::WrongPassword,
            _ => Answer::Nothing,
        },
        Ok(Err(_)) | Err(_) => Answer::Nothing,
    }
}

fn data_folder(home: &Path) -> PathBuf {
    home.join(format!("postgres-{MAJOR}"))
}

fn free_port() -> io::Result<u16> {
    // Port 0 asks the system for any free one. It is free again when the listener goes away here.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// The system lets go of the lock when the app ends, however it ends.
fn lock(path: &Path) -> Result<File, ManagedError> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(ManagedError::AlreadyOpen),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

/// On Windows, a virus scanner may still be reading the new files, and then nobody can rename them.
async fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let deadline = Instant::now() + LEFTOVER_LIMIT;
    loop {
        match fs::rename(from, to) {
            Err(_) if cfg!(windows) && Instant::now() < deadline => sleep(RETRY).await,
            result => return result,
        }
    }
}

/// `initdb` only takes the password from a file. It is deleted as soon as this goes away.
struct PasswordFile(PathBuf);

impl PasswordFile {
    fn new(path: PathBuf, password: &str) -> io::Result<PasswordFile> {
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600); // for this user only
        let mut file = options.open(&path)?;
        let created = PasswordFile(path);
        file.write_all(password.as_bytes())?;
        Ok(created)
    }
}

impl Drop for PasswordFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Without this, Windows shows a black window for each of Postgres's programs.
fn hide_window(command: &mut std::process::Command) {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}
