//! The model in a separate process. ONNX Runtime does not give all its memory back when a model is closed: after
//! six times, more than a gigabyte was lost. When a process ends, all of it is free again. And if the model
//! crashes, Hobha goes on.
//!
//! The two sides talk in lines of JSON: one question, one answer.

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use hobha_context::{Embedder, ModelProblem};
use serde::{Deserialize, Serialize};

use crate::{broken, open_here};

/// With this as its first argument, a program calls [`answer`] and does nothing else.
pub const SEARCH_MODEL: &str = "--search-model";

#[derive(Serialize, Deserialize)]
enum Question {
    Passages(Vec<String>),
    Question(String),
}

/// The numbers for each text, or what went wrong. The first answer comes without a question, when the model is
/// open, and has no numbers.
type Answer = Result<Vec<Vec<f32>>, String>;

pub(crate) struct Helper {
    process: Child,
    questions: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Helper {
    pub(crate) fn start(
        program: &PathBuf,
        runtime: &PathBuf,
        home: &PathBuf,
    ) -> Result<Helper, ModelProblem> {
        let mut command = Command::new(program);
        command
            .arg(SEARCH_MODEL)
            .args([runtime, home])
            // Some builds of ONNX Runtime report to Microsoft. Hobha does not use those. If one ever comes in by
            // mistake, this turns it off.
            .env("ORT_DISABLE_TELEMETRY", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no black window
        let mut process = command.spawn().map_err(broken)?;
        let (Some(questions), Some(answers)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(broken("no connection to the helper"));
        };
        let mut helper = Helper {
            process,
            questions,
            answers: BufReader::new(answers),
        };
        helper.answer()?;
        Ok(helper)
    }

    fn ask(&mut self, question: &Question) -> Result<Vec<Vec<f32>>, ModelProblem> {
        let mut line = serde_json::to_vec(question).map_err(broken)?;
        line.push(b'\n');
        self.questions.write_all(&line).map_err(broken)?;
        self.answer()
    }

    fn answer(&mut self) -> Result<Vec<Vec<f32>>, ModelProblem> {
        let mut line = String::new();
        self.answers.read_line(&mut line).map_err(broken)?;
        if line.is_empty() {
            return Err(broken("the helper has ended"));
        }
        let answer: Answer = serde_json::from_str(&line).map_err(broken)?;
        answer.map_err(broken)
    }
}

impl Embedder for Helper {
    fn passages(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem> {
        self.ask(&Question::Passages(texts.to_vec()))
    }

    fn question(&mut self, text: &str) -> Result<Vec<f32>, ModelProblem> {
        let mut one = self.ask(&Question::Question(text.to_owned()))?;
        one.pop().ok_or_else(|| broken("no answer"))
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait(); // or Linux and macOS would keep a trace of it
    }
}

/// The other side of [`Helper`]. `given` are the arguments after [`SEARCH_MODEL`]. It ends when nobody can ask
/// any more, so it never stays behind.
pub fn answer(given: impl Iterator<Item = OsString>) -> io::Result<()> {
    let mut answers = io::stdout().lock();
    let mut say = |answer: Answer| {
        serde_json::to_writer(&mut answers, &answer)?;
        answers.write_all(b"\n")?;
        answers.flush()
    };
    let folders: Vec<PathBuf> = given.map(PathBuf::from).collect();
    let [runtime, home] = folders.as_slice() else {
        return say(Err("two folders are missing".into()));
    };
    let mut model = match open_here(runtime, home) {
        Ok(model) => model,
        Err(problem) => return say(Err(problem.details)),
    };
    say(Ok(Vec::new()))?;
    for line in io::stdin().lock().lines() {
        let answer = match serde_json::from_str(&line?)? {
            Question::Passages(texts) => model.passages(&texts),
            Question::Question(text) => model.question(&text).map(|numbers| vec![numbers]),
        };
        say(answer.map_err(|problem| problem.details))?;
    }
    Ok(())
}
