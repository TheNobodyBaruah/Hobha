//! A model in a separate process. ONNX Runtime does not give all its memory back when a model is closed: after
//! six times, more than a gigabyte was lost. When a process ends, all of it is free again. And if the model
//! crashes, Hobha goes on.
//!
//! The two sides talk in lines of JSON: one question, one answer. After an answer, plain bytes may follow.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// This side of the connection. The process ends with it.
pub struct Helper {
    process: Arc<Mutex<Child>>,
    questions: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Helper {
    /// Starts `program` with `work` as its first argument, which tells it what to do, and then the folder with ONNX
    /// Runtime and the one with the model.
    pub fn start(program: &Path, work: &str, runtime: &Path, home: &Path) -> io::Result<Helper> {
        let mut command = Command::new(program);
        command
            .arg(work)
            .args([runtime, home])
            // Some builds of ONNX Runtime report to Microsoft. Hobha does not use those. If one ever comes in by
            // mistake, this turns it off.
            .env("ORT_DISABLE_TELEMETRY", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no black window
        let mut process = command.spawn()?;
        let (Some(questions), Some(answers)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(io::Error::other("no connection to the helper"));
        };
        Ok(Helper {
            process: Arc::new(Mutex::new(process)),
            questions,
            answers: BufReader::new(answers),
        })
    }

    pub fn ask(&mut self, question: &impl Serialize) -> io::Result<()> {
        say(&mut self.questions, question)
    }

    pub fn answer<T: DeserializeOwned>(&mut self) -> io::Result<T> {
        let mut line = String::new();
        self.answers.read_line(&mut line)?;
        if line.is_empty() {
            return Err(io::Error::other("the helper has ended"));
        }
        Ok(serde_json::from_str(&line)?)
    }

    /// The bytes that follow an answer, if it said that there are so many.
    pub fn bytes(&mut self, count: usize) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        // It grows with what really comes, so a wrong number cannot fill the memory at once.
        let found = (&mut self.answers)
            .take(count as u64)
            .read_to_end(&mut bytes)?;
        if found < count {
            return Err(io::Error::other("the helper has ended"));
        }
        Ok(bytes)
    }

    /// Ends the process if `work` takes longer than this. Then `work` sees that the helper has ended.
    pub fn within<T>(&mut self, limit: Duration, work: impl FnOnce(&mut Helper) -> T) -> T {
        let process = self.process.clone();
        let (done, wait) = channel::<()>();
        let watch = move || {
            if wait.recv_timeout(limit) == Err(RecvTimeoutError::Timeout) {
                end(&process);
            }
        };
        if let Err(error) = thread::Builder::new().spawn(watch) {
            eprintln!("Nobody watches how long a helper takes: {error}");
        }
        let result = work(self);
        drop(done);
        result
    }
}

fn end(process: &Mutex<Child>) {
    let mut process = process.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = process.kill();
    let _ = process.wait(); // or Linux and macOS would keep a trace of it
}

impl Drop for Helper {
    fn drop(&mut self) {
        end(&self.process);
    }
}

/// One line of JSON. Both sides use it.
pub fn say(to: &mut impl Write, what: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}
