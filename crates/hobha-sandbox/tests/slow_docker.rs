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

/// A shell writes the script. If the test did it, another test could start a program at this moment, and Linux does not
/// start a script that somebody still has open.
fn docker_in(folder: &Path) -> String {
    let docker = folder.join("docker");
    let write = r#"printf '%s' "$1" > "$2" && chmod +x "$2""#;
    let mut shell = Command::new("sh");
    let shell = shell.args(["-c", write, "sh", DOCKER]).arg(&docker);
    assert!(shell.status().unwrap().success());
    docker.to_str().unwrap().to_owned()
}

#[tokio::test]
async fn tool_06_a_container_that_is_made_too_late_is_deleted() {
    let folder = env::temp_dir().join(format!("hobha-slow-docker-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let container = Container::with(&[&docker_in(&folder)]);
    let given_up = timeout(Duration::from_millis(600), container.run("echo tea", &[])).await;
    assert!(given_up.is_err());
    assert!(folder.join("asked").exists(), "it was asked for");
    assert!(!folder.join("container").exists(), "it is not there yet");
    sleep(Duration::from_secs(2)).await;
    let is_left = folder.join("container").exists();
    fs::remove_dir_all(folder).unwrap();
    assert!(!is_left);
}
