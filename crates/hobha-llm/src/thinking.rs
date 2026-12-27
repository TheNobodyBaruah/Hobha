//! What each model accepts about thinking (THK-05 to THK-07).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::Value;

use crate::{ChatRequest, Service};

/// How much a model should think before it answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thinking {
    /// As the model does it when it is told nothing.
    #[default]
    Usual,
    /// Not at all, or as little as the model can.
    Off,
    Low,
    Medium,
    High,
}

/// What is known about one model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelAbilities {
    pub support: ThinkingSupport,
    /// What makes a difference for this model. Anything else has the same effect as `Usual`, or as its
    /// lowest level.
    pub choices: Vec<Thinking>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThinkingSupport {
    CanTurnOff,
    /// It always thinks. This is its lowest level, in the words of its service.
    LowestIs(String),
    /// It always thinks, and nothing about that can be changed.
    AlwaysOn,
    NeverThinks,
    /// So it is sent no setting.
    Unknown,
}

/// One entry of `model_capabilities.toml`, which explains the fields.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Known {
    #[serde(default)]
    names: Vec<String>,
    #[serde(default = "yes")]
    thinks: bool,
    off: Option<Setting>,
    lowest: Option<String>,
    #[serde(default)]
    levels: Vec<Thinking>,
}

fn yes() -> bool {
    true
}

/// How a model is told what to do. Each format writes it in its own place.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Setting {
    Effort(String),
    Type(String),
    EnableThinking(bool),
}

/// What one request says about thinking.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    pub setting: Option<Setting>,
    /// The model will think, so a service that shows only summaries can be asked for one.
    pub summary: bool,
    /// The service refused the thinking that was kept from earlier replies.
    pub without_kept: bool,
    /// The service does not know the field that forbids calls.
    pub without_choice: bool,
}

impl Plan {
    pub fn is_disabled(&self) -> bool {
        self.setting == Some(Setting::disabled())
    }

    /// Must the request say that no tool may be asked for?
    pub fn forbids_calls(&self, request: &ChatRequest) -> bool {
        !request.tools.is_empty() && !request.may_call && !self.without_choice
    }
}

impl Setting {
    pub fn disabled() -> Setting {
        Setting::Type("disabled".into())
    }
}

/// The file is part of the program. It is read once, when it is needed for the first time.
static FILE: LazyLock<HashMap<Service, Vec<Known>>> = LazyLock::new(|| {
    let text = include_str!("../model_capabilities.toml");
    toml::from_str(text).expect("a test reads the same file")
});

/// What the file says about a model.
pub(crate) fn listed(service: Service, model: &str) -> Option<&'static Known> {
    let is_it = |name: &String| service.is_model(model, name);
    let mut entries = FILE.get(&service)?.iter();
    entries.find(|known| known.names.iter().any(is_it))
}

#[cfg(test)]
pub(crate) fn all_listed() -> impl Iterator<Item = (Service, &'static str)> {
    let names = |known: &'static Known| known.names.iter().map(String::as_str);
    FILE.iter().flat_map(move |(service, entries)| {
        let names = entries.iter().flat_map(names);
        names.map(|name| (*service, name))
    })
}

/// What Ollama says about a model on this computer. `None` if it says nothing that can be used.
pub(crate) fn from_ollama(about: &Value) -> Option<Known> {
    let mut known = Known {
        names: Vec::new(),
        thinks: false,
        off: None,
        lowest: None,
        levels: Vec::new(),
    };
    let Some(values) = about["thinking"]["values"].as_array() else {
        let abilities = about["capabilities"].as_array()?;
        let thinks = abilities.iter().any(|ability| ability == "thinking");
        return (!thinks).then_some(known);
    };
    let has = |level: &str| values.iter().any(|value| value == level);
    if values.iter().all(|value| value == false) {
        return Some(known);
    }
    known.thinks = true;
    if values.iter().any(|value| value == false) {
        known.off = Some(Setting::Effort("none".into()));
    } else {
        let lowest = ["minimal", "low", "medium", "high"];
        known.lowest = lowest.into_iter().find(|level| has(level)).map(Into::into);
    }
    let levels = [Thinking::Low, Thinking::Medium, Thinking::High].into_iter();
    known.levels = levels.filter(|level| has(level.word())).collect();
    Some(known)
}

