//! What happens if Docker is slow. A small script plays Docker here, so nothing has to be installed.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;
use std::time::Duration;
use std::{env, fs};

use hobha_sandbox::{Container, Sandbox};
use tokio::time::{sleep, timeout};

/// As with the real one, somebody else makes the container: it is made a second later, also if the program that asked
/// for it has ended. The file `container` stands for it.
const DOCKER: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
case "$1" in
    info) echo linux ;;
    run) touch asked; (sleep 1; touch container) & wait ;;
    rm) rm -f container ;;
esac
"#;

/// It refuses to delete the first three times, as Docker does while it is busy with the same container.
const BUSY_DOCKER: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
case "$1" in
    info) echo linux ;;
    run) touch container ;;
    rm)
        echo asked >> asked
        if [ "$(wc -l < asked)" -le 3 ]; then echo "removal is already in progress" >&2; exit 1; fi
        rm -f container
        ;;
esac
"#;

/// It needs a second for each start, and writes down what it did.
const CAREFUL_DOCKER: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
case "$1" in
    info) echo linux ;;
    run) echo starts >> log; sleep 1; echo runs >> log ;;
    exec) sleep 9 ;;
    rm) echo deleted >> log ;;
esac
"#;

/// A shell writes the script. If the test did it, another test could start a program at this moment, and Linux does not
/// start a script that somebody still has open.
fn docker_in(folder: &Path, script: &str) -> String {
    let docker = folder.join("docker");
    let write = r#"printf '%s' "$1" > "$2" && chmod +x "$2""#;
    let mut shell = Command::new("sh");
    let shell = shell.args(["-c", write, "sh", script]).arg(&docker);
    assert!(shell.status().unwrap().success());
    // macOS checks a new program when it first starts, which can take half a second. The tests count the time, so this
    // happens before them.
    assert!(
        Command::new(&docker)
            .arg("info")
            .output()
            .unwrap()
            .status
            .success()
    );
    docker.to_str().unwrap().to_owned()
}

#[tokio::test]
async fn tool_06_a_container_that_is_made_too_late_is_deleted() {
    let folder = env::temp_dir().join(format!("hobha-slow-docker-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let container = Container::with(&[&docker_in(&folder, DOCKER)]);
    let given_up = timeout(Duration::from_millis(600), container.run("echo tea", &[])).await;
    assert!(given_up.is_err());
    assert!(folder.join("asked").exists(), "it was asked for");
    assert!(!folder.join("container").exists(), "it is not there yet");
    sleep(Duration::from_secs(2)).await;
    let is_left = folder.join("container").exists();
    fs::remove_dir_all(folder).unwrap();
    assert!(!is_left);
}

#[tokio::test]
async fn tool_06_a_refused_delete_is_asked_for_again() {
    let folder = env::temp_dir().join(format!("hobha-busy-docker-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let container = Container::with(&[&docker_in(&folder, BUSY_DOCKER)]);
    container.run("echo tea", &[]).await.unwrap();
    let there = folder.join("container");
    let is_gone = timeout(Duration::from_secs(20), async {
        while there.exists() {
            sleep(Duration::from_millis(100)).await;
        }
    });
    let is_gone = is_gone.await.is_ok();
    fs::remove_dir_all(folder).unwrap();
    assert!(is_gone);
}

#[tokio::test]
async fn tool_06_nothing_is_deleted_while_it_is_starting() {
    // Given up during the start, and after it.
    for wait in [600, 2500] {
        let folder = format!("hobha-careful-docker-{}-{wait}", std::process::id());
        let folder = env::temp_dir().join(folder);
        fs::create_dir_all(&folder).unwrap();
        let container = Container::with(&[&docker_in(&folder, CAREFUL_DOCKER)]);
        let given_up = timeout(Duration::from_millis(wait), container.run("echo tea", &[])).await;
        let log = || fs::read_to_string(folder.join("log")).unwrap_or_default();
        let deleted = timeout(Duration::from_secs(10), async {
            while !log().contains("deleted") {
                sleep(Duration::from_millis(50)).await;
            }
        });
        let _ = deleted.await;
        sleep(Duration::from_millis(1200)).await; // nothing more may happen
        let done = log();
        fs::remove_dir_all(&folder).unwrap();
        assert!(given_up.is_err(), "after {wait} ms: {given_up:?}");
        assert_eq!(done, "starts\nruns\ndeleted\n", "after {wait} ms");
    }
}

/// Each test has a runtime of its own, and all tasks in it end with the test. A container that is starting at that moment
/// must be deleted nevertheless.
#[test]
fn tool_06_the_delete_after_a_start_does_not_need_the_runtime() {
    let folder = env::temp_dir().join(format!("hobha-ending-docker-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let container = Container::with(&[&docker_in(&folder, CAREFUL_DOCKER)]);
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let given_up = runtime.block_on(async {
        timeout(Duration::from_millis(600), container.run("echo tea", &[])).await
    });
    drop(runtime);
    std::thread::sleep(Duration::from_millis(2500));
    let done = fs::read_to_string(folder.join("log")).unwrap_or_default();
    fs::remove_dir_all(&folder).unwrap();
    assert!(given_up.is_err(), "{given_up:?}");
    assert_eq!(done, "starts\nruns\ndeleted\n");
}
