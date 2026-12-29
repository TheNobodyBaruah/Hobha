//! What the user chooses for a conversation, before it starts and while it runs.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AgentId, Event, EventPayload, Role, ShotRules};

/// CONV-04.
pub const MAX_AGENTS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct Settings {
    pub user_takes_part: bool,
    pub time_limit: Option<TimeLimit>,
    pub turn_limit: Option<u32>,
    /// In millionths of a US dollar. The last reply can go over it, because its cost is known only afterwards.
    pub cost_limit_micros: Option<u64>,
    /// How long the last speaker may go on after the time is up (Q4). With 0 it is cut off at once.
    pub last_speaker_seconds: u32,
    pub floor_policy: FloorPolicy,
    /// Does the time spent waiting for the user count towards a duration?
    pub waiting_counts: bool,
    /// No agent thinks, or only as little as its model can. Each keeps its own setting for later (THK-05).
    pub thinking_off_all: bool,
    /// Do the agents speak aloud (VOI-01)? A change counts from the next turn on.
    pub voices: bool,
    /// Agents that only write (VOI-06).
    pub muted: Vec<AgentId>,
    /// May agents remove each other? It is chosen before the start and stays (ELM-01).
    pub shots: ShotRules,
}

/// How much an agent's model should think before it answers (THK-05).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Thinking {
    /// As the model does it by itself.
    #[default]
    #[serde(rename = "default")]
    Usual,
    /// Not at all, or as little as the model can.
    Off,
    Low,
    Medium,
    High,
}

/// How the next speaker is chosen (RUN-02).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FloorPolicy {
    #[default]
    RoundRobin,
    /// Nobody speaks until the user picks someone, or writes to them.
    UserPicks,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            user_takes_part: false,
            time_limit: None,
            turn_limit: None,
            cost_limit_micros: None,
            last_speaker_seconds: 60,
            floor_policy: FloorPolicy::RoundRobin,
            waiting_counts: true,
            thinking_off_all: false,
            voices: false,
            muted: Vec::new(),
            shots: ShotRules::default(),
        }
    }
}

/// RUN-07.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimeLimit {
    /// Time spent paused does not count.
    RunningSeconds(u32),
    /// A clock time. It also ends a paused conversation (the owner's decision).
    Until(DateTime<Utc>),
}

/// One change, as it is saved in `SettingChanged`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    UserTakesPart(bool),
    TimeLimit(Option<TimeLimit>),
    TurnLimit(Option<u32>),
    CostLimitMicros(Option<u64>),
    LastSpeakerSeconds(u32),
    FloorPolicy(FloorPolicy),
    WaitingCounts(bool),
    ThinkingOffAll(bool),
    Voices(bool),
    /// This agent only writes, or speaks again (VOI-06).
    Muted {
        agent: AgentId,
        muted: bool,
    },
}

impl Setting {
    /// An after-talk never ends (AFT-05), and only the user and one agent are there. So only the thinking and the voice
    /// can be changed.
    #[must_use]
    pub fn fits_an_aftertalk(&self) -> bool {
        matches!(self, Setting::ThinkingOffAll(_) | Setting::Voices(_))
    }
}

impl Settings {
    /// These settings with every change that was made later.
    #[must_use]
    pub fn after(mut self, events: &[Event]) -> Settings {
        for event in events {
            if let EventPayload::SettingChanged(setting) = event.payload {
                self.change(setting);
            }
        }
        self
    }

