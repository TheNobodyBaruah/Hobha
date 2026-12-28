//! One container for each command, with Docker or Podman (TOOL-06).

use std::io;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use hobha_tools::{MOST_FILES, MOST_LETTERS};
use tokio::sync::oneshot;
use tokio::time::error::Elapsed;
use tokio::time::timeout;
use uuid::Uuid;

use crate::archive::{pack, unpack};
use crate::program::{End, Heard, ask, ask_to_the_end, insist};
use crate::{File, Files, Ran, Sandbox, State};

/// The official image of Python, on Debian: `python:3.14-slim-trixie` of 2026-12-23. The long number stands for its
/// content, so nobody can put another one in its place. It is the same for Intel and for Apple's processors.
const IMAGE: &str = "docker.io/library/python@sha256:6d1ef73b35eb9aa9e2e268517bc82e2e8ec7a74dbac397b46c70b020331084d0";

/// How long a command may take (the owner's decision).
pub const COMMAND: Duration = Duration::from_secs(60);
/// How long everything around it may take, each time.
const STEP: Duration = Duration::from_secs(20);
/// The container ends by itself after so many seconds, also if Hobha has crashed.
const LIFE: Duration = Duration::from_secs(150);
/// How long Docker may take to say whether it runs.
const LOOK: Duration = Duration::from_secs(8);
const DOWNLOAD: Duration = Duration::from_secs(30 * 60);

/// How much of the start and of the end of the output is kept, in bytes.
const OUTPUT: usize = 20_000;
/// All the files that a folder can have, and some room for their names.
const ARCHIVE: usize = MOST_FILES * MOST_LETTERS + 10_000_000;

/// The command comes through the input, because Windows allows only short arguments. The input of the command itself
/// is empty, so that nothing waits for an answer.
const RUN: &str = r#"command=$(cat); exec bash -c "$command" bash </dev/null 2>&1"#;

/// Docker adds these from the user's settings, and they can have a password in them. There is no network anyway.
const PROXIES: [&str; 10] = [
    "HTTP_PROXY=",
    "HTTPS_PROXY=",
    "FTP_PROXY=",
    "ALL_PROXY=",
    "NO_PROXY=",
    "http_proxy=",
    "https_proxy=",
    "ftp_proxy=",
    "all_proxy=",
    "no_proxy=",
];

/// Where the programs are. An app that was started from the desktop of a Mac only knows a few folders, so the usual
/// places are named too.
const PROGRAMS: [&str; 6] = [
    "docker",
    "/usr/local/bin/docker",
    "/Applications/Docker.app/Contents/Resources/bin/docker",
    "podman",
    "/opt/podman/bin/podman",
    "/opt/homebrew/bin/podman",
];

/// Docker or Podman on this computer.
pub struct Container {
    programs: Vec<String>,
    /// The one that works.
    found: Mutex<Option<String>>,
    /// How long a command may take.
    limit: Duration,
}

impl Default for Container {
    fn default() -> Container {
        Container::with(&PROGRAMS)
    }
}

impl Container {
    /// Looks only for these programs, in this order.
    #[must_use]
    pub fn with(programs: &[&str]) -> Container {
        Container {
            programs: programs.iter().map(|name| (*name).to_owned()).collect(),
            found: Mutex::new(None),
            limit: COMMAND,
        }
    }

    /// Commands may take only so long.
    #[must_use]
    pub fn limited_to(self, limit: Duration) -> Container {
        Container { limit, ..self }
    }

    /// The first one that runs. Otherwise it says what is wrong with the first one that is there.
    async fn find(&self) -> Result<String, State> {
        let mut wrong = State::NoProgram;
        for program in &self.programs {
            match system_of(program).await {
                None => {}
                Some(system) if system == "linux" => {
                    *self.found.lock().unwrap() = Some(program.clone());
                    return Ok(program.clone());
                }
                Some(system) if wrong == State::NoProgram => {
                    wrong = match system.as_str() {
                        "windows" => State::WindowsContainers,
                        _ => State::NotRunning,
                    };
                }
                Some(_) => {}
            }
        }
        *self.found.lock().unwrap() = None;
        Err(wrong)
    }

    async fn program(&self) -> Option<String> {
        let found = self.found.lock().unwrap().clone();
        match found {
            Some(program) => Some(program),
            None => self.find().await.ok(),
        }
    }
}

/// The system inside of the containers. It is empty if Docker does not run, and nothing if it is not installed.
async fn system_of(program: &str) -> Option<String> {
    // Docker and Podman have different names for the same thing.
    for question in ["{{.OSType}}", "{{.Host.OS}}"] {
        let mut heard = Heard::new(100, 0);
        let question = ["info", "--format", question];
        let asking = ask(program, &question, &[], &mut heard);
        match timeout(LOOK, asking).await {
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => return None,
            Ok(_) => {
                let system = heard.text().trim().to_lowercase();
                if ["linux", "windows"].contains(&system.as_str()) {
                    return Some(system);
                }
            }
            Err(_) => break, // the second question would take just as long
        }
    }
    Some(String::new())
}

