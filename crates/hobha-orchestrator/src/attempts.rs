//! Asks a model for one turn, and asks again if that fails (RUN-10).

use std::sync::Arc;
use std::time::Duration;

use async_stream::stream;
use futures::StreamExt;
use futures::stream::BoxStream;
use hobha_llm::{ChatProvider, ChatRequest, ProviderError, StopReason, StreamItem, Usage};
use tokio::time::sleep;

/// How long to wait before each new attempt.
const WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
/// How often a model may stay silent in one turn. Each time takes minutes.
const MOST_SILENCES: u32 = 2;
/// The longest a provider may ask us to wait.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

pub enum TurnItem {
    Text(String),
    Thought(String),
    /// Part of a summary of its thinking.
    Summary(String),
    Usage(Usage),
    /// Everything said and thought so far is void. Usage is not: it was spent.
    Retrying {
        wait: Duration,
        why: String,
    },
    /// Always the last item, as is `Failed`.
    Finished(StopReason),
    Failed(String),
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
                    // M3.3 saves it and sends it back, once a prompt only ever grows. Until then the
                    // newest Claude models would refuse it, because the lines before it have changed.
                    Some(Ok(StreamItem::ReasoningData(_))) => {}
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
            if matches!(error, ProviderError::Silent(_)) {
                silences += 1;
            }
            let try_again = error.worth_retrying() && silences < MOST_SILENCES;
            let next_wait = waits.next().filter(|_| try_again);
            let Some(wait) = next_wait else {
                yield TurnItem::Failed(error.to_string());
                return;
            };
            let asked_for = match &error {
                ProviderError::RateLimited { retry_after } => retry_after.unwrap_or_default(),
                _ => Duration::ZERO,
            };
            let wait = wait.max(asked_for.min(LONGEST_WAIT));
            yield TurnItem::Retrying { wait, why: error.to_string() };
            sleep(wait).await;
        }
    };
    items.boxed()
}
