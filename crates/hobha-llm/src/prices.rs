//! What each model costs (UI-03, RUN-09).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::{Service, Usage};

/// One entry of `model_prices.toml`, which explains the fields.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    names: Vec<String>,
    price: Price,
    long: Option<Long>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Long {
    above: u64,
    price: Price,
}

/// In dollars per million tokens, which is the same as millionths of a dollar per token.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    input: f64,
    cached: Option<f64>,
    stored: Option<f64>,
    output: f64,
}

/// The file is part of the program. It is read once, when it is needed for the first time.
static FILE: LazyLock<HashMap<Service, Vec<Entry>>> = LazyLock::new(|| {
    let text = include_str!("../model_prices.toml");
    toml::from_str(text).expect("a test reads the same file")
});

/// The price of a model when it reads this many tokens. `None` if it is not known.
fn price(service: Service, model: &str, input_tokens: u64) -> Option<Price> {
    let is_free = match service {
        Service::Nvidia => true,
        // Ollama also offers models that run in its cloud, such as `gemma4:cloud`.
        Service::Ollama => !model.ends_with("cloud"),
        _ => false,
    };
    if is_free {
        return Some(Price::default());
    }
    let is_it = |name: &String| service.is_model(model, name);
    let mut entries = FILE.get(&service)?.iter();
    let entry = entries.find(|entry| entry.names.iter().any(is_it))?;
    let long = entry.long.as_ref();
    let long = long.filter(|long| input_tokens > long.above);
    Some(long.map_or(entry.price, |long| long.price))
}

/// Will the cost of this model's replies be known?
pub(crate) fn is_known(service: Service, model: &str) -> bool {
    // OpenRouter says it with each reply.
    service == Service::OpenRouter || price(service, model, 0).is_some()
}

/// In millionths of a dollar. `None` if it is not known.
pub(crate) fn cost(service: Service, model: &str, usage: &Usage) -> Option<u64> {
    let price = price(service, model, usage.input_tokens)?;
    // Every model reads something, so the service did not count.
    if usage.input_tokens == 0 && price.input > 0.0 {
        return None;
    }
    let special = usage.cached_input_tokens + usage.stored_input_tokens;
    let rest = usage.input_tokens.saturating_sub(special);
    let parts = [
        (rest, price.input),
        (
            usage.cached_input_tokens,
            price.cached.unwrap_or(price.input),
        ),
        (
            usage.stored_input_tokens,
            price.stored.unwrap_or(price.input),
        ),
        (usage.output_tokens, price.output),
    ];
    let cost: f64 = parts
        .iter()
        .map(|(tokens, price)| *tokens as f64 * price)
        .sum();
    Some(cost.round() as u64)
}

/// The same for an amount in dollars that a service reported.
pub(crate) fn from_dollars(dollars: f64) -> Option<u64> {
    let makes_sense = dollars.is_finite() && dollars >= 0.0;
    makes_sense.then(|| (dollars * 1_000_000.0).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thinking;

    #[test]
    fn run_09_the_price_file_can_be_read_and_makes_sense() {
        for (service, entries) in FILE.iter() {
            let mut names: Vec<_> = entries.iter().flat_map(|entry| &entry.names).collect();
            let all = names.len();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), all, "{service:?} says something twice");
            for entry in entries {
                let long = entry.long.iter().map(|long| long.price);
                for price in long.chain([entry.price]) {
                    let cached = price.cached.unwrap_or(price.input);
                    let stored = price.stored.unwrap_or(price.input);
                    // Only a voice reads nothing again, so it has no second price for that.
                    let is_voice = entry.names == [crate::SPEECH_MODEL];
                    assert_eq!(price.cached.is_none(), is_voice, "{:?}", entry.names);
                    let is_less = cached < price.input || is_voice;
                    let in_order = 0.0 < cached && is_less && price.input <= stored;
                    assert!(in_order && stored < price.output, "{:?}", entry.names);
                }
            }
        }
    }

    /// Hobha knows what these models can do, so it should also know what they cost.
    #[test]
    fn ui_03_every_listed_model_has_a_price() {
        // Google's page no longer names a price for this one.
        let without = ["gemini-3-pro-preview"];
        for (service, name) in thinking::all_listed() {
            let expected = !without.contains(&name);
            assert_eq!(is_known(service, name), expected, "{service:?} {name}");
        }
    }
}