#[async_trait]
impl Sandbox for Container {
    async fn state(&self) -> State {
        let program = match self.find().await {
            Ok(program) => program,
            Err(state) => return state,
        };
        let mut heard = Heard::new(100, 0);
        let question = ["image", "inspect", "--format", "{{.Id}}", IMAGE];
        let asking = ask(&program, &question, &[], &mut heard);
        match timeout(LOOK, asking).await {
            Ok(Ok(End { code: Some(0), .. })) => State::Ready,
            _ => State::NoImage,
        }
    }

    async fn get_image(&self) -> Result<(), String> {
        let program = self.program().await;
        let program = program.ok_or("Docker or Podman does not run.")?;
        let mut heard = Heard::new(100, 0);
        let pulling = ask(&program, &["pull", IMAGE], &[], &mut heard);
        match timeout(DOWNLOAD, pulling).await {
            Ok(Ok(End { code: Some(0), .. })) => Ok(()),
            Ok(Ok(End { complaint, .. })) => Err(format!("It did not work: {complaint}")),
            Ok(Err(error)) => Err(format!("It did not work: {error}")),
            Err(_) => Err("It took too long.".into()),
        }
    }

    async fn run(&self, command: &str, files: &[File]) -> Result<Ran, String> {
        let running = Running::start(self.program().await.ok_or(BROKEN)?).await?;
        running.give(files).await?;

        let mut output = Heard::new(OUTPUT, OUTPUT);
        let arguments = ["exec", "-i", &running.name, "bash", "-c", RUN];
        let working = ask(
            &running.program,
            &arguments,
            command.as_bytes(),
            &mut output,
        );
        let Ok(end) = timeout(self.limit, working).await else {
            return Ok(Ran {
                output: output.text(),
                code: None,
                files: Files::Unknown,
            });
        };
        let end = end.map_err(|error| broken("run a command", &error.to_string()))?;
        let output = output.text();
        // The command complains in its output. So this is from Docker, which could not start it.
        if end.code != Some(0) && output.is_empty() && !end.complaint.is_empty() {
            return Err(broken("run a command", &end.complaint));
        }
        Ok(Ran {
            output,
            code: Some(end.code.unwrap_or(-1)),
            files: running.take().await,
        })
    }
}

const BROKEN: &str = "Commands cannot be run now. The user can see why in Settings.";

/// The details may have the name of the user in them, so they are only for developers.
fn broken(what: &str, why: &str) -> String {
    eprintln!("The sandbox could not {what}: {why}");
    BROKEN.into()
}

/// A container that only waits. It is deleted when this is dropped.
struct Running {
    program: String,
    name: String,
}

impl Running {
    /// Docker makes the container even if the program that asked for it ends too early. So the start always goes on to
    /// its end, in a task of its own. Until then the container belongs to that task, and nobody can delete it: Docker can
    /// answer that a container is deleted, and still go on with its start. If nobody waits for the answer any more, the
    /// container is dropped together with the answer.
    async fn start(program: String) -> Result<Running, String> {
        let running = Running {
            program,
            name: format!("hobha-bash-{}", Uuid::new_v4()),
        };
        let (answer, answered) = oneshot::channel();
        tokio::spawn(async move {
            let arguments = lock_in(&running.name);
            let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
            let end = ask_to_the_end(&running.program, &arguments).await;
            drop(answer.send((running, end)));
        });
        match timeout(STEP, answered).await {
            Ok(Ok((running, end))) => check("start", Ok(end)).map(|()| running),
            Ok(Err(_)) => Err(broken("start", "Hobha closes")),
            Err(_) => Err(broken("start", "it took too long")),
        }
    }

    async fn give(&self, files: &[File]) -> Result<(), String> {
        if files.is_empty() {
            return Ok(());
        }
        let archive = pack(files).map_err(|error| broken("pack the files", &error.to_string()))?;
        let unpacks = ["exec", "-i", &self.name, "tar", "-x", "-C", "/work"];
        let mut heard = Heard::new(100, 0);
        self.step("get the files", &unpacks, &archive, &mut heard)
            .await
    }

    async fn take(&self) -> Files {
        let packs = ["exec", &self.name, "/usr/bin/tar", "-c", "-C", "/work", "."];
        let mut heard = Heard::new(ARCHIVE, 0);
        let packed = self.step("give the files", &packs, &[], &mut heard).await;
        if packed.is_err() {
            return Files::Unknown;
        }
        match heard.whole() {
            None => Files::TooMuch,
            Some(archive) => unpack(&archive, MOST_LETTERS).unwrap_or(Files::Unknown),
        }
    }

    async fn step(
        &self,
        what: &str,
        arguments: &[&str],
        input: &[u8],
        heard: &mut Heard,
    ) -> Result<(), String> {
        let asking = ask(&self.program, arguments, input, heard);
        check(what, timeout(STEP, asking).await)
    }
}

