//! Who may use which tool (TOOL-02 to TOOL-04). Written before the code.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use hobha_tools::{About, Answer, GrantPolicy, Granted, Mode, Output, Tool, ToolError, Toolbox};
use serde::Deserialize;
use serde_json::json;

/// Counts how often it was used.
struct Counter {
    about: About,
    used: Arc<AtomicUsize>,
    takes: Duration,
}

#[derive(Deserialize)]
struct Input {
    words: String,
}

#[async_trait]
impl Tool for Counter {
    fn about(&self) -> &About {
        &self.about
    }

    async fn call(&self, granted: Granted) -> Result<Output, ToolError> {
        let input: Input = granted.input(self)?;
        tokio::time::sleep(self.takes).await;
        self.used.fetch_add(1, Ordering::SeqCst);
        Ok(Output::text(format!("{} worked", input.words)))
    }
}

fn counter(name: &str, takes: Duration) -> (Arc<dyn Tool>, Arc<AtomicUsize>) {
    let used = Arc::new(AtomicUsize::new(0));
    let tool = Counter {
        about: About {
            name: name.into(),
            description: "Counts.".into(),
            input: json!({ "type": "object" }),
            dangerous: false,
            usual: Mode::Allow,
            time_limit: Duration::from_secs(5),
        },
        used: used.clone(),
        takes,
    };
    (Arc::new(tool), used)
}

fn granted(answer: Answer<u8>) -> Granted {
    match answer {
        Answer::Granted(granted) => granted,
        other => panic!("not granted: {other:?}"),
    }
}

#[test]
fn tool_02_a_tool_that_nobody_allowed_is_refused() {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, "web_search", Mode::Allow);
    policy.set(1, "write_file", Mode::Deny);
    let answer = |agent, tool| policy.check(&agent, tool, json!({}));
    assert!(matches!(answer(1, "web_search"), Answer::Granted(_)));
    assert!(matches!(answer(1, "write_file"), Answer::Refused));
    assert!(matches!(answer(1, "bash"), Answer::Refused), "never set");
    assert!(
        matches!(answer(2, "web_search"), Answer::Refused),
        "another agent"
    );
    // Names are compared exactly, so that nothing can slip through that only looks alike.
    assert!(matches!(answer(1, "Web_Search"), Answer::Refused));
    assert!(matches!(answer(1, " web_search"), Answer::Refused));
}

#[tokio::test]
async fn tool_04_the_last_word_counts() {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, "write_file", Mode::Ask);
    let Answer::Ask(question) = policy.check(&1, "write_file", json!({ "words": "a" })) else {
        panic!("it should ask");
    };
    // The user changes the grant while the question is open. Then their "yes" comes too late.
    policy.set(1, "write_file", Mode::Deny);
    assert!(policy.user_said_yes(question).is_none());

    policy.set(1, "write_file", Mode::Ask);
    let Answer::Ask(question) = policy.check(&1, "write_file", json!({ "words": "a" })) else {
        panic!("it should ask");
    };
    let granted = policy.user_said_yes(question).expect("the user said yes");
    let (tool, used) = counter("write_file", Duration::ZERO);
    let output = Toolbox::new(vec![tool]).run(granted).await.unwrap();
    assert_eq!(
        output.text, "a worked",
        "exactly what the user was asked about"
    );
    assert_eq!(used.load(Ordering::SeqCst), 1);
}

/// A permission for one tool must not open another one.
#[tokio::test]
async fn tool_04_a_permission_is_for_one_tool() {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, "web_search", Mode::Allow);
    let (search, _) = counter("web_search", Duration::ZERO);
    let (write, written) = counter("write_file", Duration::ZERO);
    let for_search = || granted(policy.check(&1, "web_search", json!({ "words": "x" })));

    assert_eq!(write.call(for_search()).await, Err(ToolError::WrongTool));
    let only_write = Toolbox::new(vec![write]);
    assert_eq!(only_write.run(for_search()).await, Err(ToolError::Unknown));
    assert_eq!(written.load(Ordering::SeqCst), 0);
    assert!(search.call(for_search()).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn tool_09_a_tool_that_takes_too_long_is_stopped() {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, "slow", Mode::Allow);
    let (slow, used) = counter("slow", Duration::from_secs(60));
    let toolbox = Toolbox::new(vec![slow]);
    let answer = policy.check(&1, "slow", json!({ "words": "x" }));
    let result = toolbox.run(granted(answer)).await;
    assert_eq!(result, Err(ToolError::TooSlow(Duration::from_secs(5))));
    assert_eq!(used.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn tool_04_wrong_input_is_explained_and_nothing_is_done() {
    let mut policy = GrantPolicy::default();
    policy.set(1_u8, "count", Mode::Allow);
    let (count, used) = counter("count", Duration::ZERO);
    let toolbox = Toolbox::new(vec![count]);
    for input in [json!({}), json!("not an object"), json!({ "words": 3 })] {
        let answer = policy.check(&1, "count", input);
        let error = toolbox.run(granted(answer)).await.unwrap_err();
        assert!(matches!(error, ToolError::BadInput(_)), "{error}");
    }
    assert_eq!(used.load(Ordering::SeqCst), 0);
}
