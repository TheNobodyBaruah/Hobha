//! Opening and closing Hobha without its window. Most tests start a real Postgres, which
//! `scripts/get_postgres.py` prepares and `HOBHA_POSTGRES_DIR` points to.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::{env, fs, thread};

use hobha_app::{App, Connection, Database, Failure, OpenProblem, Secrets, Setup};
use hobha_orchestrator::Providers;
use hobha_testkit::with_database;
use tokio::time::timeout;
use uuid::Uuid;

/// Stands in for the keychain.
#[derive(Default)]
struct Notebook {
    saved: Mutex<HashMap<String, String>>,
    broken: AtomicBool,
    /// Like a keychain that asks the user to unlock it, and gets no answer.
    waits: AtomicBool,
}

impl Secrets for Notebook {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        if self.waits.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_secs(3));
        }
        if self.broken.load(Ordering::Relaxed) {
            return Err("it is locked".into());
        }
        Ok(self.saved.lock().unwrap().get(name).cloned())
    }

    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        let mut saved = self.saved.lock().unwrap();
        saved.insert(name.into(), secret.into());
        Ok(())
    }
}

/// A folder of its own for each test, deleted at the end.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        Home(env::temp_dir().join(format!("hobha-app-test-{}", Uuid::new_v4().simple())))
    }

    fn app(&self, secrets: &Arc<Notebook>) -> App {
        let programs = env::var("HOBHA_POSTGRES_DIR").unwrap_or_default();
        app(Database::Managed {
            programs: programs.into(),
            home: self.0.clone(),
            secrets: secrets.clone(),
        })
    }

    fn postgres_runs(&self) -> bool {
        self.0.join("postgres-18/postmaster.pid").exists()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn app(database: Database) -> App {
    App::new(Setup {
        database,
        connect: Arc::new(Providers::new()),
        allowed_origins: vec!["tauri://localhost".into()],
    })
}

async fn set_name(connection: &Connection, name: &str) {
    let url = format!("{}/api/settings", connection.address);
    let request = reqwest::Client::new()
        .put(url)
        .bearer_auth(&connection.token);
    let body = format!(r#"{{"user_name":"{name}"}}"#);
    let request = request
        .header("Content-Type", "application/json")
        .body(body);
    assert_eq!(request.send().await.unwrap().status(), 204);
}

async fn settings(connection: &Connection) -> String {
    let url = format!("{}/api/settings", connection.address);
    let request = reqwest::Client::new()
        .get(url)
        .bearer_auth(&connection.token);
    request.send().await.unwrap().text().await.unwrap()
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn app_opens_answers_closes_and_keeps_what_was_saved() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let first = home.app(&secrets);
    let connection = first.connection().await.unwrap();
    set_name(&connection, "Asha").await;
    let again = first.connection().await.unwrap();
    assert_eq!(again.address, connection.address, "it opens only once");
    first.close().await;
    assert!(!home.postgres_runs());
    first.close().await;
    assert!(matches!(first.connection().await, Err(Failure::Closing)));

    let second = home.app(&secrets);
    let connection = second.connection().await.unwrap();
    assert!(settings(&connection).await.contains("Asha"));
    second.close().await;
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn app_closed_while_it_opens_leaves_nothing_running() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let app = home.app(&secrets);
    let (opened, ()) = tokio::join!(app.connection(), async {
        while !home.0.join("postgres-18.new").exists() && !home.0.join("postgres-18").exists() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        app.close().await;
    });
    drop(opened);
    assert!(!home.postgres_runs());
    assert!(matches!(app.connection().await, Err(Failure::Closing)));

    let next = home.app(&secrets);
    next.connection().await.unwrap();
    next.close().await;
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn app_opened_again_at_once_waits_until_the_last_one_is_closed() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let (first, second) = (home.app(&secrets), home.app(&secrets));
    first.connection().await.unwrap();
    let (opened, ()) = tokio::join!(second.connection(), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        first.close().await;
    });
    opened.unwrap();
    second.close().await;
}

#[tokio::test]
#[ignore = "needs HOBHA_POSTGRES_DIR"]
async fn sec_01_a_database_without_its_password_is_left_alone() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let app = home.app(&secrets);
    set_name(&app.connection().await.unwrap(), "Asha").await;
    app.close().await;

    let saved = std::mem::take(&mut *secrets.saved.lock().unwrap());
    let app = home.app(&secrets);
    assert!(matches!(app.connection().await, Err(Failure::PasswordLost)));
    assert!(secrets.saved.lock().unwrap().is_empty(), "no new password");

    // The same window can try again once the keychain has it back.
    *secrets.saved.lock().unwrap() = saved;
    let connection = app.connection().await.unwrap();
    assert!(settings(&connection).await.contains("Asha"));
    app.close().await;
}

#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL"]
async fn app_can_use_a_server_that_somebody_else_started() {
    with_database(|address| async move {
        let first = app(Database::External(address.clone()));
        set_name(&first.connection().await.unwrap(), "Asha").await;
        first.close().await;

        let second = app(Database::External(address)); // the server is still there
        let connection = second.connection().await.unwrap();
        assert!(settings(&connection).await.contains("Asha"));
        second.close().await;
    })
    .await;
}

#[tokio::test]
async fn sec_01_no_database_is_made_when_its_password_cannot_be_kept() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    secrets.broken.store(true, Ordering::Relaxed);
    let refused = home.app(&secrets).connection().await;
    assert!(matches!(refused, Err(Failure::Keychain(_))));
    assert!(!home.0.join("postgres-18").exists());
}

#[tokio::test]
async fn app_closes_at_once_while_the_keychain_waits_for_the_user() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    secrets.waits.store(true, Ordering::Relaxed);
    let app = home.app(&secrets);
    let both = async {
        tokio::join!(app.connection(), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            app.close().await;
        })
    };
    let (opened, ()) = timeout(Duration::from_secs(2), both).await.unwrap();
    assert!(matches!(opened, Err(Failure::Closing)));
}

#[tokio::test]
async fn sec_01_a_failure_never_shows_the_database_address() {
    let address = "postgres://someone:hunter2@127.0.0.1:1/hobha";
    let app = app(Database::External(address.into()));
    let Err(failure) = app.connection().await else {
        panic!("nothing listens there");
    };
    let shown = format!("{failure:?}") + &format!("{:?}", OpenProblem::from(failure));
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[tokio::test]
async fn app_says_when_postgres_is_missing() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let app = app(Database::Managed {
        programs: Path::new("nowhere").into(),
        home: home.0.clone(),
        secrets,
    });
    let Err(failure) = app.connection().await else {
        panic!("there is no Postgres there");
    };
    let problem = OpenProblem::from(failure);
    assert!(problem.details.unwrap().contains("nowhere"));
}