    pub fn change(&mut self, setting: Setting) {
        match setting {
            Setting::UserTakesPart(takes_part) => self.user_takes_part = takes_part,
            Setting::TimeLimit(limit) => self.time_limit = limit,
            Setting::TurnLimit(limit) => self.turn_limit = limit,
            Setting::CostLimitMicros(limit) => self.cost_limit_micros = limit,
            Setting::LastSpeakerSeconds(seconds) => self.last_speaker_seconds = seconds,
            Setting::FloorPolicy(policy) => self.floor_policy = policy,
            Setting::WaitingCounts(counts) => self.waiting_counts = counts,
            Setting::ThinkingOffAll(off) => self.thinking_off_all = off,
            Setting::Voices(on) => self.voices = on,
            Setting::Muted { agent, muted } => {
                self.muted.retain(|other| *other != agent);
                if muted {
                    self.muted.push(agent);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SetupRefused {
    TooManyAgents,
    /// Two agents are needed, or one agent and the user. The moderator does not count.
    NotEnoughSpeakers,
    TwoModerators,
    LimitIsZero,
    /// The clock time chosen for the end.
    TimeHasPassed,
    NoTopic,
    /// Every agent needs a name.
    NoName,
    /// An agent has a provider, but nothing says which of its models.
    NoModel,
    /// Names tell the speakers apart, so agents and the user all need their own.
    SameName,
    /// In a prompt "the user" marks the user's own words, and an agent could pass its words off as
    /// theirs (SEC-03).
    UsersLabel,
    /// AGT-03.
    SameAvatar,
    TooManyDocuments,
}

impl fmt::Display for SetupRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SetupRefused::TooManyAgents => "A conversation can have at most 10 agents.",
            SetupRefused::NotEnoughSpeakers => {
                "A conversation needs two agents, or one agent and you taking part."
            }
            SetupRefused::TwoModerators => "A conversation can have only one moderator.",
            SetupRefused::LimitIsZero => "A limit must be more than zero.",
            SetupRefused::TimeHasPassed => "The time you chose for the end has already passed.",
            SetupRefused::NoTopic => "A conversation needs a topic.",
            SetupRefused::NoName => "Every agent needs a name.",
            SetupRefused::NoModel => "Every agent needs a model.",
            SetupRefused::SameName => "Two of you have the same name.",
            SetupRefused::UsersLabel => "An agent cannot be called \"the user\".",
            SetupRefused::SameAvatar => "An avatar can only be used once.",
            SetupRefused::TooManyDocuments => "A conversation can have at most 20 files.",
        })
    }
}

/// Can a conversation be set up like this?
pub fn check_setup(roles: &[Role], settings: &Settings) -> Result<(), SetupRefused> {
    let speakers = roles.iter().filter(|role| **role == Role::Speaker).count();
    if roles.len() > MAX_AGENTS {
        return Err(SetupRefused::TooManyAgents);
    }
    if roles.len() - speakers > 1 {
        return Err(SetupRefused::TwoModerators);
    }
    if speakers == 0 || (speakers == 1 && !settings.user_takes_part) {
        return Err(SetupRefused::NotEnoughSpeakers);
    }
    let no_time = settings.time_limit == Some(TimeLimit::RunningSeconds(0));
    let no_shots = settings.shots.max_shots == Some(0);
    let no_turns = settings.turn_limit == Some(0);
    if no_time || no_turns || no_shots || settings.cost_limit_micros == Some(0) {
        return Err(SetupRefused::LimitIsZero);
    }
    Ok(())
}

/// Can an agent have this name? It must already be on [`one_line`].
pub fn check_agent_name(name: &str) -> Result<(), SetupRefused> {
    if name.is_empty() {
        return Err(SetupRefused::NoName);
    }
    let name = name.to_lowercase();
    if name == "the user" || name.contains("(the user)") {
        return Err(SetupRefused::UsersLabel);
    }
    Ok(())
}

/// The name of a model as its provider knows it, without quotation marks that were copied along.
#[must_use]
pub fn model_name(text: &str) -> String {
    let around = |letter: char| letter.is_whitespace() || "\"'`“”‘’".contains(letter);
    one_line(text).trim_matches(around).to_owned()
}

/// A name as it is saved and shown: on one line, so it cannot pass for a line that Hobha wrote. The
/// invisible null character goes too, because Postgres cannot store it.
#[must_use]
pub fn one_line(name: &str) -> String {
    let name = name.replace('\0', "");
    let words: Vec<&str> = name.split_whitespace().collect();
    words.join(" ")
}
