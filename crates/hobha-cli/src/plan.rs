//! Reads a conversation from a TOML file.

use std::collections::HashMap;
use std::env;
use std::sync::Arc;
use std::time::Duration;

use hobha_domain::{
    AgentId, Avatar, FloorPolicy, Grants, Role, SessionId, SessionKind, Settings, Thinking,
    TimeLimit, one_line,
};
use hobha_llm::{ApiKey, ChatProvider, Provider as Model, Service};
use hobha_orchestrator::{Clock, Providers, SystemClock};
use hobha_store::{NewAgent, NewSession};
use hobha_testkit::MockProvider;
use serde::Deserialize;
use uuid::Uuid;

/// The provider that needs no key and no entry in the file.
const MOCK: &str = "mock";
const MOCK_WORD_TIME: Duration = Duration::from_millis(100);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    topic: String,
    #[serde(default)]
    terms: String,
    /// What the agents call you in this conversation, instead of the name you set for all of them.
    user_name: Option<String>,
    #[serde(default)]
    user_takes_part: bool,
    #[serde(default)]
    user_picks: bool,
    minutes: Option<f64>,
    waiting_counts: Option<bool>,
    #[serde(default)]
    thinking_off_all: bool,
    turns: Option<u32>,
    /// In US dollars. It needs a model whose price Hobha knows.
    most_dollars: Option<f64>,
    last_speaker_seconds: Option<u32>,
    #[serde(default)]
    providers: HashMap<String, Provider>,
    agents: Vec<Agent>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Provider {
    /// Whose models these are, such as `anthropic`. Without it, any address with OpenAI's older format.
    service: Option<Service>,
    /// Not needed for a service whose address Hobha knows.
    address: Option<String>,
    /// The name of a line in `.env`, or of an environment variable. A model on this computer needs none.
    key_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Agent {
    name: String,
    prompt: String,
    provider: String,
    #[serde(default)]
    model: String,
    /// `off`, `low`, `medium` or `high`. Without it, the model does what it usually does.
    #[serde(default)]
    thinking: Thinking,
}

impl Plan {
    pub fn read(text: &str) -> Result<Plan, String> {
        // The whole error would repeat the line, and somebody may have put a key there by mistake.
        let plan: Plan = toml::from_str(text).map_err(|error| {
            let start = error.span().map_or(0, |span| span.start);
            let before = text.get(..start).unwrap_or_default();
            let line = before.matches('\n').count() + 1;
            format!("There is a mistake on or near line {line} of the file.")
        })?;
        for agent in &plan.agents {
            let name = one_line(&agent.name);
            if agent.provider == MOCK {
                continue;
            }
            if !plan.providers.contains_key(&agent.provider) {
                return Err(format!(
                    "{name}'s provider is not in the file. Add a [providers] part for it, or use \"mock\"."
                ));
            }
            if agent.model.trim().is_empty() {
                return Err(format!("{name} needs a model."));
            }
        }
        if plan.minutes.is_some_and(|m| !(m > 0.0 && m <= 100_000.0)) {
            return Err("`minutes` must be more than 0.".into());
        }
        // More than a million dollars is a mistake, and less than a millionth is nothing.
        if plan
            .most_dollars
            .is_some_and(|d| !(0.000_001..=1_000_000.0).contains(&d))
        {
            return Err("`most_dollars` must be more than 0.".into());
        }
        Ok(plan)
    }

    pub fn new_session(&self) -> NewSession {
        let agents = self.agents.iter().enumerate().map(|(seat, agent)| {
            // An eleventh agent is refused later, with a better message than one about avatars.
            let avatar = Avatar::ALL[seat % Avatar::ALL.len()];
            NewAgent {
                id: AgentId(Uuid::new_v4()),
                role: Role::Speaker,
                name: one_line(&agent.name),
                avatar,
                system_prompt: agent.prompt.clone(),
                provider: None, // the file says how to reach it
                model: agent.model.clone(),
                thinking: agent.thinking,
                reads_at_most: None,
                voice: avatar.usual_voice(),
                grants: Grants::new(),
            }
        });
        let usual = Settings::default();
        let seconds = self.minutes.map(|minutes| (minutes * 60.0).ceil() as u32);
        NewSession {
            id: SessionId(Uuid::new_v4()),
            kind: SessionKind::Conversation,
            parent: None,
            topic: self.topic.clone(),
            terms: self.terms.clone(),
            user_name: self.user_name.clone(),
            settings: Settings {
                user_takes_part: self.user_takes_part,
                time_limit: seconds.map(TimeLimit::RunningSeconds),
                turn_limit: self.turns,
                cost_limit_micros: self
                    .most_dollars
                    .map(|dollars| (dollars * 1_000_000.0).round() as u64),
                last_speaker_seconds: self
                    .last_speaker_seconds
                    .unwrap_or(usual.last_speaker_seconds),
                floor_policy: if self.user_picks {
                    FloorPolicy::UserPicks
                } else {
                    FloorPolicy::RoundRobin
                },
                waiting_counts: self.waiting_counts.unwrap_or(usual.waiting_counts),
                thinking_off_all: self.thinking_off_all,
                // The app can turn these on.
                shots: usual.shots,
                voices: usual.voices,
                muted: usual.muted,
            },
            agents: agents.collect(),
            documents: Vec::new(),
            at: SystemClock.now(),
        }
    }

    /// How to reach the model of each agent in `setup`, found by name. Everything else about a saved
    /// conversation comes from the database, even if the file has changed since.
    pub fn providers(&self, setup: &NewSession) -> Result<Providers, String> {
        let mut providers = Providers::new();
        for saved in &setup.agents {
            let mut agents = self.agents.iter();
            let agent = agents
                .find(|agent| one_line(&agent.name) == saved.name)
                .ok_or_else(|| format!("{} is not in this file.", saved.name))?;
            let provider: Arc<dyn ChatProvider> = match self.providers.get(&agent.provider) {
                None => Arc::new(MockProvider::with_word_time(MOCK_WORD_TIME).with_cost(0)),
                Some(provider) => Arc::new(connect(&agent.provider, provider)?),
            };
            providers.insert(saved.id, provider);
        }
        Ok(providers)
    }
}

fn connect(name: &str, provider: &Provider) -> Result<Model, String> {
    let service = provider.service.unwrap_or(Service::Other);
    let address = provider.address.as_deref().or(service.address());
    let address = address.ok_or_else(|| format!("{name} needs an address or a service."))?;
    let key = match &provider.key_name {
        Some(key_name) => Some(read_key(name, key_name)?),
        None => None,
    };
    Model::new(service, address, key).map_err(|error| format!("{name}: {error}."))
}

/// Looks in `.env`, and then in the environment. None of the messages repeat what was found, or what
/// `key_name` says, because either may be the key itself (SEC-01).
fn read_key(provider: &str, key_name: &str) -> Result<ApiKey, String> {
    let is_name = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    if key_name.is_empty() || !key_name.chars().all(is_name) {
        return Err(format!(
            "`key_name` of {provider} must be the name of a line in `.env`, such as NVIDIA_API_KEY. \
             Never write the key itself in this file."
        ));
    }
    let mut key = env::var(key_name).unwrap_or_default();
    if let Ok(lines) = dotenvy::dotenv_iter() {
        for line in lines {
            let (name, value) = line.map_err(|_| {
                "Cannot read `.env`. Its lines should look like this: NVIDIA_API_KEY=your-key"
                    .to_owned()
            })?;
            if name == key_name {
                key = value;
            }
        }
    }
    if key.trim().is_empty() {
        return Err(format!(
            "There is no key for {provider}. Put it in `.env`, on the line that `key_name` names."
        ));
    }
    Ok(ApiKey::new(&key))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGENT: &str = "[[agents]]\nname = \"Sam\"\nprompt = \"Tea.\"\nprovider = \"mock\"\n";

    #[test]
    fn m1_5_both_example_files_can_be_read() {
        for text in [
            include_str!("../examples/mock.toml"),
            include_str!("../examples/nvidia.toml"),
        ] {
            let new = Plan::read(text).unwrap().new_session();
            let names: Vec<_> = new.agents.iter().map(|a| a.name.as_str()).collect();
            assert_eq!(names, ["Sam", "Riya", "Tom"]);
            assert!(new.settings.user_takes_part);
        }
    }

    #[test]
    fn run_07_part_of_a_minute_is_allowed() {
        let plan = Plan::read(&format!("topic = \"Tea\"\nminutes = 0.5\n{AGENT}")).unwrap();
        let limit = plan.new_session().settings.time_limit;
        assert_eq!(limit, Some(TimeLimit::RunningSeconds(30)));
        assert_eq!(plan.new_session().settings.last_speaker_seconds, 60);
        let plan = Plan::read(&format!(
            "topic = \"Tea\"\nlast_speaker_seconds = 90\n{AGENT}"
        ));
        let settings = plan.unwrap().new_session().settings;
        assert_eq!(settings.last_speaker_seconds, 90);
        assert!(settings.waiting_counts);
        let plan = Plan::read(&format!("topic = \"Tea\"\nwaiting_counts = false\n{AGENT}"));
        assert!(!plan.unwrap().new_session().settings.waiting_counts);
        for wrong in ["0", "-1", "nan", "inf"] {
            assert!(Plan::read(&format!("topic = \"Tea\"\nminutes = {wrong}\n{AGENT}")).is_err());
        }
    }

    #[test]
    fn run_09_the_cost_limit_is_written_in_dollars() {
        let read =
            |most: &str| Plan::read(&format!("topic = \"Tea\"\nmost_dollars = {most}\n{AGENT}"));
        let limit = read("0.29")
            .unwrap()
            .new_session()
            .settings
            .cost_limit_micros;
        assert_eq!(limit, Some(290_000));
        for wrong in ["0.0", "-1.0", "0.0000001", "nan", "inf"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn m1_5_mistakes_in_the_file_are_explained() {
        let error = |text: &str| Plan::read(text).unwrap_err();
        assert!(error(&format!("topic = \"Tea\"\nminuts = 5\n{AGENT}")).contains("line 2"));
        let unknown = AGENT.replace("mock", "nvidia");
        assert!(error(&format!("topic = \"Tea\"\n{unknown}")).contains("provider"));
    }

    #[test]
    fn llm_01_a_service_brings_its_own_address() {
        let agent = AGENT.replace("mock", "mine") + "model = \"m\"\n";
        let try_with = |lines: &str| {
            let plan = Plan::read(&format!(
                "topic = \"Tea\"\n{agent}[providers.mine]\n{lines}"
            ))?;
            plan.providers(&plan.new_session()).map(|_| ())
        };
        assert_eq!(try_with("service = \"ollama\""), Ok(()));
        assert_eq!(try_with("address = \"http://localhost:1/v1\""), Ok(()));
        let both = "service = \"anthropic\"\naddress = \"http://localhost:1/v1\"";
        assert_eq!(try_with(both), Ok(()));
        assert!(try_with("").unwrap_err().contains("needs an address"));
        assert!(try_with("service = \"unknown\"").is_err());
    }

    /// Somebody pastes the key into the conversation file, in several wrong places.
    #[test]
    fn sec_01_a_key_in_the_wrong_place_is_not_repeated() {
        let agent = AGENT.replace("mock", "nvidia") + "model = \"m\"\n";
        let provider = "[providers.nvidia]\naddress = \"https://example.com\"\n";
        for line in [
            "key_name = \"nvapi-SECRET\"",
            "key = \"nvapi-SECRET\"",
            "nvapi-SECRET",
            "key_name = nvapi-SECRET",
        ] {
            let text = format!("topic = \"Tea\"\n{agent}{provider}{line}\n");
            let result = Plan::read(&text).and_then(|plan| {
                let setup = plan.new_session();
                plan.providers(&setup).map(|_| ())
            });
            let error = result.unwrap_err();
            assert!(!error.contains("SECRET"), "{error}");
        }
    }
}
