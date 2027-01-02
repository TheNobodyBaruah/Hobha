//! Opening and closing Hobha without its window. Most tests start a real Postgres, which
//! `scripts/get_postgres.py` prepares and `HOBHA_POSTGRES_DIR` points to.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::{env, fs};

use hobha_app::{
    App, Connection, ConversationId, Database, Failure, Helpers, OpenProblem, Recording, Setup,
};
use hobha_testkit::{Notebook, with_database};
use tokio::time::timeout;
use uuid::Uuid;

/// A folder of its own for each test, deleted at the end.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        Home(env::temp_dir().join(format!("hobha-app-test-{}", Uuid::new_v4().simple())))
    }

    fn app(&self, secrets: &Arc<Notebook>) -> App {
        let programs = env::var("HOBHA_POSTGRES_DIR").unwrap_or_default();
        let database = Database::Managed {
            programs: programs.into(),
            home: self.0.clone(),
        };
        app(database, secrets)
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

fn app(database: Database, secrets: &Arc<Notebook>) -> App {
    App::new(Setup {
        database,
        secrets: secrets.clone(),
        allowed_origins: vec!["tauri://localhost".into()],
        helpers: Helpers {
            program: PathBuf::new(),
            runtime: PathBuf::new(),
            search_model: PathBuf::new(),
            voices: PathBuf::new(),
        },
        workspaces: "there-is-no-such-folder".into(),
        speakers: Arc::new(hobha_app::Silent),
        recording: Recording {
            window: Arc::default(),
            ffmpeg: PathBuf::new(),
            videos: "there-is-no-such-folder".into(),
        },
    })
}

async fn set_name(connection: &Connection, name: &str) {
    let url = format!("{}/api/settings", connection.address);
    let request = reqwest::Client::new()
        .put(url)
        .bearer_auth(&connection.token);
    let body = format!(
        r#"{{"user_name":"{name}","confirm_stop":true,"look":"usual","realistic":false,"quality":"high","movement":"system","room":"simple","automatic_camera":false,"menu_open":true,"volume":80,"muted":false,"sound_effects":true,"voice_speed":"1"}}"#
    );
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
    let nobody = || ConversationId(Uuid::new_v4());
    assert!(second.export(nobody()).await.is_err(), "it is not open yet");
    let connection = second.connection().await.unwrap();
    assert!(settings(&connection).await.contains("Asha"));
    let refused = second.export(nobody()).await.unwrap_err();
    assert!(!refused.message.is_empty());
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
        let secrets = Arc::new(Notebook::default());
        let first = app(Database::External(address.clone()), &secrets);
        let connection = first.connection().await.unwrap();
        set_name(&connection, "Asha").await;
        let new = r#"{"kind":"nvidia","label":"N","address":null,"key":"test-SECRET"}"#;
        let url = format!("{}/api/providers", connection.address);
        let request = reqwest::Client::new().post(url);
        let request = request.bearer_auth(&connection.token).body(new);
        let request = request.header("Content-Type", "application/json");
        assert_eq!(request.send().await.unwrap().status(), 201);
        first.close().await;
        // SEC-01: the key is in the keychain also when somebody else runs the database.
        let keys: Vec<String> = secrets.saved.lock().unwrap().values().cloned().collect();
        assert_eq!(keys, ["test-SECRET"]);

        let second = app(Database::External(address), &secrets); // the server is still there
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
    let app = app(Database::External(address.into()), &Arc::default());
    let Err(failure) = app.connection().await else {
        panic!("nothing listens there");
    };
    let shown = format!("{failure:?}") + &format!("{:?}", OpenProblem::from(failure));
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[tokio::test]
async fn app_says_when_postgres_is_missing() {
    let (home, secrets) = (Home::new(), Arc::new(Notebook::default()));
    let database = Database::Managed {
        programs: Path::new("nowhere").into(),
        home: home.0.clone(),
    };
    let app = app(database, &secrets);
    let Err(failure) = app.connection().await else {
        panic!("there is no Postgres there");
    };
    let problem = OpenProblem::from(failure);
    assert!(problem.details.unwrap().contains("nowhere"));
}
