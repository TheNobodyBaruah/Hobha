//! The search model in a process of its own.

use std::ffi::OsString;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use hobha_context::{Embedder, ModelProblem};
use hobha_onnx::{Helper, say};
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

pub(crate) struct Remote(Helper);

impl Remote {
    pub(crate) fn start(
        program: &Path,
        runtime: &Path,
        home: &Path,
    ) -> Result<Remote, ModelProblem> {
        let helper = Helper::start(program, SEARCH_MODEL, runtime, home);
        let mut remote = Remote(helper.map_err(broken)?);
        remote.answer()?;
        Ok(remote)
    }

    fn ask(&mut self, question: &Question) -> Result<Vec<Vec<f32>>, ModelProblem> {
        self.0.ask(question).map_err(broken)?;
        self.answer()
    }

    fn answer(&mut self) -> Result<Vec<Vec<f32>>, ModelProblem> {
        let answer: Answer = self.0.answer().map_err(broken)?;
        answer.map_err(broken)
    }
}

impl Embedder for Remote {
    fn passages(&mut self, texts: &[String]) -> Result<Vec<Vec<f32>>, ModelProblem> {
        self.ask(&Question::Passages(texts.to_vec()))
    }

    fn question(&mut self, text: &str) -> Result<Vec<f32>, ModelProblem> {
        let mut one = self.ask(&Question::Question(text.to_owned()))?;
        one.pop().ok_or_else(|| broken("no answer"))
    }
}

/// The other side of [`Remote`]. `given` are the arguments after [`SEARCH_MODEL`]. It ends when nobody can ask
/// any more, so it never stays behind.
pub fn answer(given: impl Iterator<Item = OsString>) -> io::Result<()> {
    let mut answers = io::stdout().lock();
    let mut say = |answer: Answer| say(&mut answers, &answer);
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
