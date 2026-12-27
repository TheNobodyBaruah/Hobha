//! How much each model can hold (CTX-04).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::Service;

/// How many tokens a model can hold, with its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub tokens: u64,
    /// `false` for a careful guess, which the user may know better.
    pub is_known: bool,
}

impl Window {
    /// For a model that nobody knows. Most hold far more.
    pub const UNKNOWN: Window = Window::guess(8_000);
    /// Programs that run models on this computer often leave it at this, whatever the model could do. They
    /// drop what is too much without a word.
    pub const ON_THIS_COMPUTER: Window = Window::guess(4_096);

    #[must_use]
    pub const fn known(tokens: u64) -> Window {
        Window {
            tokens,
            is_known: true,
        }
    }

    const fn guess(tokens: u64) -> Window {
        Window {
            tokens,
            is_known: false,
        }
    }
}

/// One entry of `model_sizes.toml`, which explains the fields.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    names: Vec<String>,
    holds: u64,
}

/// The file is part of the program. It is read once, when it is needed for the first time.
static FILE: LazyLock<HashMap<Service, Vec<Entry>>> = LazyLock::new(|| {
    let text = include_str!("../model_sizes.toml");
    toml::from_str(text).expect("a test reads the same file")
});

pub(crate) fn listed(service: Service, model: &str) -> Option<Window> {
    let is_it = |name: &String| service.is_model(model, name);
    let mut entries = FILE.get(&service)?.iter();
    let entry = entries.find(|entry| entry.names.iter().any(is_it))?;
    Some(Window::known(entry.holds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinking;

    #[test]
    fn ctx_04_the_size_file_can_be_read_and_has_every_listed_model() {
        for (service, entries) in FILE.iter() {
            let mut names: Vec<_> = entries.iter().flat_map(|entry| &entry.names).collect();
            let all = names.len();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), all, "{service:?} says something twice");
            assert!(entries.iter().all(|entry| entry.holds >= 64_000));
        }
        for (service, name) in thinking::all_listed() {
            assert!(listed(service, name).is_some(), "{service:?} {name}");
        }
        assert_eq!(listed(Service::OpenAi, "gpt-5-new"), None);
    }
}
