//! Asks a model for one turn, and asks again if that fails (RUN-10).

use std::sync::Arc;
use std::time::Duration;

use async_stream::stream;
use futures::StreamExt;
use futures::stream::BoxStream;
use hobha_llm::{
    ChatProvider, ChatRequest, ProviderError, StopReason, StreamItem, ToolCall, Usage,
};
use serde_json::Value;
use tokio::time::sleep;

/// How long to wait before each new attempt.
const WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
/// How often a model may stay silent in one turn. Each time takes minutes.
const MOST_SILENCES: u32 = 2;
/// The longest a provider may ask us to wait. If it wants more, the turn is over.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

pub enum TurnItem {
    Text(String),
    Thought(String),
    /// Part of a summary of its thinking.
    Summary(String),
    /// What the model needs back with this reply (THK-04).
    Data(Value),
    /// It begins to ask for a tool. The calls come later, in the same order.
    CallBegins,
    /// It asks for a tool. Nothing may be done before `Finished`, because the reply can still break off.
    Call(ToolCall),
    Usage(Usage),
    /// Everything said and thought so far is void. Usage is not: it was spent.
    Retrying {
        wait: Duration,
        rate_limit: bool,
        why: String,
    },
    /// Always the last item, as is `Failed`.
    Finished(StopReason),
    Failed(String),
    /// The model cannot read this much. Also the last item.
    TooLong(String),
    /// The model cannot use tools. Also the last item.
    NoTools(String),
}

/// Dropping the stream cancels the request, or the wait before the next one.
pub fn attempts(
    provider: Arc<dyn ChatProvider>,
    request: ChatRequest,
) -> BoxStream<'static, TurnItem> {
    let items = stream! {
        let mut waits = WAITS.into_iter();
        let mut silences = 0;
        loop {
            let mut reply = provider.stream(request.clone());
            let mut said_something = false;
            let error = loop {
                match reply.next().await {
                    Some(Ok(StreamItem::TextDelta(text))) => {
                        said_something |= !text.trim().is_empty();
                        yield TurnItem::Text(text);
                    }
                    Some(Ok(StreamItem::ThoughtDelta(thought))) => yield TurnItem::Thought(thought),
                    Some(Ok(StreamItem::SummaryDelta(summary))) => yield TurnItem::Summary(summary),
                    Some(Ok(StreamItem::ReasoningData(data))) => yield TurnItem::Data(data),
                    Some(Ok(StreamItem::CallBegins)) => yield TurnItem::CallBegins,
                    Some(Ok(StreamItem::ToolCall(call))) => {
                        said_something = true;
                        yield TurnItem::Call(call);
                    }
                    Some(Ok(StreamItem::Usage(usage))) => yield TurnItem::Usage(usage),
                    Some(Ok(StreamItem::Done(reason))) => {
                        // Thinking counts towards the longest reply allowed, so it can use up all of
                        // it and leave no answer.
                        yield if said_something {
                            TurnItem::Finished(reason)
                        } else {
                            TurnItem::Failed("the model gave no answer".into())
                        };
                        return;
                    }
                    Some(Err(error)) => break error,
                    None => break ProviderError::Broken("it ended too early".into()),
                }
            };
            drop(reply);
            if let ProviderError::TooLong(_) = error {
                yield TurnItem::TooLong(error.to_string());
                return;
            }
            if let ProviderError::NoTools = error {
                yield TurnItem::NoTools(error.to_string());
                return;
            }
            if matches!(error, ProviderError::Silent(_)) {
                silences += 1;
            }
            let try_again = error.worth_retrying() && silences < MOST_SILENCES;
            let next_wait = waits.next().filter(|_| try_again);
            let Some(wait) = next_wait else {
                yield TurnItem::Failed(error.to_string());
                return;
            };
            let (rate_limit, asked_for) = match &error {
                ProviderError::RateLimited { retry_after } => (true, retry_after.unwrap_or_default()),
                _ => (false, Duration::ZERO),
            };
            if asked_for > LONGEST_WAIT {
                // Before that time every attempt would fail, and some services count them.
                yield TurnItem::Failed(format!("{error}. It asks to wait {}", in_words(asked_for)));
                return;
            }
            let wait = wait.max(asked_for);
            yield TurnItem::Retrying { wait, rate_limit, why: error.to_string() };
            sleep(wait).await;
        }
    };
    items.boxed()
}

/// Rounded up, so that nobody comes back too early.
fn in_words(wait: Duration) -> String {
    let seconds = wait.as_secs_f64().ceil() as u64;
    match seconds {
        0..120 => format!("{seconds} seconds"),
        120..7200 => format!("{} minutes", seconds.div_ceil(60)),
        _ => format!("{} hours", seconds.div_ceil(3600)),
    }
}