impl Thinking {
    fn word(self) -> &'static str {
        match self {
            Thinking::Usual => "usual",
            Thinking::Off => "off",
            Thinking::Low => "low",
            Thinking::Medium => "medium",
            Thinking::High => "high",
        }
    }
}

impl Known {
    fn support(&self) -> ThinkingSupport {
        match (&self.off, &self.lowest) {
            (Some(_), _) => ThinkingSupport::CanTurnOff,
            (None, Some(lowest)) => ThinkingSupport::LowestIs(lowest.clone()),
            (None, None) if self.thinks => ThinkingSupport::AlwaysOn,
            (None, None) => ThinkingSupport::NeverThinks,
        }
    }
}

impl ModelAbilities {
    pub(crate) fn new(known: Option<&Known>) -> ModelAbilities {
        let mut choices = vec![Thinking::Usual];
        let Some(known) = known else {
            return ModelAbilities {
                support: ThinkingSupport::Unknown,
                choices,
            };
        };
        let is_a_choice = |lowest: &String| known.levels.iter().all(|level| level.word() != lowest);
        if known.off.is_some() || known.lowest.as_ref().is_some_and(is_a_choice) {
            choices.push(Thinking::Off);
        }
        choices.extend(&known.levels);
        ModelAbilities {
            support: known.support(),
            choices,
        }
    }
}

impl Plan {
    /// The only place that decides what a model is told, so that nothing else can send a setting that it
    /// refuses (THK-06).
    pub fn new(known: Option<&Known>, wanted: Thinking) -> Plan {
        let Some(known) = known else {
            return Plan::default();
        };
        let level = |level: &str| Plan {
            setting: Some(Setting::Effort(level.into())),
            summary: true,
            ..Plan::default()
        };
        match (wanted, &known.off, &known.lowest) {
            (Thinking::Off, Some(off), _) => Plan {
                setting: Some(off.clone()),
                summary: false,
                ..Plan::default()
            },
            (Thinking::Off, None, Some(lowest)) => level(lowest),
            _ if known.levels.contains(&wanted) => level(wanted.word()),
            _ => Plan {
                setting: None,
                summary: known.thinks,
                ..Plan::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thk_07_the_file_can_be_read_and_says_nothing_twice() {
        for (service, entries) in FILE.iter() {
            let mut names: Vec<_> = entries.iter().flat_map(|known| &known.names).collect();
            assert!(!names.is_empty());
            for name in &names {
                assert!(listed(*service, name).is_some());
            }
            names.sort();
            let all = names.len();
            names.dedup();
            assert_eq!(names.len(), all, "{service:?}");
        }
    }

    /// Whatever is chosen, only words that the file allows for this model are sent.
    #[test]
    fn thk_06_no_choice_leads_to_a_setting_the_model_refuses() {
        use Thinking::*;
        for known in FILE.values().flatten() {
            assert!(known.off.is_none() || known.lowest.is_none());
            for wanted in [Usual, Off, Low, Medium, High] {
                let plan = Plan::new(Some(known), wanted);
                let allowed = match &plan.setting {
                    None => true,
                    Some(setting) if known.off.as_ref() == Some(setting) => {
                        wanted == Off && !plan.summary
                    }
                    Some(Setting::Effort(word)) => {
                        known.lowest.as_ref() == Some(word)
                            || known.levels.iter().any(|level| level.word() == word)
                    }
                    Some(_) => false,
                };
                assert!(allowed, "{:?} {wanted:?}", known.names);
            }
        }
    }
}
