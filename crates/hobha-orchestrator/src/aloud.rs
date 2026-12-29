//! What an agent says aloud in one reply (PRD section 7.11).
//!
//! It only keeps the time: which sentence is heard now, and which one comes next. The sound is calculated by a task of
//! its own, so that no click of the user begins that work again.

use std::collections::VecDeque;
use std::future::pending;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hobha_domain::{AgentId, Voice};
use hobha_voice::{Piece, Pieces, RATE, Speech, Spent, VoiceProblem};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::{Chair, Sound, Voices};

/// Opening a sound device takes less than a second. After this long, the sentence is only shown.
const LONGEST_OPENING: Duration = Duration::from_secs(3);
/// How long nobody speaks between two speakers (VOI-05). Each sentence has about 0.3 seconds of silence around it already,
/// so together it is half a second.
pub(crate) const BREATH: Duration = Duration::from_millis(200);
/// There is one number for the loudness in each of these (VOI-03): 20 in a second.
const EACH_LOUDNESS: usize = RATE / 20;
/// This loud is 100.
const LOUD: f32 = 0.2;

/// A sentence that appears now, because its voice begins.
#[derive(Debug, PartialEq)]
pub(crate) struct Sentence {
    pub text: String,
    pub loudness: Vec<u8>,
    pub unspoken: Vec<String>,
}

pub(crate) enum Step {
    Begins(Sentence),
    /// Nobody is heard at this moment.
    Quiet,
    /// The voices have nothing more to do for now, whoever is heard.
    AllCalculated,
    /// The next sentence has no voice, for this reason. Nobody is heard at this moment.
    Failed(&'static str),
}

/// What cloud voices have cost, and is not saved yet (RUN-09). Whoever calculates a sentence writes it here at the moment
/// when it comes, so it counts whatever happens to the sentence then. A clone is the same bill.
#[derive(Clone, Default)]
pub(crate) struct Bill(Arc<Mutex<Vec<(AgentId, Spent)>>>);

impl Bill {
    pub fn take(&self) -> Vec<(AgentId, Spent)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }

    pub fn is_empty(&self) -> bool {
        self.0.lock().unwrap().is_empty()
    }

    /// Nobody else has it, so nothing more will be written on it.
    pub fn is_closed(&self) -> bool {
        Arc::strong_count(&self.0) == 1
    }
}

/// Who speaks, and who pays for it.
#[derive(Clone)]
pub(crate) struct Speaker {
    pub agent: AgentId,
    pub voice: Voice,
    pub voices: Arc<dyn Voices>,
    pub bill: Bill,
}

