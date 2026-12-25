//! How to reach the models of the providers the user has saved.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use hobha_llm::{ApiKey, ChatProvider, OpenAiCompatible, ProviderError, base_address};
use hobha_orchestrator::{Connect, Providers};
use hobha_store::{NewSession, ProviderKind, SavedItems, SavedProvider, Secrets};
use tokio::task::spawn_blocking;
use tokio::time::{Instant, timeout_at};

const NVIDIA: &str = "https://integrate.api.nvidia.com/v1";

/// Reads keys only while a conversation starts or resumes.
pub struct SavedModels {
    pub saved: Arc<dyn SavedItems>,
    pub secrets: Arc<dyn Secrets>,
    /// How long all keys together may take. The keychain may ask the user something, and until this has
    /// passed the conversation cannot be stopped or closed.
    pub keychain_limit: Duration,
}

#[async_trait]
impl Connect for SavedModels {
    async fn connect(&self, setup: &NewSession) -> Providers {
        let saved = match self.saved.providers().await {
            Ok(saved) => saved,
            Err(error) => {
                eprintln!("The saved providers cannot be read: {error}");
                return Providers::new();
            }
        };
        let deadline = Instant::now() + self.keychain_limit;
        let mut reached: HashMap<_, Arc<dyn ChatProvider>> = HashMap::new();
        for provider in saved {
            let mut agents = setup.agents.iter();
            if !agents.any(|agent| agent.provider == Some(provider.id)) {
                continue; // its key is none of this conversation's business
            }
            match self.reach(&provider, deadline).await {
                Ok(model) => {
                    reached.insert(provider.id, Arc::new(model));
                }
                Err(why) => eprintln!("{} cannot be used: {why}", provider.label),
            }
        }
        let agents = setup.agents.iter().filter_map(|agent| {
            let model = reached.get(&agent.provider?)?;
            Some((agent.id, model.clone()))
        });
        agents.collect()
    }
}

impl SavedModels {
    async fn reach(
        &self,
        provider: &SavedProvider,
        deadline: Instant,
    ) -> Result<OpenAiCompatible, String> {
        let key = match &provider.key_name {
            None if provider.kind == ProviderKind::Nvidia => return Err("it has no key".into()),
            None => None,
            Some(name) => {
                let (secrets, name) = (self.secrets.clone(), name.clone());
                let reading = spawn_blocking(move || secrets.read(&name));
                let key = timeout_at(deadline, reading).await;
                let key = key.map_err(|_| "the keychain did not answer in time")?;
                let key = key.map_err(|error| error.to_string())??;
                // Never go on without it: the whole conversation would be sent for nothing.
                Some(ApiKey::new(
                    &key.ok_or("its key is missing from the keychain")?,
                ))
            }
        };
        OpenAiCompatible::new(address(provider), key).map_err(|error| error.to_string())
    }
}

/// Where the provider is.
pub fn address(provider: &SavedProvider) -> &str {
    match provider.kind {
        ProviderKind::Nvidia => NVIDIA,
        ProviderKind::OpenaiCompatible => {
            base_address(provider.address.as_deref().unwrap_or_default())
        }
    }
}

/// Could the provider be used, with or without a key?
pub fn check_address(provider: &SavedProvider, has_key: bool) -> Result<(), ProviderError> {
    let key = has_key.then(|| ApiKey::new("any"));
    OpenAiCompatible::new(address(provider), key)?;
    Ok(())
}
