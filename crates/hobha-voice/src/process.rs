//! The voices in a process of their own.

use std::ffi::OsString;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use hobha_domain::{Speed, Voice};
use hobha_onnx::{Helper, say};
use serde::{Deserialize, Serialize};

use crate::Speech;
use crate::engine::Engine;

/// With this as its first argument, a program calls [`answer`] and does nothing else.
pub const VOICES: &str = "--voices";

/// Reading the files takes about two seconds here. A slow computer may need much longer, but not forever.
const OPENING: Duration = Duration::from_secs(60);
/// Speaking takes about 0.03 seconds for each sign here.
const SPEAKING: Duration = Duration::from_secs(30);
const EACH_SIGN: Duration = Duration::from_millis(250);

#[derive(Serialize, Deserialize)]
struct Question {
    text: String,
    voice: Voice,
    speed: Speed,
}

/// After it come as many numbers of four bytes as `sound` says. The first answer comes without a question, when the
/// model is open, and is empty.
#[derive(Default, Serialize, Deserialize)]
struct Told {
    sound: usize,
    unspoken: Vec<String>,
}

type Answer = Result<Told, String>;

pub(crate) struct Remote(Helper);

impl Remote {
    pub(crate) fn start(program: &Path, runtime: &Path, home: &Path) -> Result<Remote, String> {
        let helper = Helper::start(program, VOICES, runtime, home);
        let mut remote = Remote(helper.map_err(broken)?);
        remote.0.within(OPENING, hear)?;
        Ok(remote)
    }

    pub(crate) fn speak(
        &mut self,
        text: &str,
        voice: Voice,
        speed: Speed,
    ) -> Result<Speech, String> {
        let signs = u32::try_from(text.len()).unwrap_or(u32::MAX);
        let limit = SPEAKING.saturating_add(EACH_SIGN.saturating_mul(signs));
        let question = Question {
            text: text.to_owned(),
            voice,
            speed,
        };
        self.0.within(limit, |helper| {
            helper.ask(&question).map_err(broken)?;
            hear(helper)
        })
    }
}

fn hear(helper: &mut Helper) -> Result<Speech, String> {
    let told = helper.answer::<Answer>().map_err(broken)??;
    let bytes = told.sound.checked_mul(4).ok_or("a wrong length")?;
    let bytes = helper.bytes(bytes).map_err(broken)?;
    let (numbers, _) = bytes.as_chunks::<4>();
    Ok(Speech {
        sound: numbers
            .iter()
            .map(|four| f32::from_le_bytes(*four))
            .collect(),
        unspoken: told.unspoken,
        spent: None,
    })
}

fn broken(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The other side of [`Remote`]. `given` are the arguments after [`VOICES`]. It ends when nobody can ask any more, so
/// it never stays behind.
pub fn answer(given: impl Iterator<Item = OsString>) -> io::Result<()> {
    let mut answers = io::stdout().lock();
    let mut refuse = |why: String| say(&mut answers, &Answer::Err(why));
    let folders: Vec<PathBuf> = given.map(PathBuf::from).collect();
    let [runtime, home] = folders.as_slice() else {
        return refuse("two folders are missing".into());
    };
    let mut engine = match Engine::open(runtime, home) {
        Ok(engine) => engine,
        Err(why) => return refuse(why),
    };
    say(&mut answers, &Answer::Ok(Told::default()))?;
    for line in io::stdin().lock().lines() {
        let Question { text, voice, speed } = serde_json::from_str(&line?)?;
        match engine.speak(&text, voice, speed) {
            Err(why) => say(&mut answers, &Answer::Err(why))?,
            Ok(speech) => {
                let told = Told {
                    sound: speech.sound.len(),
                    unspoken: speech.unspoken,
                };
                say(&mut answers, &Answer::Ok(told))?;
                let bytes = speech.sound.iter().flat_map(|one| one.to_le_bytes());
                answers.write_all(&bytes.collect::<Vec<u8>>())?;
                answers.flush()?;
            }
        }
    }
    Ok(())
}
