//! Spike S1: does embedded Postgres with pgvector survive a forced kill?
//!
//! `s1-postgres run PG_DIR WORK_DIR` is the test. It launches copies of itself as
//! `s1-postgres app PG_DIR WORK_DIR`, which stand in for Hobha, and kills them while they write.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use anyhow::{Context, Result, bail, ensure};
use postgresql_embedded::{PostgreSQL, Settings};
use sqlx::{Connection, PgConnection};

const DIMENSIONS: usize = 384;
/// The error code Postgres gives while it cannot accept connections yet.
const STARTING_UP: &str = "57P03";
const RECOVERY_MESSAGE: &str = "automatic recovery in progress";

struct Paths {
    pg: PathBuf,
    data: PathBuf,
    password: PathBuf,
    /// Outside the data folder: after a crash Postgres re-saves every file in there, and on Windows
    /// it waited 30 seconds for its own open log.
    log: PathBuf,
    /// The app writes the id of each row here after Postgres has confirmed it is saved.
    /// This is a file because a pipe could be inherited, and held open, by Postgres.
    confirmed: PathBuf,
}

impl Paths {
    fn new(pg: &str, work: &str) -> Result<Self> {
        fs::create_dir_all(work)?;
        let work = std::path::absolute(work)?;
        Ok(Self {
            pg: std::path::absolute(pg)?,
            data: work.join("data"),
            password: work.join("password"),
            log: work.join("postgres.log"),
            confirmed: work.join("confirmed"),
        })
    }

