//! With real containers. They need Docker or Podman, and the image that Settings downloads:
//!
//!     cargo test -p hobha-sandbox --test real -- --ignored

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs};

use hobha_sandbox::*;
use hobha_tools::{Answer, GrantPolicy, Mode, Tool, UsersFiles, Workspace};
use serde_json::json;
use tokio::sync::OnceCell;
use tokio::time::{sleep, timeout};

/// Gets the image if it is not there. Without Docker and Podman the tests fail. They are never left out in silence.
async fn container() -> Container {
    static READY: OnceCell<()> = OnceCell::const_new();
    let get = || async {
        let container = Container::default();
        if container.state().await == State::NoImage {
            container.get_image().await.unwrap();
        }
        assert_eq!(container.state().await, State::Ready);
    };
    READY.get_or_init(get).await;
    Container::default()
}

async fn run(command: &str) -> Ran {
    container().await.run(command, &[]).await.unwrap()
}

fn program() -> &'static str {
    let docker = Command::new("docker").arg("version").output();
    if docker.is_ok_and(|output| output.status.success()) {
        "docker"
    } else {
        "podman"
    }
}

/// The containers for commands that are there now.
fn containers() -> BTreeSet<String> {
    let mut command = Command::new(program());
    command.args([
        "ps",
        "-a",
        "--filter",
        "name=^hobha-bash-",
        "--format",
        "{{.Names}}",
    ]);
    let output = command.output().unwrap();
    assert!(output.status.success());
    let names = String::from_utf8(output.stdout).unwrap();
    names.lines().map(str::to_owned).collect()
}

