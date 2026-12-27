//! Reading a file in a separate process.

use std::alloc::System;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use cap::Cap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::time::timeout;

use crate::{Format, MOST_FILE, MOST_TEXT, Page, Unreadable, read};

/// With this as its first argument, a program calls [`answer`] and does nothing else.
pub const READ_DOCUMENT: &str = "--read-document";
/// After this, the process is stopped.
const READ_LIMIT: Duration = Duration::from_secs(120);
/// In JSON, some letters need up to six times their space, but hardly ever all of them.
const MOST_ANSWER: u64 = 3 * MOST_TEXT as u64;

/// A small file can unpack into many gigabytes. With more than this, the process that reads it ends itself.
const MOST_MEMORY: usize = 1024 * 1024 * 1024;

/// Every program with this crate gets its memory through here. Only [`answer`] sets a limit, so nothing
/// changes for the app itself.
#[global_allocator]
static MEMORY: Cap<System> = Cap::new(System, usize::MAX);

/// Whatever can read a file.
#[async_trait]
pub trait ReadFile: Send + Sync {
    /// The name only says what kind of file it is.
    async fn read(&self, name: &str, bytes: Vec<u8>) -> Result<Vec<Page>, Unreadable>;
}

/// Starts a process for each file, and stops it if it takes too long.
#[derive(Debug, Clone)]
pub struct Reader {
    program: PathBuf,
    arguments: Vec<OsString>,
    limit: Duration,
}

impl Reader {
    /// `program` must call [`answer`] when it is started with [`READ_DOCUMENT`].
    #[must_use]
    pub fn new(program: PathBuf) -> Reader {
        Reader {
            program,
            arguments: vec![READ_DOCUMENT.into()],
            limit: READ_LIMIT,
        }
    }

    #[must_use]
    pub fn with_limit(self, limit: Duration) -> Reader {
        Reader { limit, ..self }
    }
}

#[async_trait]
impl ReadFile for Reader {
    async fn read(&self, name: &str, bytes: Vec<u8>) -> Result<Vec<Page>, Unreadable> {
        let format = Format::of(name)?;
        if bytes.len() > MOST_FILE {
            return Err(Unreadable::TooLarge);
        }
        // The process is told only the kind of file, never its name.
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .arg(
                serde_json::to_string(&format)
                    .unwrap_or_default()
                    .trim_matches('"'),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true); // also when this function is given up halfway
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // no black window
        let Ok(mut child) = command.spawn() else {
            eprintln!("The process that reads documents could not be started.");
            return Err(Unreadable::Damaged);
        };
        let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Unreadable::Damaged);
        };
        let work = async {
            let send = async move {
                // An error means that the process ended early. Then its answer says why, or is missing.
                let _ = input.write_all(&bytes).await;
                drop(input);
            };
            let mut answer = Vec::new();
            let mut output = output.take(MOST_ANSWER);
            // Both at once. One after the other, each side could wait for the other forever.
            let ((), received) = tokio::join!(send, output.read_to_end(&mut answer));
            received.ok()?;
            serde_json::from_slice(&answer).ok()
        };
        match timeout(self.limit, work).await {
            Ok(Some(answer)) => answer,
            Ok(None) => Err(Unreadable::Damaged), // it crashed
            Err(_) => Err(Unreadable::TookTooLong),
        }
    }
}

/// The other side of [`Reader`]: reads the file from the input, and writes the answer.
pub fn answer(format: Option<&str>) -> io::Result<()> {
    // The error is that more is in use already, which cannot be.
    let _ = MEMORY.set_limit(MOST_MEMORY);
    std::panic::set_hook(Box::new(|_| {})); // nobody reads what a panic says here
    let format = serde_json::from_value(format.unwrap_or_default().into());
    let mut bytes = Vec::new();
    io::stdin()
        .take(MOST_FILE as u64 + 1)
        .read_to_end(&mut bytes)?;
    let answer = match format {
        Ok(format) => read(format, &bytes),
        Err(_) => Err(Unreadable::UnknownFormat),
    };
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &answer)?;
    output.flush()
}
