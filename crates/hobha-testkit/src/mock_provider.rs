use std::collections::VecDeque;
use std::sync::Mutex;

use futures::{StreamExt, stream};
use hobha_llm::{
    ChatProvider, ChatRequest, ProviderError, ReplyStream, StopReason, StreamItem, Usage,
};

/// A pretend model that says what it is told to, in order, so that every run is the same. When its
/// script runs out it says "Mock reply 1", "Mock reply 2" and so on, counting every request.
#[derive(Debug, Default)]
pub struct MockProvider {
    script: Mutex<VecDeque<MockReply>>,
    requests: Mutex<Vec<ChatRequest>>,
}

#[derive(Debug, Clone, Default)]
pub struct MockReply {
    pub thought: String,
    pub text: String,
    /// What goes wrong after the text, if anything.
    pub error: Option<ProviderError>,
}

impl MockReply {
    #[must_use]
    pub fn says(text: &str) -> MockReply {
        MockReply {
            text: text.into(),
            ..MockReply::default()
        }
    }

    #[must_use]
    pub fn fails(error: ProviderError) -> MockReply {
        MockReply {
            error: Some(error),
            ..MockReply::default()
        }
    }
}

impl MockProvider {
    #[must_use]
    pub fn new(script: impl IntoIterator<Item = MockReply>) -> MockProvider {
        MockProvider {
            script: Mutex::new(script.into_iter().collect()),
            requests: Mutex::default(),
        }
    }

    /// Everything it has been asked so far, to check what an agent was shown.
    #[must_use]
    pub fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl ChatProvider for MockProvider {
    fn stream(&self, request: ChatRequest) -> ReplyStream {
        let input: usize = request.messages.iter().map(|m| words(&m.text).len()).sum();
        let number = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request);
            requests.len()
        };
        let next = self.script.lock().unwrap().pop_front();
        let reply = next.unwrap_or_else(|| MockReply::says(&format!("Mock reply {number}")));

        let (thoughts, texts) = (words(&reply.thought), words(&reply.text));
        let output = thoughts.len() + texts.len();
        let mut items = Vec::new();
        items.extend(
            thoughts
                .into_iter()
                .map(|w| Ok(StreamItem::ThoughtDelta(w))),
        );
        items.extend(texts.into_iter().map(|w| Ok(StreamItem::TextDelta(w))));
        match reply.error {
            Some(error) => items.push(Err(error)),
            None => {
                items.push(Ok(StreamItem::Usage(Usage {
                    input_tokens: input as u64,
                    output_tokens: output as u64,
                })));
                items.push(Ok(StreamItem::Done(StopReason::Finished)));
            }
        }
        stream::iter(items).boxed()
    }
}

/// Text arrives word by word, as from a real model.
fn words(text: &str) -> Vec<String> {
    text.split_inclusive(' ').map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use hobha_llm::{ChatMessage, ChatRole};

    use super::*;

    fn request() -> ChatRequest {
        ChatRequest {
            model: "mock".into(),
            messages: vec![ChatMessage {
                role: ChatRole::User,
                text: "Tea or coffee?".into(),
            }],
            reasoning_effort: None,
            max_output_tokens: None,
        }
    }

    async fn ask(provider: &MockProvider) -> Vec<Result<StreamItem, ProviderError>> {
        provider.stream(request()).collect().await
    }

    #[tokio::test]
    async fn llm_01_the_mock_follows_its_script() {
        let provider = MockProvider::new([
            MockReply {
                thought: "Hmm.".into(),
                ..MockReply::says("Tea, please.")
            },
            MockReply::fails(ProviderError::KeyRefused),
        ]);
        let usage = Usage {
            input_tokens: 3,
            output_tokens: 3,
        };
        let first = [
            Ok(StreamItem::ThoughtDelta("Hmm.".into())),
            Ok(StreamItem::TextDelta("Tea, ".into())),
            Ok(StreamItem::TextDelta("please.".into())),
            Ok(StreamItem::Usage(usage)),
            Ok(StreamItem::Done(StopReason::Finished)),
        ];
        assert_eq!(ask(&provider).await, first);
        assert_eq!(ask(&provider).await, [Err(ProviderError::KeyRefused)]);
        assert_eq!(provider.requests(), [request(), request()]);
    }

    #[tokio::test]
    async fn llm_01_the_mock_says_the_same_on_every_run() {
        let (one, two) = (MockProvider::default(), MockProvider::default());
        for _ in 0..3 {
            assert_eq!(ask(&one).await, ask(&two).await);
        }
        let last = ask(&one).await;
        assert_eq!(last[2], Ok(StreamItem::TextDelta("4".into())));
    }
}