pub(crate) struct Aloud {
    speaker: Speaker,
    sound: Arc<dyn Sound>,
    chair: Chair,
    pieces: Pieces,
    /// How much of the reply it was given.
    pub given: usize,
    /// Waits for being calculated.
    line: VecDeque<Piece>,
    /// The first sentence, if it was calculated before this turn began (VOI-04).
    pub first: Option<First>,
    work: Option<Work>,
    /// Calculated, and waits for its turn. Without a speech, there is the reason.
    ready: VecDeque<(String, Result<Speech, &'static str>)>,
    now: Now,
    /// Everything that has begun. It is always the beginning of the reply.
    pub said: String,
    began: Option<Instant>,
}

struct Work {
    shown: String,
    sound: Calculation,
}

/// A sentence whose sound was calculated before anybody knew whether it will be heard.
pub(crate) struct First {
    pub spoken: String,
    pub sound: Calculation,
}

/// Works on its own, and ends when it is dropped.
pub(crate) struct Calculation(JoinHandle<Result<Speech, VoiceProblem>>);

impl Calculation {
    pub fn begin(speaker: Speaker, spoken: String) -> Calculation {
        Calculation(tokio::spawn(async move {
            let Speaker {
                agent,
                voice,
                voices,
                bill,
            } = speaker;
            let mut speech = voices.speak(&spoken, voice).await;
            if speech.as_ref().is_err_and(|problem| problem.try_again) {
                speech = voices.speak(&spoken, voice).await;
            }
            if let Ok(Speech {
                spent: Some(spent), ..
            }) = &speech
            {
                bill.0.lock().unwrap().push((agent, spent.clone()));
            }
            speech
        }))
    }
}

impl Drop for Calculation {
    fn drop(&mut self) {
        self.0.abort();
    }
}

enum Now {
    /// Somebody else has just finished.
    Breath {
        until: Instant,
    },
    Quiet,
    /// The speakers will say when it begins.
    Beginning {
        sentence: Sentence,
        lasts: Duration,
        begins: oneshot::Receiver<()>,
        at_the_latest: Instant,
    },
    Speaking {
        until: Instant,
    },
}

/// What came first.
enum Came {
    Rested,
    Begun { in_time: bool },
    Spoken,
    Calculated(Result<Speech, &'static str>),
}

impl Aloud {
    pub fn new(
        speaker: Speaker,
        sound: Arc<dyn Sound>,
        chair: Chair,
        not_before: Option<Instant>,
    ) -> Aloud {
        Aloud {
            speaker,
            sound,
            chair,
            pieces: Pieces::default(),
            given: 0,
            line: VecDeque::new(),
            first: None,
            work: None,
            ready: VecDeque::new(),
            now: not_before.map_or(Now::Quiet, |until| Now::Breath { until }),
            said: String::new(),
            began: None,
        }
    }

    /// The next words of the reply.
    pub fn add(&mut self, words: &str) {
        self.given += words.len();
        self.line.extend(self.pieces.add(words));
    }

    /// The reply is complete.
    pub fn finish(&mut self) {
        self.line.extend(self.pieces.finish());
    }

    /// Nothing begins any more, but the sentence that is heard now may finish.
    pub fn say_no_more(&mut self) {
        self.pieces = Pieces::default();
        self.line.clear();
        self.work = None;
        self.ready.clear();
    }

    /// Silent at once (VOI-10).
    pub fn silence(&mut self) {
        self.sound.silence(self.chair.session);
        self.say_no_more();
        self.now = Now::Quiet;
    }

    /// Has the user heard or read anything of it?
    pub fn has_begun(&self) -> bool {
        self.begun() > 0
    }

    /// How much of the reply has begun, or is about to begin and cannot be taken back.
    pub fn begun(&self) -> usize {
        let beginning = match &self.now {
            Now::Beginning { sentence, .. } => sentence.text.as_str(),
            _ => "",
        };
        if self.said.trim().is_empty() && beginning.trim().is_empty() {
            return 0;
        }
        self.said.len() + beginning.len()
    }

    /// Is somebody heard now, or soon?
    pub fn has_more(&self) -> bool {
        matches!(self.now, Now::Beginning { .. } | Now::Speaking { .. })
            || !self.ready.is_empty()
            || !self.all_is_calculated()
    }

    /// Everything that it was given so far is sound already.
    pub fn all_is_calculated(&self) -> bool {
        self.work.is_none() && self.line.is_empty()
    }

    /// For how long it has been speaking.
    pub fn spoken_ms(&self) -> u32 {
        let lasted = self.began.map_or(Duration::ZERO, |began| began.elapsed());
        u32::try_from(lasted.as_millis()).unwrap_or(u32::MAX)
    }

