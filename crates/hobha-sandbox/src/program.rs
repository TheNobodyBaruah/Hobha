//! Talks to the program of Docker or Podman, as somebody in a terminal would.

use std::collections::VecDeque;
use std::env;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

/// What a program says. If that is too much, only the start and the end are kept.
#[derive(Debug)]
pub struct Heard {
    start: Vec<u8>,
    end: VecDeque<u8>,
    left_out: usize,
    most_at_start: usize,
    most_at_end: usize,
}

impl Heard {
    pub fn new(most_at_start: usize, most_at_end: usize) -> Heard {
        Heard {
            start: Vec::new(),
            end: VecDeque::new(),
            left_out: 0,
            most_at_start,
            most_at_end,
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        let room = self.most_at_start - self.start.len();
        let (start, end) = bytes.split_at(room.min(bytes.len()));
        self.start.extend_from_slice(start);
        self.end.extend(end);
        let too_much = self.end.len().saturating_sub(self.most_at_end);
        self.end.drain(..too_much);
        self.left_out += too_much;
    }

    /// Everything, or nothing if something was left out.
    pub fn whole(self) -> Option<Vec<u8>> {
        let mut all = self.start;
        all.extend(self.end);
        (self.left_out == 0).then_some(all)
    }

    pub fn text(&self) -> String {
        let end: Vec<u8> = self.end.iter().copied().collect();
        if self.left_out == 0 {
            let all = [self.start.as_slice(), &end].concat();
            return String::from_utf8_lossy(&all).into_owned();
        }
        let (start, end) = (
            String::from_utf8_lossy(&self.start),
            String::from_utf8_lossy(&end),
        );
        format!("{start}\n[{} bytes left out]\n{end}", self.left_out)
    }

    async fn listen(&mut self, mut to: impl AsyncRead + Unpin) -> io::Result<()> {
        let mut some = vec![0; 16 * 1024];
        loop {
            match to.read(&mut some).await? {
                0 => return Ok(()),
                read => self.add(&some[..read]),
            }
        }
    }
}

/// How a program ended.
#[derive(Debug)]
pub struct End {
    pub code: Option<i32>,
    /// What it complained about.
    pub complaint: String,
}

/// Starts a program, gives it the input, and listens until it ends. If the future is dropped, the program ends, and
/// what was heard until then is still there.
pub async fn ask(
    program: &str,
    arguments: &[&str],
    input: &[u8],
    heard: &mut Heard,
) -> io::Result<End> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(folders) = folders_for(program) {
        command.env("PATH", folders);
    }
    #[cfg(windows)]
    command.creation_flags(NO_WINDOW);
    let mut child = command.spawn()?;
    let missing = || io::Error::other("the program has no input or output");
    let mut stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let stderr = child.stderr.take().ok_or_else(missing)?;
    let mut complaint = Heard::new(2_000, 0);
    // All at the same time. A program that nobody listens to stops reading at some point, and both would wait forever.
    let give = async move {
        // It may end before it has read everything, which is not a mistake.
        let _ = stdin.write_all(input).await;
        let _ = stdin.shutdown().await;
    };
    let ((), heard, complaints) =
        tokio::join!(give, heard.listen(stdout), complaint.listen(stderr));
    heard?;
    complaints?;
    let status = child.wait().await?;
    Ok(End {
        code: status.code(),
        complaint: complaint.text().trim().to_owned(),
    })
}

/// Starts a program and waits for its end. This blocks, so it is for a thread of its own. That thread goes on even if the
/// runtime ends, and with it all tasks.
pub fn ask_and_block(program: &str, arguments: &[&str]) -> io::Result<End> {
    let mut command = std::process::Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(folders) = folders_for(program) {
        command.env("PATH", folders);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(NO_WINDOW);
    }
    let output = command.output()?;
    let complaint = String::from_utf8_lossy(&output.stderr);
    Ok(End {
        code: output.status.code(),
        complaint: complaint.trim().chars().take(2_000).collect(),
    })
}

/// Docker starts helpers that lie next to it, for example for a download. An app that was started from the desktop of a
/// Mac does not know that folder. So if the program was found by its whole path, its folder is added to the others.
fn folders_for(program: &str) -> Option<OsString> {
    let own = Path::new(program).parent()?;
    if own.as_os_str().is_empty() {
        return None; // only a name, so it was found in a folder that is known
    }
    let known = env::var_os("PATH").unwrap_or_default();
    env::join_paths(env::split_paths(&known).chain([own.to_owned()])).ok()
}

/// How long to wait before a program that failed is started again.
const AGAIN: Duration = Duration::from_secs(1);

/// Starts a program that nobody waits for. If it fails, it is started again and again, but not after `at_most`. When
/// Hobha closes, the one that runs at that moment goes on, and no other is started.
pub fn insist(program: &str, arguments: &[&str], at_most: Duration) {
    let mut command = std::process::Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(NO_WINDOW);
    }
    let begun = Instant::now();
    // The first one starts here and not in the thread, because Hobha may be closing.
    let mut running = command.spawn();
    let name = format!("{program} {}", arguments.join(" "));
    thread::spawn(move || {
        loop {
            match running.and_then(|child| child.wait_with_output()) {
                Ok(end) if end.status.success() => return,
                Ok(end) => {
                    let complaint = String::from_utf8_lossy(&end.stderr);
                    eprintln!("\"{name}\" did not work: {}", complaint.trim());
                }
                Err(error) => eprintln!("\"{name}\" could not be started: {error}"),
            }
            if begun.elapsed() + AGAIN > at_most {
                return;
            }
            thread::sleep(AGAIN);
            running = command.spawn();
        }
    });
}

/// Otherwise Windows opens a black window for each start.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_06_helpers_next_to_docker_are_found() {
        let docker = env::temp_dir().join("docker");
        let folders = folders_for(docker.to_str().unwrap()).unwrap();
        let folders: Vec<_> = env::split_paths(&folders).collect();
        assert_eq!(folders.last().unwrap(), docker.parent().unwrap());
        assert!(folders.len() > 1);
        assert_eq!(folders_for("docker"), None);
    }

    #[test]
    fn tool_06_of_a_long_output_the_start_and_the_end_are_kept() {
        let mut heard = Heard::new(4, 3);
        heard.add(b"ab");
        assert_eq!(heard.text(), "ab");
        heard.add(b"cdef");
        assert_eq!(heard.text(), "abcdef");
        heard.add(b"ghi");
        heard.add(b"j");
        assert_eq!(heard.text(), "abcd\n[3 bytes left out]\nhij");
        assert_eq!(heard.whole(), None);
        let mut short = Heard::new(4, 0);
        short.add(b"tea");
        assert_eq!(short.whole(), Some(b"tea".to_vec()));
    }
}