/// Waits until all of these are gone. By itself, a container would end only much later.
async fn gone(names: &BTreeSet<String>) {
    let begun = Instant::now();
    while !containers().is_disjoint(names) {
        let all = ["ps", "-a", "--filter", "name=^hobha-bash-"];
        if begun.elapsed() > Duration::from_secs(40) {
            let there = Command::new(program()).args(all).output().unwrap();
            panic!("still there: {}", String::from_utf8_lossy(&there.stdout));
        }
        sleep(Duration::from_millis(300)).await;
    }
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn sec_05_a_command_is_locked_in() {
    let ran = run(r#"
        id -u
        grep -E 'CapEff|NoNewPrivs' /proc/self/status | tr -d '\t'
        touch /etc/new /usr/new /home/new 2>&1 | grep -c 'Read-only file system'
        python3 - <<'END'
import socket
for address in ["1.1.1.1", "192.168.65.254", "172.17.0.1"]:
    try:
        socket.create_connection((address, 443), 2)
        print("reached", address)
    except OSError as error:
        print(error.strerror)
END
        getent hosts host.docker.internal example.com || echo no names
        tail -n +3 /proc/net/dev | cut -d: -f1 | tr -d ' ' | grep -v '^lo$' | grep -vE 'tunl|sit|gre|ip6|erspan|vti' | wc -l
        ls /var/run/docker.sock /mnt/c /host 2>&1 | grep -c 'No such file'
        env | grep -ic proxy=.
        read answer; echo "answer: $answer"
    "#)
    .await;
    let expected = "65534\nCapEff:0000000000000000\nNoNewPrivs:1\n3\n\
                    Network is unreachable\nNetwork is unreachable\nNetwork is unreachable\n\
                    no names\n0\n3\n0\nanswer: \n";
    assert_eq!(ran.output, expected);
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_memory_and_room_for_files_are_limited() {
    let ran = run(r#"
        python3 -c 'print(len(bytearray(200 * 10**6)))'
        python3 -c 'print(len(bytearray(900 * 10**6)))'; echo "code $?"
        head -c 400M /dev/zero > /work/big; stat -c %s /work/big
        exit 3
    "#)
    .await;
    assert!(ran.output.starts_with("200000000\n"), "{}", ran.output);
    assert!(ran.output.contains("code 137"), "{}", ran.output);
    assert!(!ran.output.contains("900000000"), "{}", ran.output);
    assert!(ran.output.contains("\n209715200\n"), "{}", ran.output);
    assert_eq!(ran.code, Some(3));
    assert_eq!(ran.files, Files::TooMuch);
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_a_command_that_never_ends_is_stopped() {
    let container = container().await.limited_to(Duration::from_secs(4));
    let begun = Instant::now();
    let ran = container.run("echo first; yes tea", &[]).await.unwrap();
    assert!(begun.elapsed() < Duration::from_secs(30));
    assert_eq!((ran.code, &ran.files), (None, &Files::Unknown));
    assert!(ran.output.starts_with("first\ntea\n"));
    assert!(ran.output.len() < 50_000);
    gone(&containers()).await;
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_programs_that_are_left_behind_end_too() {
    let begun = Instant::now();
    let ran = run("sleep 50 & echo hi").await;
    assert_eq!((ran.output.as_str(), ran.code), ("hi\n", Some(0)));
    assert!(begun.elapsed() < Duration::from_secs(30));
    // It starts itself again and again, until the limit is reached.
    let bomb = timeout(
        Duration::from_secs(100),
        run("bomb() { bomb | bomb & }; bomb; sleep 1; echo survived"),
    );
    assert!(bomb.await.unwrap().output.len() < 50_000);
    gone(&containers()).await;
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_a_command_that_is_given_up_ends_with_its_container() {
    let container = container().await;
    let working = container.run("sleep 50", &[]);
    let given_up = timeout(Duration::from_secs(6), working).await;
    assert!(given_up.is_err());
    gone(&containers()).await;
}

/// Docker first makes a container and then starts it. Nothing may be left if it is given up between the two.
#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_a_start_that_is_given_up_leaves_nothing() {
    let container = &container().await;
    let starts = [
        20, 50, 100, 150, 200, 250, 300, 350, 400, 500, 600, 800, 1000, 1300, 1600, 2000,
    ]
    .map(|wait| async move {
        let started = container.run("sleep 50", &[]);
        assert!(timeout(Duration::from_millis(wait), started).await.is_err());
    });
    futures::future::join_all(starts).await;
    sleep(Duration::from_secs(8)).await;
    gone(&containers()).await;
}

/// A folder that is deleted at the end.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
#[ignore = "needs Docker or Podman"]
async fn tool_06_files_come_back_by_the_rules_of_write_file() {
    let folder = Folder(env::temp_dir().join(format!("hobha-bash-{}", std::process::id())));
    let workspace = Workspace::new(folder.0.join("workspace"));
    workspace.write("prices.csv", "tea,2\ncoffee,3\n").unwrap();
    workspace.write("old.md", "Old").unwrap();
    let users = UsersFiles::new(&["Report.md".into()]);
    let bash = Bash::new(Arc::new(container().await), workspace.clone(), users);
    let command = r#"
        python3 -c 'import csv; print(sum(int(row[1]) for row in csv.reader(open("prices.csv"))))' | tee sum.txt
        rm old.md
        echo more >> prices.csv
        echo '<script>' > page.html; echo x > report.md; printf '\xff\xfe' > bytes.txt
        head -c 1000001 /dev/zero | tr '\0' a > long.txt
        ln -s /etc/passwd link.txt; mkdir folder; echo x > folder/inside.txt
        printf 'a\0b\n'
        head -c 2000000 /dev/zero > zeros.txt
        python3 -c 'print("চাহ " * 200000)' > long.md
    "#;
    let mut policy = GrantPolicy::default();
    policy.set("Sam", BASH, Mode::Allow);
    let Answer::Granted(granted) = policy.check(&"Sam", BASH, json!({ "command": command })) else {
        panic!("it is allowed");
    };
    let said = bash.call(granted).await.unwrap().text;
    assert!(said.starts_with("5\na\0b\n\n"), "{said}");
    assert!(said.contains("Saved: "), "{said}");
    // Eight things are refused, and five of them are named.
    let refused = said.split("Not saved:\n").nth(1).unwrap();
    assert_eq!(refused.lines().count(), 6, "{said}");
    assert!(refused.ends_with("and 3 more"), "{said}");
    assert_eq!(workspace.files(), ["old.md", "prices.csv", "sum.txt"]);
    assert_eq!(workspace.read("sum.txt").unwrap(), "5\n");
    assert_eq!(workspace.read("old.md").unwrap(), "Old");
    assert_eq!(
        workspace.read("prices.csv").unwrap(),
        "tea,2\ncoffee,3\nmore\n"
    );
}
