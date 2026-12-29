//! What the terminal shows, and what the user types into it.

use hobha_domain::{AgentId, Author, CancelReason, EndReason, EventPayload, SessionStatus};
use hobha_orchestrator::Live;
use hobha_store::NewSession;

pub const HELP: &str = "\
Type a message and press Enter to join in. It is added after the current turn.
  @Name hello   ask one agent, who then speaks next
  /next Name    choose who speaks next
  /pause        hold the conversation after the current turn
  /resume       go on
  /stop         end it for good
  /help         show this again
  Ctrl+C        leave. The conversation is paused, and can be continued later";

#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    Nothing,
    Say { text: String, to: Option<AgentId> },
    Next(AgentId),
    Pause,
    Resume,
    Stop,
    Help,
    Unknown,
}

pub struct Screen {
    names: Vec<(AgentId, String)>,
}

impl Screen {
    pub fn new(setup: &NewSession) -> Screen {
        let agents = setup.agents.iter();
        Screen {
            names: agents.map(|a| (a.id, a.name.clone())).collect(),
        }
    }

    /// The line to print, if this is something to show. A message is shown when it has been saved, so
    /// everything on the screen is safe.
    pub fn show(&self, live: &Live) -> Option<String> {
        let line = match live {
            Live::Event(event) => self.show_event(&event.payload)?,
            Live::Retrying {
                agent,
                seconds,
                why,
                ..
            } => format!(
                "[{}: {why}. Trying again in {seconds} seconds]",
                self.name(*agent)
            ),
            Live::Halted { why } => {
                format!("[The conversation halted, because something could not be saved: {why}]")
            }
            Live::WaitingForUser => {
                "[Waiting for you. Write to someone with @Name, or choose who speaks with /next Name]"
                    .to_owned()
            }
            Live::WritingSummary => "[A model sums up the older part...]".to_owned(),
            Live::Text { .. }
            | Live::Sentence { .. }
            | Live::VoiceFailed { .. }
            | Live::Thought { .. } => return None,
        };
        Some(plain(&line))
    }

    fn show_event(&self, payload: &EventPayload) -> Option<String> {
        Some(match payload {
            EventPayload::MessageCommitted {
                author,
                text,
                to,
                cut_off,
                ..
            } => {
                let author = match author {
                    Author::User => "You",
                    Author::Agent(agent) => self.name(*agent),
                };
                let to = to.map_or(String::new(), |to| format!(" (to {})", self.name(to)));
                let end = if *cut_off { " [cut off]" } else { "" };
                format!("\n{author}{to}: {}{end}", text.trim())
            }
            EventPayload::TurnStarted { agent, .. } => {
                format!("[{} is thinking...]", self.name(*agent))
            }
            EventPayload::TurnCancelled {
                agent,
                reason: Some(CancelReason::Failed(why)),
                ..
            } => format!("[{} is skipped: {why}]", self.name(*agent)),
            EventPayload::SummaryCreated { .. } => {
                "[The older part was summed up for agents who cannot read all of it]".to_owned()
            }
            EventPayload::MessagesLeftOut { agent, why, .. } => format!(
                "[{} goes on without the oldest messages, because there is no summary: {why}]",
                self.name(*agent)
            ),
            EventPayload::SessionPaused {
                cost_unknown: true, ..
            } => "[Paused, because the cost of a reply is not known, and there is a cost limit]"
                .to_owned(),
            EventPayload::SessionPaused { after_failures, .. } => if *after_failures {
                "[Paused, because three turns failed in a row. /resume tries again]"
            } else {
                "[Paused. /resume goes on]"
            }
            .to_owned(),
            EventPayload::SessionStarted {} | EventPayload::SessionResumed {} => {
                "[Running]".to_owned()
            }
            EventPayload::ShotFired {
                shooter,
                target,
                reason,
            } => {
                let shooter = match shooter {
                    Author::User => "You".to_owned(),
                    Author::Agent(agent) => self.name(*agent).to_owned(),
                };
                format!("[{shooter} fired at {}: {reason}]", self.name(*target))
            }
            EventPayload::TimeWarning { seconds_left } => {
                format!("[About {seconds_left} seconds are left]")
            }
            EventPayload::SessionEnding { reason } => {
                format!("[Ending: {}]", end_reason(*reason))
            }
            EventPayload::SessionEnded {} => "[The conversation has ended]".to_owned(),
            _ => return None,
        })
    }

    pub fn read(&self, line: &str) -> Typed {
        let line = line.trim();
        match line {
            "" => return Typed::Nothing,
            "/pause" => return Typed::Pause,
            "/resume" => return Typed::Resume,
            "/stop" => return Typed::Stop,
            "/help" => return Typed::Help,
            _ if line.starts_with('/') => {
                let name = line.strip_prefix("/next ").unwrap_or_default();
                return match self.starts_with_name(name.trim_start()) {
                    Some((agent, "")) => Typed::Next(agent),
                    _ => Typed::Unknown,
                };
            }
            _ => {}
        }
        let Some(rest) = line.strip_prefix('@') else {
            return Typed::Say {
                text: line.to_owned(),
                to: None,
            };
        };
        match self.starts_with_name(rest) {
            Some((agent, after)) => Typed::Say {
                text: after.trim_start_matches([',', ':', ' ']).to_owned(),
                to: Some(agent),
            },
            None => Typed::Unknown,
        }
    }

