//! Downloading the search model, from a server in this test.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{env, fs};

use axum::Router;
use axum::routing::get;
use hobha_context::{ModelProblem, SearchModel};
use hobha_embed::{LocalModel, ModelFile, Source};
use tokio::net::TcpListener;

const SMALL: &str = "81db8ebbbbc69c6c6ad4a6aa92b76e0c08af547da236b9e2c9dbe1d8285a8130";
const LONGER: &str = "a82a5e4b86d1f76efb1cdb2204ffbc647bd5dec23fb13d5db03d915e4793377d";

/// A new folder for one test.
fn home(name: &str) -> PathBuf {
    let home = env::temp_dir().join(format!("hobha-model-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    home
}

/// A model of two files. The second one is `served`.
async fn model(home: &Path, served: &'static str) -> LocalModel {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let server = Router::new()
        .route("/small", get(async || "small"))
        .route("/longer", get(async move || served));
    tokio::spawn(async { axum::serve(listener, server).await });
    let source = Source(vec![
        ModelFile {
            name: "a",
            address: format!("{address}/small"),
            size: 5,
            sha256: SMALL,
        },
        ModelFile {
            name: "b",
            address: format!("{address}/longer"),
            size: 13,
            sha256: LONGER,
        },
    ]);
    LocalModel::new(PathBuf::new(), PathBuf::new(), home.to_owned()).with_source(source)
}

async fn refused(name: &str, served: &'static str) -> (ModelProblem, Vec<String>, bool) {
    let home = home(name);
    let model = model(&home, served).await;
    let problem = model.download(&|_| {}).await.unwrap_err();
    let files = fs::read_dir(&home).unwrap();
    let mut files: Vec<String> = files
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let is_here = model.is_here();
    fs::remove_dir_all(home).unwrap();
    (problem, files, is_here)
}

#[tokio::test]
async fn ctx_01_the_model_is_downloaded_and_checked() {
    let home = home("whole");
    let model = model(&home, "a longer file").await;
    assert_eq!(model.size(), 18);
    assert!(!model.is_here());

    let seen = Mutex::new(Vec::new());
    model
        .download(&|now| seen.lock().unwrap().push(now))
        .await
        .unwrap();
    assert!(model.is_here());
    assert_eq!(fs::read_to_string(home.join("b")).unwrap(), "a longer file");
    let seen = seen.into_inner().unwrap();
    assert!(seen.is_sorted() && seen.ends_with(&[18]), "{seen:?}");
    fs::remove_dir_all(home).unwrap();
}

#[tokio::test]
async fn sec_a_changed_file_is_never_used() {
    // The same length, but something else. The first file was right, so it stays.
    let (problem, files, is_here) = refused("changed", "a longer FILE").await;
    assert!(
        problem.message.contains("not the search model"),
        "{problem}"
    );
    assert_eq!(files, ["a", "b.part"]);
    assert!(!is_here);
}

#[tokio::test]
async fn sec_a_file_that_goes_on_and_on_is_given_up() {
    let (problem, _, is_here) = refused("long", "a longer file, and more").await;
    assert!(problem.details.contains("too long"), "{problem}");
    assert!(!is_here);
}

#[tokio::test]
async fn ctx_01_a_missing_file_is_a_clear_problem() {
    let home = home("missing");
    let nowhere = ModelFile {
        name: "a",
        address: "http://127.0.0.1:1/".into(),
        size: 1,
        sha256: SMALL,
    };
    let model = LocalModel::new(PathBuf::new(), PathBuf::new(), home.clone())
        .with_source(Source(vec![nowhere]));
    let problem = model.download(&|_| {}).await.unwrap_err();
    assert!(problem.message.contains("online"), "{problem}");
    // Without the program part that runs it, there is a message too, and no crash.
    assert!(model.open().is_err());
    fs::remove_dir_all(home).unwrap();
}