    fn log(&self) -> String {
        let bytes = fs::read(&self.log).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn confirmed_ids(&self) -> Vec<i64> {
        let text = fs::read_to_string(&self.confirmed).unwrap_or_default();
        // A line cut off by the kill has no newline, so it is not counted.
        text.split_inclusive('\n')
            .filter_map(|line| line.strip_suffix('\n')?.parse().ok())
            .collect()
    }
}

/// Asks Postgres itself. The crate's `status()` only looks for a file that a crash leaves behind.
fn is_running(paths: &Paths) -> Result<bool> {
    let status = pg_ctl(paths, &["status"])?;
    Ok(status == Some(0))
}

fn pg_ctl(paths: &Paths, args: &[&str]) -> Result<Option<i32>> {
    let status = Command::new(paths.pg.join("bin").join("pg_ctl"))
        .args(args)
        .arg("-D")
        .arg(&paths.data)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("running pg_ctl")?;
    Ok(status.code())
}

fn stop(paths: &Paths) -> Result<()> {
    ensure!(
        pg_ctl(paths, &["stop", "-m", "fast", "-w"])? == Some(0),
        "could not stop Postgres"
    );
    Ok(())
}

fn settings(paths: &Paths) -> Result<Settings> {
    // The real app keeps the password in the keychain. The spike uses a file.
    if !paths.password.exists() {
        fs::write(&paths.password, Settings::new().password)?;
    }
    Ok(Settings {
        installation_dir: paths.pg.clone(),
        trust_installation_dir: true,
        data_dir: paths.data.clone(),
        password_file: paths.password.clone(),
        password: fs::read_to_string(&paths.password)?,
        host: "127.0.0.1".to_string(),
        temporary: false,
        timeout: Some(Duration::from_secs(60)),
        ..Settings::new()
    })
}

/// Starts Postgres whatever state the last run left it in, and connects.
async fn start(paths: &Paths) -> Result<PgConnection> {
    if is_running(paths)? {
        println!("  found Postgres still running from the last run; stopping it");
        // Stopping fails if Postgres was killed a moment ago and is still disappearing, so what
        // counts is that it is gone in the end, not that this command succeeded.
        pg_ctl(paths, &["stop", "-m", "fast", "-w"])?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while is_running(paths)? {
            ensure!(Instant::now() < deadline, "could not stop it");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    let settings = settings(paths)?;
    // The crate creates the database folder. It does not start Postgres, because it would turn
    // fsync off and put the log inside the data folder, with no way to change either.
    // It is not used after that either: when dropped it may stop whatever has the old process id.
    if !paths.data.exists() {
        let mut creator = PostgreSQL::new(settings.clone());
        creator.setup().await.context("setup")?;
    }

    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut options = format!("-p {port} -c listen_addresses=127.0.0.1");
    if cfg!(unix) {
        options.push_str(" -c unix_socket_directories=");
    }
    let log = paths.log.to_str().context("log path is not valid text")?;
    // After a kill, old Postgres processes may need a moment to notice and exit.
    let deadline = Instant::now() + Duration::from_secs(60);
    while pg_ctl(
        paths,
        &["start", "-w", "-t", "60", "-l", log, "-o", &options],
    )? != Some(0)
    {
        ensure!(Instant::now() < deadline, "start failed:\n{}", paths.log());
        println!("  start refused, trying again");
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    // "Started" does not always mean ready: on Windows, connections were refused during recovery.
    let url = Settings { port, ..settings }.url("postgres");
    let mut refused = 0;
    loop {
        match PgConnection::connect(&url).await {
            Ok(connection) => {
                if refused > 0 {
                    println!("  refused {refused} connections while recovering");
                }
                return Ok(connection);
            }
            Err(sqlx::Error::Database(error))
                if error.code().as_deref() == Some(STARTING_UP) && Instant::now() < deadline =>
            {
                refused += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

/// A different, repeatable vector for each id, in the text form pgvector reads.
fn vector(id: i64) -> String {
    let numbers: Vec<String> = (1..=DIMENSIONS)
        .map(|i| format!("{:.6}", (id as f64 * i as f64 * 0.7311).sin()))
        .collect();
    format!("[{}]", numbers.join(","))
}

/// Stands in for Hobha: starts Postgres and saves rows until it is killed.
async fn app(paths: &Paths) -> Result<()> {
    let mut db = start(paths).await?;
    let mut confirmed = fs::File::options()
        .create(true)
        .append(true)
        .open(&paths.confirmed)?;
    loop {
        let id: i64 = sqlx::query_scalar("SELECT coalesce(max(id), 0) + 1 FROM items")
            .fetch_one(&mut db)
            .await?;
        sqlx::query("INSERT INTO items (id, embedding) VALUES ($1, $2::text::vector)")
            .bind(id)
            .bind(vector(id))
            .execute(&mut db)
            .await?;
        confirmed.write_all(format!("{id}\n").as_bytes())?;
    }
}

/// Checks the settings, that no confirmed row is missing, and that vector search still works.
async fn check(paths: &Paths, db: &mut PgConnection) -> Result<usize> {
    let show = async |db: &mut PgConnection, name: &str| -> Result<String> {
        Ok(sqlx::query_scalar("SELECT current_setting($1)")
            .bind(name)
            .fetch_one(db)
            .await?)
    };
    ensure!(show(db, "server_version").await? == "18.7");
    ensure!(show(db, "fsync").await? == "on", "fsync is off");
    ensure!(show(db, "listen_addresses").await? == "127.0.0.1");
    let extension: String =
        sqlx::query_scalar("SELECT extversion FROM pg_extension WHERE extname = 'vector'")
            .fetch_one(&mut *db)
            .await?;
    ensure!(extension == "0.8.7", "pgvector is {extension}");

    let saved: Vec<i64> = sqlx::query_scalar("SELECT id FROM items ORDER BY id")
        .fetch_all(&mut *db)
        .await?;
    let confirmed = paths.confirmed_ids();
    let missing: Vec<_> = confirmed
        .iter()
        .filter(|id| saved.binary_search(id).is_err())
        .collect();
    ensure!(missing.is_empty(), "confirmed rows were lost: {missing:?}");

    sqlx::query("SET enable_seqscan = off")
        .execute(&mut *db)
        .await?;
    sqlx::query("SET enable_sort = off")
        .execute(&mut *db)
        .await?;
    if let Some(&id) = saved.get(saved.len() / 2) {
        let plan: Vec<String> = sqlx::query_scalar(
            "EXPLAIN SELECT id FROM items ORDER BY embedding <=> (SELECT $1::text::vector) LIMIT 1",
        )
        .bind(vector(id))
        .fetch_all(&mut *db)
        .await?;
        ensure!(
            plan.join("\n").contains("items_embedding"),
            "index not used: {plan:?}"
        );
        let nearest: i64 = sqlx::query_scalar(
            "SELECT id FROM items ORDER BY embedding <=> (SELECT $1::text::vector) LIMIT 1",
        )
        .bind(vector(id))
        .fetch_one(&mut *db)
        .await?;
        ensure!(nearest == id, "nearest to {id} was {nearest}");
    }
    Ok(confirmed.len())
}

fn launch_app(pg: &Path, work: &str) -> Result<Child> {
    let log = fs::File::create(Path::new(work).join("app.log"))?;
    Ok(Command::new(env::current_exe()?)
        .arg("app")
        .arg(pg)
        .arg(work)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?)
}

/// Waits until the app has confirmed at least 40 more rows, so the kill lands during writes.
fn wait_for_writes(paths: &Paths, app: &mut Child, work: &str) -> Result<()> {
    let before = paths.confirmed_ids().len();
    let deadline = Instant::now() + Duration::from_secs(60);
    while paths.confirmed_ids().len() < before + 40 {
        if app.try_wait()?.is_some() || Instant::now() > deadline {
            bail!(
                "the app stopped or stalled:\n{}\n{}",
                fs::read_to_string(Path::new(work).join("app.log"))?,
                paths.log()
            );
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn force_kill(pid: &str) -> Result<()> {
    let status = if cfg!(windows) {
        Command::new("taskkill")
            .args(["/F", "/PID", pid])
            .stdout(Stdio::null())
            .status()?
    } else {
        Command::new("kill").args(["-9", pid]).status()?
    };
    ensure!(status.success(), "could not kill process {pid}");
    Ok(())
}

async fn run(paths: &Paths, work: &str) -> Result<()> {
    ensure!(!paths.data.exists(), "use a new work folder");

    let clock = Instant::now();
    let mut db = start(paths).await?;
    sqlx::query("CREATE EXTENSION vector")
        .execute(&mut db)
        .await?;
    println!("RESULT first start: {} ms", clock.elapsed().as_millis());
    sqlx::query("CREATE TABLE items (id bigint PRIMARY KEY, embedding vector(384) NOT NULL)")
        .execute(&mut db)
        .await?;
    sqlx::query("CREATE INDEX items_embedding ON items USING hnsw (embedding vector_cosine_ops)")
        .execute(&mut db)
        .await?;
    check(paths, &mut db).await?;
    db.close().await?;
    stop(paths)?;

    let clock = Instant::now();
    let db = start(paths).await?;
    println!("RESULT normal start: {} ms", clock.elapsed().as_millis());
    db.close().await?;
    stop(paths)?;

    println!("Case A: only the app is killed");
    let mut app = launch_app(&paths.pg, work)?;
    wait_for_writes(paths, &mut app, work)?;
    app.kill()?;
    app.wait()?;
    println!(
        "RESULT Postgres outlives a killed app: {}",
        is_running(paths)?
    );
    let clock = Instant::now();
    let mut db = start(paths).await?;
    let elapsed = clock.elapsed().as_millis();
    let rows = check(paths, &mut db).await?;
    println!("RESULT case A: started in {elapsed} ms, all {rows} confirmed rows present");
    db.close().await?;
    stop(paths)?;

    for round in 1..=3 {
        println!("Case B, round {round}: Postgres and the app are killed");
        let mut app = launch_app(&paths.pg, work)?;
        wait_for_writes(paths, &mut app, work)?;
        let pid_file = fs::read_to_string(paths.data.join("postmaster.pid"))?;
        force_kill(
            pid_file
                .lines()
                .next()
                .context("empty postmaster.pid")?
                .trim(),
        )?;
        let _ = app.kill(); // it may already have stopped, having lost its database
        app.wait()?;
        let recoveries = paths.log().matches(RECOVERY_MESSAGE).count();
        let clock = Instant::now();
        let mut db = start(paths).await?;
        let elapsed = clock.elapsed().as_millis();
        let rows = check(paths, &mut db).await?;
        ensure!(
            paths.log().matches(RECOVERY_MESSAGE).count() == recoveries + 1,
            "Postgres did not report a crash recovery, so this did not test one"
        );
        println!("RESULT case B: recovered in {elapsed} ms, all {rows} confirmed rows present");
        db.close().await?;
        stop(paths)?;
    }
    ensure!(!is_running(paths)?, "Postgres is still running at the end");
    println!(
        "RESULT S1 passed on {} {}",
        env::consts::OS,
        env::consts::ARCH
    );
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [mode, pg, work] = args.as_slice() else {
        bail!("usage: s1-postgres run PG_DIR WORK_DIR");
    };
    let paths = Paths::new(pg, work)?;
    match mode.as_str() {
        "run" => run(&paths, work).await,
        "app" => app(&paths).await,
        _ => bail!("unknown mode {mode}"),
    }
}
