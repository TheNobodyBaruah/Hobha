use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_stream::stream;
use futures::future::BoxFuture;
use futures::{FutureExt, StreamExt, future};
use hobha_llm::{
    ChatProvider, ChatRequest, ProviderError, ReplyStream, StopReason, StreamItem, ToolCall, Usage,
    Window,
};
use serde_json::Value;

/// A pretend model that says what it is told to, in order, so that every run is the same. When its
/// script runs out it says "Mock reply 1", "Mock reply 2" and so on, counting every request.
///
/// Copies share the script and the requests.
#[derive(Debug, Clone, Default)]
pub struct MockProvider {
    script: Arc<Mutex<VecDeque<MockReply>>>,
    requests: Arc<Mutex<Vec<ChatRequest>>>,
    open: Arc<AtomicUsize>,
    /// How long each word takes once the script has run out.
    word_time: Duration,
    /// What each reply costs. Without it, its price is not known.
    cost_micros: Option<u64>,
    /// How much it can hold.
    window: Option<Window>,
}

/// Counts one request for as long as it exists, however it ends.
struct OpenRequest(Arc<AtomicUsize>);

impl OpenRequest {
    fn new(count: Arc<AtomicUsize>) -> OpenRequest {
        count.fetch_add(1, Ordering::SeqCst);
        OpenRequest(count)
    }
}

impl Drop for OpenRequest {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Default)]
pub struct MockReply {
    pub thought: String,
    /// The thought is only a summary, as with some real providers.
    pub summary: bool,
    pub text: String,
    /// What it says after it has asked for its tools.
    pub text_after: String,
    /// What the model needs back with this reply.
    pub reasoning: Option<Value>,
    /// The tools it asks for, whether it may or not.
    pub calls: Vec<ToolCall>,
    /// The provider does not say what this reply cost, although it usually does.
    pub hides_cost: bool,
    /// How long it takes to say each word.
    pub word_time: Duration,
    /// It never finishes, and has to be cancelled.
    pub hangs: bool,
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
            script: Arc::new(Mutex::new(script.into_iter().collect())),
            ..MockProvider::default()
        }
    }

    /// Without a script, and taking this long for each word.
    #[must_use]
    pub fn with_word_time(word_time: Duration) -> MockProvider {
        MockProvider {
            word_time,
            ..MockProvider::default()
        }
    }

    /// The same model, but with a price.
    #[must_use]
    pub fn with_cost(mut self, micros: u64) -> MockProvider {
        self.cost_micros = Some(micros);
        self
    }

    /// The same model, but it can hold only this much. Usually it is a large one.
    #[must_use]
    pub fn with_window(mut self, tokens: u64) -> MockProvider {
        self.window = Some(Window::known(tokens));
        self
    }

    /// Everything it has been asked so far, to check what an agent was shown.
    #[must_use]
    pub fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().unwrap().clone()
    }

    /// How many requests are being answered now. A cancelled one no longer counts.
    #[must_use]
    pub fn open_requests(&self) -> usize {
        self.open.load(Ordering::SeqCst)
    }

    fn next_reply(&self, request: ChatRequest) -> MockReply {
        let mut requests = self.requests.lock().unwrap();
        requests.push(request);
        let next = self.script.lock().unwrap().pop_front();
        next.unwrap_or_else(|| MockReply {
            word_time: self.word_time,
            ..MockReply::says(&format!("Mock reply {}", requests.len()))
        })
    }
}

impl ChatProvider for MockProvider {
    fn stream(&self, request: ChatRequest) -> ReplyStream {
        let mock = self.clone();
        let items = stream! {
            let _open = OpenRequest::new(mock.open.clone());
            let input: usize = request.messages.iter().map(|m| words(&m.whole()).len()).sum();
            let reply = mock.next_reply(request);
            let (thoughts, texts) = (words(&reply.thought), words(&reply.text));
            let texts_after = words(&reply.text_after);
            let output = thoughts.len() + texts.len() + texts_after.len();
            for word in thoughts {
                pause(reply.word_time).await;
                yield Ok(if reply.summary {
                    StreamItem::SummaryDelta(word)
                } else {
                    StreamItem::ThoughtDelta(word)
                });
            }
            for word in texts {
                pause(reply.word_time).await;
                yield Ok(StreamItem::TextDelta(word));
            }
            for _ in &reply.calls {
                yield Ok(StreamItem::CallBegins);
            }
            for word in texts_after {
                pause(reply.word_time).await;
                yield Ok(StreamItem::TextDelta(word));
            }
            let done = if reply.calls.is_empty() { StopReason::Finished } else { StopReason::UsesTools };
            for call in reply.calls {
                yield Ok(StreamItem::ToolCall(call));
            }
            if reply.hangs {
                future::pending::<()>().await;
            }
            if let Some(error) = reply.error {
                yield Err(error);
                return;
            }
            yield Ok(StreamItem::Usage(Usage {
                input_tokens: input as u64,
                output_tokens: output as u64,
                cost_micros: mock.cost_micros.filter(|_| !reply.hides_cost),
                ..Usage::default()
            }));
            if let Some(data) = reply.reasoning {
                yield Ok(StreamItem::ReasoningData(data));
            }
            yield Ok(StreamItem::Done(done));
        };
        items.boxed()
    }

    fn price_is_known(&self, _: &str) -> bool {
        self.cost_micros.is_some()
    }

    fn cost_of(&self, _: &str, _: &Usage) -> Option<u64> {
        self.cost_micros
    }

    fn window<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Window> {
        future::ready(self.window.unwrap_or(Window::known(200_000))).boxed()
    }
}

async fn pause(time: Duration) {
    if !time.is_zero() {
        tokio::time::sleep(time).await;
    }
}

/// Text arrives word by word, as from a real model.
fn words(text: &str) -> Vec<String> {
    text.split_inclusive(' ').map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use hobha_llm::{ChatMessage, ChatRole, Thinking};

    use super::*;

    fn request() -> ChatRequest {
        ChatRequest {
            model: "mock".into(),
            messages: vec![ChatMessage::new(ChatRole::User, "Tea or coffee?")],
            thinking: Thinking::Usual,
            max_output_tokens: None,
            tools: Vec::new(),
            may_call: false,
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
            ..Usage::default()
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

    #[tokio::test]
    async fn run_06_the_mock_can_hang_until_it_is_cancelled() {
        let provider = MockProvider::new([MockReply {
            hangs: true,
            ..MockReply::says("Tea")
        }]);
        let mut reply = provider.stream(request());
        assert_eq!(provider.requests(), [], "nothing is sent until it is read");
        let first = reply.next().await;
        assert_eq!(first, Some(Ok(StreamItem::TextDelta("Tea".into()))));
        let more = tokio::time::timeout(Duration::from_millis(20), reply.next()).await;
        assert!(more.is_err());
        assert_eq!(provider.open_requests(), 1);
        drop(reply);
        assert_eq!(provider.open_requests(), 0);
    }
}