    /// Waits for what comes next. It may be dropped at any moment and asked again, and nothing gets lost. Without
    /// anything to say it waits forever.
    pub async fn next(&mut self) -> Step {
        loop {
            self.go_on_calculating();
            if matches!(self.now, Now::Quiet)
                && let Some((text, speech)) = self.ready.pop_front()
            {
                let speech = match speech {
                    Ok(speech) => speech,
                    Err(why) => return Step::Failed(why),
                };
                let sentence = Sentence {
                    text,
                    loudness: loudness(&speech.sound),
                    unspoken: speech.unspoken,
                };
                if speech.sound.is_empty() {
                    return self.begin(sentence); // code, for example. It is only shown.
                }
                self.now = Now::Beginning {
                    sentence,
                    lasts: Duration::from_secs_f64(speech.sound.len() as f64 / RATE as f64),
                    begins: self.sound.say(self.chair, speech.sound),
                    at_the_latest: Instant::now() + LONGEST_OPENING,
                };
            }
            // Nothing is changed before one of them has come. So dropping this loses nothing.
            let came = tokio::select! {
                biased;
                came = moment(&mut self.now) => came,
                speech = calculated(&mut self.work) => Came::Calculated(speech),
            };
            match came {
                Came::Calculated(speech) => {
                    if let Some(work) = self.work.take() {
                        self.ready.push_back((work.shown, speech));
                    }
                    if self.line.is_empty() {
                        return Step::AllCalculated;
                    }
                }
                Came::Rested => self.now = Now::Quiet,
                Came::Spoken => {
                    self.now = Now::Quiet;
                    return Step::Quiet;
                }
                Came::Begun { in_time } => {
                    if !in_time {
                        // It must not begin later, when somebody else may be speaking.
                        self.sound.silence(self.chair.session);
                    }
                    let now = std::mem::replace(&mut self.now, Now::Quiet);
                    if let Now::Beginning {
                        sentence, lasts, ..
                    } = now
                    {
                        self.now = Now::Speaking {
                            until: Instant::now() + lasts,
                        };
                        return self.begin(sentence);
                    }
                }
            }
        }
    }

    fn begin(&mut self, sentence: Sentence) -> Step {
        self.began.get_or_insert_with(Instant::now);
        self.said.push_str(&sentence.text);
        Step::Begins(sentence)
    }

    /// One text at a time, because the voices do not work on more, and in the right order. After a failure the rest is
    /// only written, so nothing more is asked for.
    fn go_on_calculating(&mut self) {
        let has_failed = matches!(self.ready.back(), Some((_, Err(_))));
        while !has_failed
            && self.work.is_none()
            && let Some(Piece { shown, spoken }) = self.line.pop_front()
        {
            if spoken.is_empty() {
                self.ready.push_back((shown, Ok(Speech::default())));
                continue;
            }
            let first = self.first.take().filter(|first| first.spoken == spoken);
            let sound = match first {
                Some(first) => first.sound,
                None => Calculation::begin(self.speaker.clone(), spoken),
            };
            self.work = Some(Work { shown, sound });
        }
    }
}

async fn moment(now: &mut Now) -> Came {
    match now {
        Now::Quiet => pending().await,
        Now::Breath { until } => {
            sleep_until(*until).await;
            Came::Rested
        }
        Now::Beginning {
            begins,
            at_the_latest,
            ..
        } => {
            // Without anybody who could tell it, it goes on as well.
            let begun = timeout_at(*at_the_latest, begins).await;
            Came::Begun {
                in_time: begun.is_ok(),
            }
        }
        Now::Speaking { until } => {
            sleep_until(*until).await;
            Came::Spoken
        }
    }
}

/// The error is the reason for the user.
async fn calculated(work: &mut Option<Work>) -> Result<Speech, &'static str> {
    let Some(work) = work else {
        return pending().await;
    };
    match (&mut work.sound.0).await {
        Ok(Ok(speech)) => Ok(speech),
        Ok(Err(problem)) => {
            eprintln!("A voice did not speak: {problem}");
            Err(problem.message)
        }
        Err(crash) => {
            eprintln!("A voice did not speak: {crash}");
            Err("The voices could not be used.")
        }
    }
}

fn loudness(sound: &[f32]) -> Vec<u8> {
    let level = |part: &[f32]| {
        let power: f32 = part.iter().map(|one| one * one).sum();
        let average = (power / part.len() as f32).sqrt();
        (average / LOUD * 100.0).min(100.0) as u8
    };
    sound.chunks(EACH_LOUDNESS).map(level).collect()
}