/// Did a step work? If not, developers can read why.
fn check(what: &str, end: Result<io::Result<End>, Elapsed>) -> Result<(), String> {
    match end {
        Ok(Ok(End { code: Some(0), .. })) => Ok(()),
        Ok(Ok(End { complaint, .. })) => Err(broken(what, &complaint)),
        Ok(Err(error)) => Err(broken(what, &error.to_string())),
        Err(_) => Err(broken(what, "it took too long")),
    }
}

/// Docker can refuse this, for example while it is still busy with the same container. So it is asked until it has done
/// it. After its `LIFE` the container is gone anyway.
fn delete(program: &str, name: &str) {
    insist(program, &["rm", "--force", name], LIFE);
}

impl Drop for Running {
    /// Ending the program `docker` does not end the container, so it is deleted by its name. This does not need the
    /// rest of Hobha any more, which may be closing.
    fn drop(&mut self) {
        delete(&self.program, &self.name);
    }
}

/// Everything that a container is started with. Nothing of the computer is in it, not even a folder.
fn lock_in(name: &str) -> Vec<String> {
    let mut arguments: Vec<&str> = vec![
        "run",
        "--detach",
        "--rm",
        "--name",
        name,
        // Only what the user has downloaded in Settings.
        "--pull=never",
        "--network=none",
        // Nothing can be changed but the two folders below, which are in memory and small.
        "--read-only",
        "--tmpfs=/work:rw,noexec,nosuid,nodev,size=200m,mode=1777",
        "--tmpfs=/tmp:rw,noexec,nosuid,nodev,size=64m,mode=1777",
        "--workdir=/work",
        "--env=HOME=/tmp",
        // Nobody, without any special rights and without a way to get some.
        "--user=65534:65534",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        // Limits (the owner's decision).
        "--memory=512m",
        "--memory-swap=512m",
        "--cpus=1",
        "--pids-limit=128",
    ];
    for proxy in &PROXIES {
        arguments.extend(["--env", proxy]);
    }
    let life = LIFE.as_secs().to_string();
    arguments.extend([IMAGE, "sleep", &life]);
    arguments.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_06_a_container_gets_nothing_of_the_computer() {
        let arguments = lock_in("hobha-bash-1");
        for needed in [
            "--network=none",
            "--read-only",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--user=65534:65534",
            "--memory=512m",
            "--memory-swap=512m",
            "--pids-limit=128",
            "--pull=never",
        ] {
            assert!(arguments.iter().any(|one| one == needed), "{needed}");
        }
        let opens = [
            "-v",
            "--volume",
            "--mount",
            "--privileged",
            "--device",
            "-p",
            "--publish",
        ];
        let opened = arguments.iter().find(|one| {
            let name = one.split('=').next().unwrap_or_default();
            opens.contains(&name)
        });
        assert_eq!(opened, None);
        assert!(arguments.iter().all(|one| !one.contains(".sock")));
    }

    #[tokio::test]
    async fn tool_06_without_docker_and_podman_nothing_runs() {
        let nothing = Container::with(&["there-is-no-such-program"]);
        assert_eq!(nothing.state().await, State::NoProgram);
        assert_eq!(nothing.run("echo tea", &[]).await, Err(BROKEN.into()));
        assert!(nothing.get_image().await.is_err());
        // It is a program, but it knows nothing about containers.
        let other = Container::with(&["there-is-no-such-program", "cargo"]);
        assert_eq!(other.state().await, State::NotRunning);
    }

    /// A pretend Docker that needs a second for each start, and writes down what it did.
    #[cfg(unix)]
    #[tokio::test]
    async fn tool_06_nothing_is_deleted_while_it_is_starting() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Instant;
        use std::{env, fs};

        let folder = env::temp_dir().join(format!("hobha-docker-{}", Uuid::new_v4()));
        fs::create_dir(&folder).unwrap();
        let (program, log) = (folder.join("docker"), folder.join("log"));
        let script = format!(
            "#!/bin/sh\ncase $1 in\n info) echo linux;;\n run) echo starts >> '{0}'; sleep 1; echo runs >> '{0}';;\n \
             rm) echo deleted >> '{0}';;\n exec) sleep 9;;\nesac\n",
            log.display()
        );
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let docker = Container::with(&[program.to_str().unwrap()]);
        // Given up during the start, and after it.
        for wait in [300, 2500] {
            let _ = fs::remove_file(&log);
            let given_up = timeout(Duration::from_millis(wait), docker.run("echo tea", &[])).await;
            assert!(given_up.is_err());
            let begun = Instant::now();
            let done = || fs::read_to_string(&log).unwrap_or_default();
            while !done().contains("deleted") && begun.elapsed() < Duration::from_secs(10) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            tokio::time::sleep(Duration::from_millis(1200)).await;
            assert_eq!(done(), "starts\nruns\ndeleted\n", "after {wait} ms");
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
