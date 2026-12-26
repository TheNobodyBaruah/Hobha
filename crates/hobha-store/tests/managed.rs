//! Hobha's own Postgres (PRD section 4.3), with the real programs. `scripts/get_postgres.py` prepares
//! them, and `HOBHA_POSTGRES_DIR` says where they are.

mod common;

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use hobha_domain::SessionId;
use hobha_store::{EventStore, ManagedError, ManagedPostgres, PgStore, PostgresHome};
use sqlx::{Connection, PgConnection};
use tokio::time::sleep;
use uuid::Uuid;

const PASSWORD: &str = "abc123";

/// On Windows this gives the path in its `\\?\` form, as the app window does.
fn programs() -> PathBuf {
    fs::canonicalize(env::var("HOBHA_POSTGRES_DIR").unwrap()).unwrap()
}

/// A folder of its own for each test, with a name that is hard to handle. Deleted at the end.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let name = format!("Hobha é test {}", Uuid::new_v4().simple());
        Home(env::temp_dir().join(name))
    }

    async fn start(&self) -> Result<ManagedPostgres, ManagedError> {
        ManagedPostgres::start(&programs(), self.lock().await, PASSWORD).await
    }

    /// Another test may be starting a program at this moment. Until that program runs, it holds a copy of
    /// every open file of this process, and so also a lock that was just given back.
    async fn lock(&self) -> PostgresHome {
        let started = Instant::now();
        loop {
            match PostgresHome::lock(&self.0) {
                Err(ManagedError::AlreadyOpen) if started.elapsed() < Duration::from_secs(5) => {
                    sleep(Duration::from_millis(10)).await;
                }
                other => return other.unwrap(),
            }
        }
    }

    fn data(&self) -> PathBuf {
        self.0.join("postgres-18")
    }

    /// The number of the Postgres process, as Postgres wrote it down.
    fn postgres(&self) -> Option<String> {
        let file = fs::read(self.data().join("postmaster.pid")).ok()?;
        let file = String::from_utf8_lossy(&file);
        Some(file.lines().next()?.trim().to_owned())
    }

    /// Another process that starts Postgres here and saves conversations until it is killed.
    fn app(&self) -> Child {
        Command::new(env::current_exe().unwrap())
            .args(["--exact", "managed_app_that_is_killed", "--ignored"])
            .env("HOBHA_TEST_HOME", &self.0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// The conversations that the app was told are saved.
    fn confirmed(&self) -> Vec<SessionId> {
        let file = fs::read_to_string(self.0.join("confirmed")).unwrap_or_default();
        // The kill may cut off the last line.
        let lines = file.split_inclusive('\n');
        let ids = lines.filter_map(|line| line.strip_suffix('\n')?.parse().ok());
        ids.map(SessionId).collect()
    }

    async fn wait_for_confirmed(&self, count: usize) {
        let started = Instant::now();
        while self.confirmed().len() < count {
            assert!(
                started.elapsed() < Duration::from_secs(90),
                "{}",
                self.log()
            );
            sleep(Duration::from_millis(20)).await;
        }
    }

    fn log(&self) -> String {
        let log = fs::read(self.0.join("postgres.log")).unwrap_or_default();
        String::from_utf8_lossy(&log).into_owned()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        if self.postgres().is_some() {
            let mut stop = Command::new(programs().join("bin/pg_ctl"));
            let _ = stop
                .args(["stop", "-m", "immediate", "-D"])
                .arg(self.data())
                .status();
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The system may need a moment to clear a process away.
async fn wait_until_gone(pid: &str) {
    let started = Instant::now();
    while !is_gone(pid) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{pid} still runs"
        );
        sleep(Duration::from_millis(50)).await;
    }
}

fn is_gone(pid: &str) -> bool {
    let found = if cfg!(windows) {
        let filter = format!("PID eq {pid}");
        let list = Command::new("tasklist")
            .args(["/NH", "/FI", &filter])
            .output();
        String::from_utf8_lossy(&list.unwrap().stdout).contains(pid)
    } else {
        let check = Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status();
        check.unwrap().success()
    };
    !found
}

fn kill(pid: &str) {
    let status = if cfg!(windows) {
        Command::new("taskkill").args(["/F", "/PID", pid]).status()
    } else {
        Command::new("kill").args(["-9", pid]).status()
    };
    assert!(status.unwrap().success());
}

async fn save(store: &PgStore) -> SessionId {
    let mut new = common::draft(2);
    new.topic = "Chai or কফি? 🍵".into();
    store.create(&new).await.unwrap();
    assert_eq!(store.setup(new.id).await.unwrap(), new);
    new.id
}

/// Not a test: `Home::app` runs it as a process of its own, and the tests kill it.
#[tokio::test]
#[ignore = "helper for the tests that kill it"]
async fn managed_app_that_is_killed() {
    let Ok(home) = env::var("HOBHA_TEST_HOME") else {
        return;
    };
    let home = Path::new(&home);
    let postgres = ManagedPostgres::start(&programs(), PostgresHome::lock(home).unwrap(), PASSWORD)
        .await
        .unwrap();
    let store = PgStore::open(&postgres.url()).await.unwrap();
    let file = home.join("confirmed");
    let mut confirmed = fs::File::options()
        .create(true)
        .append(true)
        .open(file)
        .unwrap();
    loop {
        let id = save(&store).await;
        confirmed
            .write_all(format!("{}\n", id.0).as_bytes())
            .unwrap();
    }
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_keeps_everything_between_two_starts() {
    let home = Home::new();
    assert!(!home.lock().await.has_database());
    let postgres = home.start().await.unwrap();
    assert!(home.data().exists());
    assert!(!home.0.join("password.tmp").exists());
    let store = PgStore::open(&postgres.url()).await.unwrap();
    let id = save(&store).await;
    store.close().await;
    let pid = home.postgres().unwrap();
    postgres.stop().await.unwrap();
    wait_until_gone(&pid).await;

    let postgres = home.start().await.unwrap();
    let store = PgStore::open(&postgres.url()).await.unwrap();
    assert_eq!(store.setup(id).await.unwrap().topic, "Chai or কফি? 🍵");
    store.close().await;
    postgres.stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_is_safe_and_the_same_on_every_computer() {
    let home = Home::new();
    let postgres = home.start().await.unwrap();
    let mut db = PgConnection::connect(&postgres.url()).await.unwrap();
    for (setting, expected) in [
        ("listen_addresses", "127.0.0.1"),
        ("fsync", "on"),
        ("server_encoding", "UTF8"),
        ("data_checksums", "on"),
    ] {
        let value: String = sqlx::query_scalar("SELECT current_setting($1)")
            .bind(setting)
            .fetch_one(&mut db)
            .await
            .unwrap();
        assert_eq!(value, expected, "{setting}");
    }
    sqlx::query("CREATE EXTENSION vector")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();

    let without = postgres.url().replace(&format!(":{PASSWORD}@"), "@");
    assert!(PgConnection::connect(&without).await.is_err());
    postgres.stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_that_outlived_its_app_is_stopped_first() {
    let home = Home::new();
    let mut app = home.app();
    home.wait_for_confirmed(5).await;
    let old = home.postgres().unwrap();
    app.kill().unwrap();
    app.wait().unwrap();
    assert!(
        !is_gone(&old),
        "this test needs a Postgres that is left behind"
    );

    let postgres = home.start().await.unwrap();
    wait_until_gone(&old).await;
    check_confirmed(&home, &postgres).await;
    postgres.stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_recovers_after_a_crash() {
    let home = Home::new();
    let mut app = home.app();
    home.wait_for_confirmed(5).await;
    kill(&home.postgres().unwrap());
    let _ = app.kill(); // it may have ended already, without its database
    app.wait().unwrap();

    let postgres = home.start().await.unwrap();
    assert!(home.log().contains("automatic recovery in progress"));
    check_confirmed(&home, &postgres).await;
    postgres.stop().await.unwrap();
}

async fn check_confirmed(home: &Home, postgres: &ManagedPostgres) {
    let store = PgStore::open(&postgres.url()).await.unwrap();
    for id in home.confirmed() {
        store.setup(id).await.unwrap();
    }
    store.close().await;
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_starts_although_another_program_has_its_old_number() {
    let home = Home::new();
    home.start().await.unwrap().stop().await.unwrap();
    // What a power cut leaves behind: the number of a program that is running now, but is not Postgres.
    let me = std::process::id();
    let folder = home.data();
    let file = format!("{me}\n{}\n1700000000\n1\n\n127.0.0.1\n", folder.display());
    fs::write(folder.join("postmaster.pid"), file).unwrap();

    home.start().await.unwrap().stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_starts_again_after_a_first_start_that_was_cut_off() {
    let home = Home::new();
    let unfinished = home.0.join("postgres-18.new");
    fs::create_dir_all(&unfinished).unwrap();
    fs::write(unfinished.join("PG_VERSION"), "18").unwrap();
    fs::write(home.0.join("password.tmp"), "old").unwrap();

    home.start().await.unwrap().stop().await.unwrap();
    assert!(!unfinished.exists() && !home.0.join("password.tmp").exists());
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_refuses_a_second_app_and_leaves_the_first_alone() {
    let home = Home::new();
    let postgres = home.start().await.unwrap();
    let second = PostgresHome::lock(&home.0);
    assert!(matches!(second, Err(ManagedError::AlreadyOpen)));

    let store = PgStore::open(&postgres.url()).await.unwrap();
    save(&store).await;
    store.close().await;
    postgres.stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_with_the_wrong_password_stays_as_it_is() {
    let home = Home::new();
    home.start().await.unwrap().stop().await.unwrap();

    let refused = ManagedPostgres::start(&programs(), home.lock().await, "wrong1").await;
    assert!(matches!(refused, Err(ManagedError::WrongPassword)));
    assert!(home.postgres().is_none(), "it must not stay behind");
    home.start().await.unwrap().stop().await.unwrap();
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn managed_postgres_never_touches_data_of_another_version() {
    let home = Home::new();
    fs::create_dir_all(home.data()).unwrap();
    fs::write(home.data().join("PG_VERSION"), "17\n").unwrap();

    let refused = home.start().await;
    assert!(matches!(refused, Err(ManagedError::WrongVersion(version)) if version == "17"));
    assert_eq!(fs::read_dir(home.data()).unwrap().count(), 1);
}

#[tokio::test]
async fn managed_postgres_says_when_its_programs_are_missing() {
    let home = Home::new();
    let nowhere = home.0.join("nowhere");
    let refused =
        ManagedPostgres::start(&nowhere, PostgresHome::lock(&home.0).unwrap(), PASSWORD).await;
    assert!(matches!(refused, Err(ManagedError::ProgramsMissing(_))));
    assert!(!home.data().exists());
}