    /// The agent whose name `text` begins with, and what comes after the name.
    fn starts_with_name<'a>(&self, text: &'a str) -> Option<(AgentId, &'a str)> {
        let fits = |name: &str| {
            let after = text.get(name.len()..)?;
            let same = text[..name.len()].eq_ignore_ascii_case(name);
            let ends = !after.starts_with(char::is_alphanumeric);
            (same && ends).then_some(after)
        };
        let found = self
            .names
            .iter()
            .filter_map(|(id, name)| Some((id, name, fits(name)?)));
        // The longest name that fits, so that "Sam Lee" is not taken for "Sam".
        let (agent, _, after) = found.max_by_key(|(_, name, _)| name.len())?;
        Some((*agent, after))
    }

    fn name(&self, agent: AgentId) -> &str {
        let found = self.names.iter().find(|(id, _)| *id == agent);
        found.map_or("Someone", |(_, name)| name)
    }
}

/// Has the conversation finished its work for good?
pub fn is_last(live: &Live) -> bool {
    match live {
        Live::Event(event) => event.payload == EventPayload::SessionEnded {},
        Live::Halted { .. } => true,
        _ => false,
    }
}

pub fn status(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Draft => "has not started",
        SessionStatus::Running => "is running",
        SessionStatus::Paused => "is paused",
        SessionStatus::Ending => "is ending",
        SessionStatus::Ended => "has ended",
    }
}

fn end_reason(reason: EndReason) -> &'static str {
    match reason {
        EndReason::UserStopped => "you stopped it",
        EndReason::TimeLimit => "the time is up",
        EndReason::TurnLimit => "all turns are used",
        EndReason::BudgetLimit => "the cost limit was reached",
        EndReason::ModeratorEnded => "the moderator ended it",
        EndReason::NotEnoughSpeakers => "too few agents can still speak",
        EndReason::Error => "something went wrong",
    }
}

/// Models may write anything, and some invisible characters control the terminal: they can clear it,
/// rename it or hide text. Only new lines and tabs are kept (SEC-06).
fn plain(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

#[cfg(test)]
mod tests {
    use hobha_domain::{Event, Seq, SessionId};
    use uuid::Uuid;

    use super::*;

    const SAM: AgentId = AgentId(Uuid::from_u128(1));
    const SAM_LEE: AgentId = AgentId(Uuid::from_u128(2));

    fn screen() -> Screen {
        Screen {
            names: vec![(SAM, "Sam".into()), (SAM_LEE, "Sam Lee".into())],
        }
    }

    fn event(payload: EventPayload) -> Live {
        Live::Event(Event {
            session: SessionId(Uuid::from_u128(9)),
            seq: Seq(2),
            at: hobha_testkit::TestClock::START,
            payload,
        })
    }

    #[test]
    fn sec_06_model_text_cannot_control_the_terminal() {
        let trick = event(EventPayload::MessageCommitted {
            author: Author::Agent(SAM),
            text: "Tea\u{1b}[2J\u{1b}]0;x\u{7}\u{9b}31m\rCoffee\r\nनमस्ते 🍵\tyes".into(),
            to: None,
            replying_to: None,
            spoken_ms: 0,
            cut_off: false,
            sources: Vec::new(),
        });
        let shown = screen().show(&trick).unwrap();
        assert_eq!(shown, "\nSam: Tea[2J]0;x31mCoffee\nनमस्ते 🍵\tyes");
    }

    #[test]
    fn run_04_what_the_user_types_is_understood() {
        let say = |text: &str, to| Typed::Say {
            text: text.into(),
            to,
        };
        for (line, expected) in [
            ("", Typed::Nothing),
            ("  hello there ", say("hello there", None)),
            ("@sam, why?", say("why?", Some(SAM))),
            ("@Sam Lee: why?", say("why?", Some(SAM_LEE))),
            ("@Samuel why?", Typed::Unknown),
            ("@", Typed::Unknown),
            ("@é", Typed::Unknown),
            ("/next sam", Typed::Next(SAM)),
            ("/next  Sam Lee ", Typed::Next(SAM_LEE)),
            ("/next Sam now", Typed::Unknown),
            ("/next", Typed::Unknown),
            ("/stop", Typed::Stop),
            ("/stopp", Typed::Unknown),
        ] {
            assert_eq!(screen().read(line), expected, "{line}");
        }
    }

    #[test]
    fn run_10_the_user_sees_why_an_agent_is_skipped() {
        let live = event(EventPayload::TurnCancelled {
            agent: SAM,
            turn: Seq(1),
            reason: Some(CancelReason::Failed("no answer".into())),
        });
        assert_eq!(screen().show(&live).unwrap(), "[Sam is skipped: no answer]");
    }
}
