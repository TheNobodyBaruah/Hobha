//! What one agent has heard and said, in parts that can be left out one by one.

use hobha_domain::{
    AgentId, Author, Event, EventPayload, Progress, Reading, Seq, Session, Setting, Thought,
    TimeLimit,
};
use hobha_llm::{ChatMessage, ChatRole};
use hobha_store::NewSession;
use serde_json::Value;

use crate::budget::{shorten, size, tokens};
use crate::prompt::{name, quote, user_label};

/// One thing that somebody said, or that happened.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    /// The event that it comes from.
    pub seq: Seq,
    pub kind: Kind,
    /// How many tokens it takes. It is counted once, because it is needed very often.
    pub size: u64,
    /// The same with what its model needs back.
    pub with_data: u64,
}

#[derive(Debug, Clone)]
pub(crate) enum Kind {
    /// Somebody else said it.
    Heard(String),
    /// It says how things are now, so it stays when older messages are left out, until something newer is said
    /// about the same.
    State(About, String),
    /// The agent's own message.
    Own {
        /// When its turn began.
        began: Seq,
        text: String,
        /// What its model needs back with the message (THK-04).
        data: Option<Value>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum About {
    /// Who was removed always stays.
    Shot,
    Time,
    User,
}

impl Part {
    /// `asking` is what the line that asks for an answer takes, which stands before each of its own messages.
    fn new(seq: Seq, kind: Kind, asking: u64) -> Part {
        let (size, with_data) = match &kind {
            Kind::Heard(line) | Kind::State(_, line) => {
                let size = tokens(line) + 1;
                (size, size)
            }
            Kind::Own { text, data, .. } => {
                let mut message = ChatMessage::new(ChatRole::Assistant, text);
                let plain = asking + size(std::slice::from_ref(&message));
                message.reasoning.clone_from(data);
                (plain, asking + size(&[message]))
            }
        };
        Part {
            seq,
            kind,
            size,
            with_data,
        }
    }
}

/// From where an agent goes on when older messages do not fit any more.
#[derive(Debug, Clone)]
pub(crate) struct Base {
    pub made: Seq,
    /// The last event that is left out.
    pub up_to: Seq,
    /// `None` if nothing could be written about them.
    pub summary: Option<String>,
    /// How many tokens its line takes.
    pub size: u64,
}

impl Base {
    fn new(made: Seq, up_to: Seq, summary: Option<String>) -> Base {
        let mut base = Base {
            made,
            up_to,
            summary,
            size: 0,
        };
        base.size = tokens(&base.line()) + 1;
        base
    }

    /// What the agent reads instead of the older messages.
    pub fn line(&self) -> String {
        match &self.summary {
            None => LEFT_OUT.to_owned(),
            Some(summary) => format!(
                "[The app left out the older messages here. This is a summary of them, which a model wrote:]\n{}",
                quote(summary)
            ),
        }
    }
}

pub(crate) const LEFT_OUT: &str =
    "[The app left out the older messages here, because they do not fit any more.]";

#[derive(Debug, Default)]
pub(crate) struct Thread {
    pub parts: Vec<Part>,
    pub bases: Vec<Base>,
    /// When its turns began. Only then a prompt was made.
    pub turns: Vec<Seq>,
    /// Data of messages up to this one is not sent. Claude refuses it if a piece in the middle is missing.
    pub no_data_up_to: Option<Seq>,
}

impl Thread {
    /// `longest` is how much of a single message is shown, and `your_turn` the line that asks for an answer.
    pub fn read(
        setup: &NewSession,
        session: &Session,
        events: &[Event],
        agent: AgentId,
        longest: u64,
        your_turn: &str,
    ) -> Thread {
        let asking = size(&[ChatMessage::new(ChatRole::User, your_turn)]) + 1;
        let mut thread = Thread::default();
        let mut news = News::new(setup, longest);
        let mut turn: Option<Turn> = None;
        let seat = session.seat(agent);
        for (position, event) in events.iter().enumerate() {
            let seq = event.seq;
            // Hobha itself reads this one, to know what was in the prompts. The agent is not shown it.
            if let EventPayload::MessagesLeftOut {
                agent: own, up_to, ..
            } = &event.payload
                && *own == agent
            {
                thread.bases.push(Base::new(seq, *up_to, None));
            }
            // `read` is the only way to an event here. It leaves out what this agent may not know, such as
            // thoughts, or anything after it was shot (THK-03, ELM-04).
            let kind = match seat.map_or(Reading::Nothing, |seat| seat.read(event)) {
                Reading::Nothing => continue,
                Reading::ShotWithoutReason { shooter, .. } => {
                    let shooter = name(setup, shooter);
                    let line = format!("[{shooter} removed you from the conversation.]");
                    Some(Kind::State(About::Shot, line))
                }
                Reading::All(payload) => match payload {
                    EventPayload::TurnStarted { .. } => {
                        thread.turns.push(seq);
                        turn = Some(Turn::began(seq));
                        continue;
                    }
                    EventPayload::ThoughtRecorded {
                        thought: Thought::ProviderData(data),
                        ..
                    } => {
                        if let Some(turn) = &mut turn {
                            turn.data = Some(data.clone());
                        }
                        continue;
                    }
                    EventPayload::SummaryCreated { up_to, text } => {
                        thread
                            .bases
                            .push(Base::new(seq, *up_to, Some(text.clone())));
                        continue;
                    }
                    EventPayload::MessageCommitted {
                        author: Author::Agent(author),
                        text,
                        ..
                    } if *author == agent => {
                        let turn = turn.take().unwrap_or(Turn::began(seq));
                        let data = turn.data;
                        let short = |data: &Value| tokens(&data.to_string()) <= longest;
                        if data.as_ref().is_some_and(|data| !short(data)) {
                            thread.no_data_up_to = Some(seq);
                        }
                        let own = Kind::Own {
                            began: turn.began,
                            text: match shorten(text, longest) {
                                None => text.clone(),
                                Some((start, end)) => format!("{start} […] {end}"),
                            },
                            data: data.filter(short),
                        };
                        thread.parts.push(Part::new(seq, own, asking));
                        thread.parts.extend(turn.meanwhile);
                        continue;
                    }
                    // Nothing of the turn stays, but what happened during it is still news.
                    EventPayload::TurnCancelled { .. } => {
                        let meanwhile = turn.take().map(|turn| turn.meanwhile);
                        thread.parts.extend(meanwhile.unwrap_or_default());
                        continue;
                    }
                    payload => news.tell(setup, Some(agent), payload, &events[..=position]),
                },
            };
            let Some(kind) = kind else { continue };
            let part = Part::new(seq, kind, asking);
            match &mut turn {
                Some(turn) => turn.meanwhile.push(part),
                None => thread.parts.push(part),
            }
        }
        thread
    }

    /// What is left after `base`. Whatever says how things are now stays.
    pub fn after(&self, base: Option<Seq>) -> impl Iterator<Item = &Part> {
        let covered = move |part: &Part| base.is_some_and(|up_to| part.seq <= up_to);
        let newest = |about| {
            let mut parts = self.parts.iter().rev();
            parts
                .find(|part| {
                    covered(part) && matches!(&part.kind, Kind::State(other, _) if *other == about)
                })
                .map(|part| part.seq)
        };
        let still_true = [newest(About::Time), newest(About::User)];
        self.parts.iter().filter(move |part| {
            !covered(part)
                || match &part.kind {
                    Kind::State(About::Shot, _) => true,
                    Kind::State(..) => still_true.contains(&Some(part.seq)),
                    _ => false,
                }
        })
    }
}

/// A turn of this agent that has not ended yet.
struct Turn {
    began: Seq,
    /// What its model needs back with the answer.
    data: Option<Value>,
    /// What happened while the model was answering. It had not been sent this, so it comes after the answer.
    meanwhile: Vec<Part>,
}

impl Turn {
    fn began(began: Seq) -> Turn {
        Turn {
            began,
            data: None,
            meanwhile: Vec::new(),
        }
    }
}

/// Turns events into lines, and remembers what the agents have been told already.
pub(crate) struct News {
    user_takes_part: bool,
    /// They hear about the time only once it is short.
    told_the_time: bool,
    longest: u64,
}

impl News {
    pub fn new(setup: &NewSession, longest: u64) -> News {
        News {
            user_takes_part: setup.settings.user_takes_part,
            told_the_time: false,
            longest,
        }
    }

    /// `me` is the agent who is told, and `so_far` are all events up to this one.
    pub fn tell(
        &mut self,
        setup: &NewSession,
        me: Option<AgentId>,
        payload: &EventPayload,
        so_far: &[Event],
    ) -> Option<Kind> {
        Some(match payload {
            EventPayload::MessageCommitted {
                author, text, to, ..
            } => {
                let author = match author {
                    Author::User => user_label(setup),
                    Author::Agent(agent) => name(setup, *agent),
                };
                let to = match to {
                    None => String::new(),
                    Some(agent) if Some(*agent) == me => " (to you)".to_owned(),
                    Some(agent) => format!(" (to {})", name(setup, *agent)),
                };
                Kind::Heard(format!("{author}{to}:\n{}", self.said(text)))
            }
            EventPayload::ShotFired {
                shooter,
                target,
                reason,
            } => Kind::State(
                About::Shot,
                format!(
                    "[{} removed {} from the conversation, and will only listen from now on. The reason given:]\n{}",
                    name(setup, *shooter),
                    name(setup, *target),
                    self.said(reason)
                ),
            ),
            EventPayload::TimeWarning { seconds_left } => {
                self.told_the_time = true;
                Kind::State(
                    About::Time,
                    format!(
                        "[About {seconds_left} seconds are left. Please bring your part to a close.]"
                    ),
                )
            }
            EventPayload::SettingChanged(Setting::TimeLimit(limit)) if self.told_the_time => {
                let line = match limit.and_then(|limit| time_left(setup, limit, so_far)) {
                    Some(left) => format!(
                        "[The time limit has changed. About {left} are left now. What was said about the time before no longer counts.]"
                    ),
                    None => "[There is no time limit any more.]".to_owned(),
                };
                Kind::State(About::Time, line)
            }
            EventPayload::SettingChanged(Setting::UserTakesPart(takes_part))
                if *takes_part != self.user_takes_part =>
            {
                self.user_takes_part = *takes_part;
                let doing = if *takes_part {
                    "taking part"
                } else {
                    "only listening"
                };
                let line = format!("[{} is now {doing}.]", user_label(setup));
                Kind::State(About::User, line)
            }
            // Agents are told nothing else.
            _ => return None,
        })
    }

    fn said(&self, text: &str) -> String {
        match shorten(text, self.longest) {
            None => quote(text),
            Some((start, end)) => format!(
                "{}\n[The app left out the middle, because the message is very long.]\n{}",
                quote(start),
                quote(end)
            ),
        }
    }
}

/// How much time a new limit left when it was set. The clock is not asked, because the line must be the same
/// in every later prompt.
fn time_left(setup: &NewSession, limit: TimeLimit, so_far: &[Event]) -> Option<String> {
    let now = so_far.last()?.at;
    let (_, progress) = Progress::replay(setup.settings.clone(), so_far).ok()?;
    let seconds = progress.time_until(limit, now).num_seconds().max(0);
    Some(if seconds < 100 {
        format!("{seconds} seconds")
    } else {
        format!("{} minutes", (seconds + 30) / 60)
    })
}
