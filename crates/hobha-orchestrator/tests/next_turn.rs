//! The next turn is prepared while somebody still speaks (VOI-04). Each spoken word takes one second here.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use async_trait::async_trait;
use common::*;
use hobha_context::Place;
use hobha_domain::GrantMode::Allow;
use hobha_domain::*;
use hobha_llm::ProviderError;
use hobha_orchestrator::{Conversation, Files, LIVE_UPDATES, Live, Parts, create};
use hobha_store::{Documents, NewDocument};
use hobha_testkit::{MemoryStore, MockProvider, MockReply, TestClock};
use serde_json::json;
use tokio::sync::broadcast::{self, error::TryRecvError};
use tokio::time::Instant;
use uuid::Uuid;

/// Eight words, so eight seconds.
const LONG: &str = "Honestly, almost everybody underestimates the wonderful afternoon tea.";
const ALSO_LONG: &str = "Coffee certainly makes hardworking people nervous every morning.";
/// So many seconds pass before the first word of [`after_thinking`].
const THINKS: u64 = 4;

fn aloud(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        voices: true,
        user_takes_part: true,
        ..Settings::default()
    }
}

fn with_shots(turns: u32, rounds_without_shots: u32) -> Settings {
    Settings {
        shots: ShotRules {
            enabled: true,
            user_may_fire: true,
            rounds_without_shots,
            max_shots: None,
        },
        ..aloud(turns)
    }
}

/// It thinks for a while, and then says everything at once: a mock ends its words only at a usual space.
fn after_thinking(text: &str) -> MockReply {
    MockReply {
        thought: "Hm hm hm".into(),
        word_time: seconds(1),
        ..MockReply::says(&text.replace(' ', "\u{a0}"))
    }
}

async fn draft(settings: Settings, replies: Vec<Vec<MockReply>>) -> Table {
    let mocks = replies
        .into_iter()
        .map(|script| MockProvider::new(script).with_cost(7));
    Table::with_mocks(settings, mocks.collect()).await
}

async fn started(settings: Settings, replies: Vec<Vec<MockReply>>) -> Table {
    let table = draft(settings, replies).await;
    table.talk.start().await.unwrap();
    table
}

/// How often each model was asked.
fn asked(table: &Table) -> Vec<usize> {
    let mocks = table.mocks.iter();
    mocks.map(|mock| mock.requests().len()).collect()
}

fn costs(events: &[Event]) -> usize {
    let is_cost = |event: &&Event| matches!(event.payload, EventPayload::UsageRecorded { .. });
    events.iter().filter(is_cost).count()
}

fn turns(events: &[Event]) -> usize {
    let is_turn = |event: &&Event| matches!(event.payload, EventPayload::TurnStarted { .. });
    events.iter().filter(is_turn).count()
}

/// Every reply was paid for once. If a prepared one were never used, everything would still seem to work.
async fn nothing_is_wasted(table: &Table) {
    let events = table.events().await;
    assert_eq!(asked(table).iter().sum::<usize>(), turns(&events));
    assert_eq!(costs(&events), turns(&events));
}

#[tokio::test(start_paused = true)]
async fn voi_04_the_next_model_is_asked_while_somebody_speaks_and_only_once() {
    let replies = || vec![after_thinking(LONG); 3];
    let table = started(aloud(6), vec![replies(), replies()]).await;
    pass(seconds(THINKS + 1)).await;
    assert_eq!(asked(&table), [1, 1], "Sam has just begun to speak");
    table.ended().await;
    assert_eq!(asked(&table), [3, 3]);
    nothing_is_wasted(&table).await;
    assert_eq!(table.thread().await.len(), 6);
    table.heard.voices();
}

/// VOI-05: half a second between two speakers, of which 0.3 are in the sound itself.
#[tokio::test(start_paused = true)]
async fn voi_05_the_silence_between_two_speakers_is_a_short_breath() {
    let replies = || vec![after_thinking(LONG); 2];
    let table = draft(aloud(3), vec![replies(), replies()]).await;
    *table.voices.takes.lock().unwrap() = seconds(2);
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    let mut begins = Vec::new();
    while let Ok(live) = watcher.recv().await {
        if let Live::Sentence { .. } = live {
            begins.push(Instant::now());
        }
        if begins.len() == 3 {
            break;
        }
    }
    for pair in begins.windows(2) {
        let silence = pair[1] - pair[0] - seconds(8);
        assert!(silence >= Duration::from_millis(200), "{silence:?}");
        assert!(silence < Duration::from_millis(210), "{silence:?}");
    }
    table.ended().await;
    // The first sentence became sound only once, although it was calculated early.
    assert_eq!(table.voices.said.lock().unwrap().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn voi_04_nothing_of_it_is_seen_or_heard_before_its_turn() {
    let table = draft(
        aloud(2),
        vec![vec![MockReply::says(LONG)], vec![after_thinking(ALSO_LONG)]],
    )
    .await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    pass(seconds(7)).await;
    assert_eq!(asked(&table), [1, 1]);
    assert_eq!(table.open_requests(), 0, "it was complete long ago");
    let is_about_riya = |live: &Live| match live {
        Live::Event(event) => event.payload.agent() == Some(agent(1)),
        Live::Sentence { agent: who, .. }
        | Live::Text { agent: who, .. }
        | Live::Thought { agent: who, .. } => *who == agent(1),
        _ => false,
    };
    assert!(!drain(&mut watcher).iter().any(is_about_riya));
    assert_eq!(table.heard.voices(), [(0, 8)]);
    table.ended().await;
    // After that, everything comes in the usual order.
    let seen = drain(&mut watcher);
    let first = seen.iter().position(is_about_riya).unwrap();
    assert!(matches!(
        &seen[first],
        Live::Event(event) if matches!(event.payload, EventPayload::TurnStarted { .. })
    ));
    assert!(seen.iter().any(|live| matches!(live, Live::Thought { .. })));
    assert!(table.events().await.iter().any(|event| matches!(
        &event.payload,
        EventPayload::ThoughtRecorded { agent: who, .. } if *who == agent(1)
    )));
}

/// A model can think in thousands of small steps. At the beginning of its turn all of them come at the same moment, and a
/// page that gets too many misses the oldest ones.
#[tokio::test(start_paused = true)]
async fn thk_01_a_long_prepared_thought_does_not_flood_the_page() {
    let thought = "Hm ".repeat(3 * LIVE_UPDATES);
    let riya = MockReply {
        thought: thought.clone(),
        ..MockReply::says(&"tea ".repeat(2 * LIVE_UPDATES))
    };
    let settings = Settings {
        muted: vec![agent(1)],
        ..aloud(2)
    };
    let table = draft(settings, vec![vec![MockReply::says(LONG)], vec![riya]]).await;
    table.talk.start().await.unwrap();
    pass(seconds(5)).await;
    let mut watcher = table.talk.watch();
    table.ended().await;
    let mut thoughts = String::new();
    loop {
        match watcher.try_recv() {
            Ok(Live::Thought { text, .. }) => thoughts.push_str(&text),
            Ok(_) => {}
            Err(TryRecvError::Lagged(missed)) => panic!("{missed} updates were missed"),
            Err(_) => break,
        }
    }
    assert_eq!(thoughts, thought);
    assert!(table.events().await.iter().any(|event| matches!(
        &event.payload,
        EventPayload::ThoughtRecorded { thought: Thought::Raw(saved), .. } if *saved == thought
    )));
}

#[tokio::test(start_paused = true)]
async fn voi_04_a_message_of_the_user_makes_it_again_and_its_cost_counts() {
    let riya = vec![MockReply::says("Old."), MockReply::says(ALSO_LONG)];
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], riya]).await;
    pass(seconds(2)).await;
    assert_eq!(asked(&table), [1, 1]);
    let text = "What about cocoa?";
    table.talk.say(text, None).await.unwrap();
    table.talk.say("And milk?", None).await.unwrap();
    pass(seconds(1)).await;
    assert_eq!(costs(&table.events().await), 2, "saved at once");
    assert_eq!(asked(&table), [1, 1], "it is made again only in its turn");
    table.ended().await;
    assert_eq!(asked(&table), [1, 2]);
    let last = format!("{:?}", table.mocks[1].requests()[1]);
    assert!(last.contains(text) && last.contains("And milk?"));
    let said = [
        format!("Sam: {LONG}"),
        format!("User: {text}"),
        "User: And milk?".into(),
        format!("Riya: {ALSO_LONG}"),
    ];
    assert_eq!(table.thread().await, said);
    let progress = Progress::replay(aloud(2), &table.events().await).unwrap().1;
    assert_eq!(progress.cost_micros, 21);
}

/// What the user wrote while the model of the speaker was still writing is known before anything is prepared.
#[tokio::test(start_paused = true)]
async fn voi_04_an_earlier_message_is_in_the_prepared_request() {
    let table = started(aloud(2), vec![vec![slowly(LONG)], vec![]]).await;
    pass(seconds(2)).await;
    table.talk.say("What about cocoa?", None).await.unwrap();
    pass(seconds(8)).await;
    assert_eq!(asked(&table), [1, 1]);
    table.ended().await;
    nothing_is_wasted(&table).await;
    let request = format!("{:?}", table.mocks[1].requests()[0]);
    assert!(request.contains("What about cocoa?"));
}

#[tokio::test(start_paused = true)]
async fn voi_04_whoever_the_user_picks_speaks_and_not_the_prepared_one() {
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], vec![], vec![]]).await;
    pass(seconds(2)).await;
    table.talk.pick(agent(2)).await.unwrap();
    table.ended().await;
    assert_eq!(asked(&table), [1, 1, 1]);
    assert_eq!(table.thread().await[1], "Tom: Mock reply 1");
    assert_eq!(costs(&table.events().await), 3);
}

/// ELM-14. The prepared reply is thrown away, whoever is hit.
#[tokio::test(start_paused = true)]
async fn elm_14_a_shot_of_the_user_throws_the_prepared_turn_away() {
    for target in [0, 1, 2] {
        let scripts = vec![vec![MockReply::says(LONG)], vec![hangs("Old")], vec![]];
        let table = started(with_shots(2, 0), scripts).await;
        pass(seconds(2)).await;
        assert_eq!(table.open_requests(), 1);
        table.talk.fire(agent(target), "Enough.").await.unwrap();
        assert_eq!(table.open_requests(), 0, "cancelled at once");
        table.ended().await;
        let next = if target == 1 { "Tom" } else { "Riya" };
        let last = table.thread().await[1].clone();
        assert!(last.starts_with(next) && !last.contains("Old"), "{last}");
        // Whoever speaks next knows about the shot.
        let speaker = if target == 1 { 2 } else { 1 };
        let requests = table.mocks[speaker].requests();
        let request = format!("{:?}", requests.last().unwrap());
        assert!(request.contains("removed"), "{request}");
        table.heard.voices();
    }
}

#[tokio::test(start_paused = true)]
async fn voi_10_stop_cancels_the_prepared_turn_at_once() {
    let scripts = vec![vec![MockReply::says(LONG)], vec![hangs("Old")]];
    let table = started(aloud(9), scripts).await;
    pass(seconds(3)).await;
    assert_eq!(table.open_requests(), 1);
    let before = Instant::now();
    table.talk.stop().await.unwrap();
    assert!(before.elapsed() < seconds(1));
    assert_eq!(table.open_requests(), 0);
    assert_eq!(table.ended().await, EndReason::UserStopped);
    assert_eq!(table.thread().await, [format!("Sam: {LONG}--")]);
}

/// A complete one also counts if nobody will ever hear it.
#[tokio::test(start_paused = true)]
async fn voi_04_what_is_never_used_was_still_paid_for() {
    let table = started(aloud(9), vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(3)).await;
    assert_eq!(costs(&table.events().await), 1);
    table.talk.stop().await.unwrap();
    table.ended().await;
    assert_eq!(costs(&table.events().await), 2);
    assert_eq!(turns(&table.events().await), 1);
}

#[tokio::test(start_paused = true)]
async fn voi_06_after_skip_the_prepared_turn_is_used() {
    let table = started(
        aloud(2),
        vec![vec![MockReply::says(LONG)], vec![slowly(ALSO_LONG)]],
    )
    .await;
    pass(seconds(4)).await;
    let events = table.events().await;
    let is_turn = |event: &&Event| matches!(event.payload, EventPayload::TurnStarted { .. });
    let turn = events.iter().find(is_turn).unwrap().seq;
    table.talk.skip(turn).await.unwrap();
    pass(seconds(1)).await;
    // It is not complete yet, and goes on where it was.
    assert_eq!(turns(&table.events().await), 2);
    assert_eq!(table.open_requests(), 1);
    table.ended().await;
    nothing_is_wasted(&table).await;
    assert_eq!(table.thread().await[1], format!("Riya: {ALSO_LONG}"));
}

#[tokio::test(start_paused = true)]
async fn run_05_a_complete_reply_survives_a_pause() {
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(3)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(600)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    table.talk.resume().await.unwrap();
    table.ended().await;
    nothing_is_wasted(&table).await;
}

#[tokio::test(start_paused = true)]
async fn run_05_after_a_message_in_a_pause_it_is_made_again() {
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(3)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(20)).await;
    table.talk.say("What about cocoa?", None).await.unwrap();
    table.talk.resume().await.unwrap();
    table.ended().await;
    assert_eq!(asked(&table), [1, 2]);
    assert_eq!(costs(&table.events().await), 3);
    assert_eq!(table.thread().await.last().unwrap(), "Riya: Mock reply 2");
}

#[tokio::test(start_paused = true)]
async fn run_05_an_incomplete_reply_is_thrown_away_when_the_pause_begins() {
    let riya = vec![hangs("Old"), MockReply::says(ALSO_LONG)];
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], riya]).await;
    pass(seconds(3)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(2)).await;
    assert_eq!(table.open_requests(), 1, "Sam still speaks");
    pass(seconds(20)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(table.open_requests(), 0);
    table.talk.resume().await.unwrap();
    table.ended().await;
    assert_eq!(table.thread().await[1], format!("Riya: {ALSO_LONG}"));
}

#[tokio::test(start_paused = true)]
async fn run_05_nothing_is_prepared_if_a_pause_comes_next() {
    let table = started(aloud(9), vec![vec![slowly(LONG)], vec![]]).await;
    pass(seconds(2)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(60)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(asked(&table), [1, 0]);
}

/// Closing the app loses the prepared reply, but not its cost.
#[tokio::test(start_paused = true)]
async fn run_09_closing_during_a_pause_saves_the_cost() {
    let table = started(aloud(9), vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(3)).await;
    table.talk.pause().await.unwrap();
    pass(seconds(20)).await;
    assert_eq!(costs(&table.events().await), 1);
    table.talk.close().await;
    assert_eq!(costs(&table.events().await), 2);
    table.check().await;
}

#[tokio::test(start_paused = true)]
async fn voi_04_after_the_last_turn_nothing_is_prepared() {
    let limits = [
        aloud(1),
        Settings {
            cost_limit_micros: Some(7),
            ..aloud(9)
        },
    ];
    for settings in limits {
        let table = started(settings, vec![vec![MockReply::says(LONG)], vec![]]).await;
        table.ended().await;
        assert_eq!(asked(&table), [1, 0]);
    }
}

/// RUN-09. The prepared reply is not counted before it is used, or the limit would throw away what is paid for.
#[tokio::test(start_paused = true)]
async fn run_09_a_prepared_turn_does_not_end_the_conversation_early() {
    let settings = Settings {
        cost_limit_micros: Some(14),
        ..aloud(9)
    };
    let table = started(settings, vec![vec![MockReply::says(LONG)], vec![]]).await;
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    assert_eq!(table.thread().await.len(), 2);
    nothing_is_wasted(&table).await;
}

/// RUN-08. The warning is something that the next agent has to know.
#[tokio::test(start_paused = true)]
async fn run_08_a_warning_about_the_time_makes_it_again() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(65)),
        ..aloud(2)
    };
    let table = started(settings, vec![vec![MockReply::says(LONG)], vec![]]).await;
    table.ended().await;
    assert_eq!(asked(&table), [1, 2]);
    let requests = table.mocks[1].requests();
    assert_ne!(requests[0], requests[1]);
}

#[tokio::test(start_paused = true)]
async fn run_08_when_the_time_is_up_the_prepared_turn_is_thrown_away() {
    let settings = Settings {
        time_limit: Some(TimeLimit::RunningSeconds(4)),
        ..aloud(9)
    };
    let scripts = vec![vec![MockReply::says(LONG)], vec![hangs("Old")]];
    let table = started(settings, scripts).await;
    pass(seconds(5)).await;
    assert_eq!(table.status().await, SessionStatus::Ending);
    assert_eq!(table.open_requests(), 0);
    assert_eq!(table.ended().await, EndReason::TimeLimit);
    assert_eq!(table.thread().await, [format!("Sam: {LONG}")]);
}

/// Nobody is told, and the model is asked again as if nothing had happened.
#[tokio::test(start_paused = true)]
async fn voi_04_if_preparing_fails_the_turn_is_made_in_the_normal_way() {
    let problems = [
        MockReply::fails(ProviderError::RateLimited { retry_after: None }),
        MockReply::fails(ProviderError::TooLong("too long".into())),
        MockReply::fails(ProviderError::KeyRefused),
        MockReply::says(""),
        busy(),
    ];
    for problem in problems {
        let riya = vec![problem, MockReply::says(ALSO_LONG)];
        let table = draft(aloud(2), vec![vec![MockReply::says(LONG)], riya]).await;
        let mut watcher = table.talk.watch();
        table.talk.start().await.unwrap();
        table.ended().await;
        assert_eq!(asked(&table), [1, 2]);
        assert_eq!(table.thread().await[1], format!("Riya: {ALSO_LONG}"));
        let seen = drain(&mut watcher);
        assert!(
            !seen
                .iter()
                .any(|live| matches!(live, Live::Retrying { .. }))
        );
    }
}

/// Once its turn has come, a reply that began early is tried again like any other (RUN-10).
#[tokio::test(start_paused = true)]
async fn run_10_a_prepared_reply_that_breaks_in_its_turn_is_tried_again() {
    let breaks = MockReply {
        thought: "Hm ".repeat(12),
        word_time: seconds(1),
        ..busy()
    };
    let riya = vec![breaks, MockReply::says(ALSO_LONG)];
    let table = draft(aloud(2), vec![vec![MockReply::says(LONG)], riya]).await;
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    table.ended().await;
    assert_eq!(asked(&table), [1, 2]);
    assert_eq!(table.thread().await[1], format!("Riya: {ALSO_LONG}"));
    let seen = drain(&mut watcher);
    assert!(
        seen.iter()
            .any(|live| matches!(live, Live::Retrying { .. }))
    );
}

/// TOOL-02: whatever was prepared, a tool runs only in its turn, after the words before it.
#[tokio::test(start_paused = true)]
async fn tool_02_a_prepared_turn_uses_no_tool_before_it_is_its_turn() {
    let tool = PretendTool::new("web_search");
    let used = tool.used.clone();
    let riya = vec![
        MockReply {
            text: ALSO_LONG.into(),
            ..asks_for("web_search", json!({ "query": "tea" }))
        },
        MockReply::says("Found."),
    ];
    let grants = [(1, "web_search", Allow)];
    let scripts = vec![vec![MockReply::says(LONG)], riya];
    let table = Table::with_tools(aloud(2), scripts, vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    pass(seconds(7)).await;
    assert_eq!(asked(&table), [1, 1]);
    pass(seconds(8)).await;
    assert!(used.lock().unwrap().is_empty(), "Riya still speaks");
    pass(seconds(2)).await;
    assert_eq!(used.lock().unwrap().len(), 1);
    table.ended().await;
    assert_eq!(asked(&table), [1, 2]);
}

/// TOOL-02: a permission that is taken away meanwhile.
#[tokio::test(start_paused = true)]
async fn tool_02_a_changed_grant_makes_it_again_without_the_tool() {
    let tool = PretendTool::new("web_search");
    let used = tool.used.clone();
    let riya = vec![asks_for("web_search", json!({ "query": "tea" }))];
    let grants = [(1, "web_search", Allow)];
    let scripts = vec![vec![MockReply::says(LONG)], riya];
    let table = Table::with_tools(aloud(2), scripts, vec![tool], &grants).await;
    table.talk.start().await.unwrap();
    pass(seconds(3)).await;
    let denied = table.talk.grant(agent(1), "web_search", GrantMode::Deny);
    denied.await.unwrap();
    table.ended().await;
    assert!(used.lock().unwrap().is_empty());
    let requests = table.mocks[1].requests();
    assert_eq!(requests.len(), 2);
    assert!(!requests[0].tools.is_empty() && requests[1].tools.is_empty());
}

/// ELM-04, ELM-05: the shot is prepared, but nobody is hit before the shooter has spoken in its turn.
#[tokio::test(start_paused = true)]
async fn elm_04_a_prepared_turn_does_not_fire_before_it_is_its_turn() {
    let input = json!({ "target": "Sam", "reason": "Too loud." });
    let riya = MockReply {
        text: ALSO_LONG.into(),
        ..asks_for("fire_at", input)
    };
    let scripts = vec![vec![MockReply::says(LONG)], vec![riya], vec![], vec![]];
    let table = started(with_shots(3, 0), scripts).await;
    let is_shot = |event: &Event| matches!(event.payload, EventPayload::ShotFired { .. });
    pass(seconds(15)).await;
    assert_eq!(asked(&table)[..2], [1, 1]);
    assert!(!table.events().await.iter().any(is_shot));
    pass(seconds(2)).await;
    assert!(table.events().await.iter().any(is_shot));
    table.ended().await;
    // The turn after a shot cannot be prepared, because nobody knew of the shot.
    nothing_is_wasted(&table).await;
    table.heard.voices();
}

/// ELM-11: the action appears in the round after the message that completes this one. The prepared request knows that.
#[tokio::test(start_paused = true)]
async fn elm_11_the_first_round_with_shots_is_prepared_with_the_action() {
    let table = started(with_shots(5, 1), vec![vec![]; 3]).await;
    table.ended().await;
    nothing_is_wasted(&table).await;
    let offered = |who: usize, n: usize| !table.mocks[who].requests()[n].tools.is_empty();
    assert!(!offered(0, 0) && !offered(2, 0));
    assert!(offered(0, 1) && offered(1, 1));
}

/// VOI-06. Its text is prepared, but no sound.
#[tokio::test(start_paused = true)]
async fn voi_06_a_muted_agent_is_prepared_without_a_voice() {
    let settings = Settings {
        muted: vec![agent(1)],
        ..aloud(3)
    };
    let table = started(settings, vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(5)).await;
    assert_eq!(asked(&table), [1, 1]);
    table.ended().await;
    nothing_is_wasted(&table).await;
    assert_eq!(table.voices.said.lock().unwrap().len(), 2);
}

/// VOI-06. The text stays right, and only its sound is of no use.
#[tokio::test(start_paused = true)]
async fn voi_06_whoever_is_muted_meanwhile_only_writes_what_was_prepared() {
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], vec![]]).await;
    pass(seconds(3)).await;
    let muted = Setting::Muted {
        agent: agent(1),
        muted: true,
    };
    table.talk.change(muted).await.unwrap();
    table.ended().await;
    nothing_is_wasted(&table).await;
    assert_eq!(table.heard.voices(), [(0, 8)]);
}

/// Whoever is heard finishes, and until then no other conversation may begin to speak.
#[tokio::test(start_paused = true)]
async fn voi_01_preparing_does_not_let_another_conversation_speak() {
    let began = Instant::now();
    // The first sentence of the next one is ready only after the switch was pressed.
    let scripts = vec![vec![MockReply::says(LONG)], vec![after_thinking(ALSO_LONG)]];
    let table = started(aloud(2), scripts).await;
    pass(seconds(3)).await;
    *table.heard.free_since.lock().unwrap() = None; // before the start, everybody may speak
    table.talk.change(Setting::Voices(false)).await.unwrap();
    table.ended().await;
    let free = table.heard.free_since.lock().unwrap().unwrap();
    assert!(free - began >= seconds(8), "{:?}", free - began);
    nothing_is_wasted(&table).await;
}

#[tokio::test(start_paused = true)]
async fn voi_01_without_voices_nothing_is_prepared() {
    let settings = Settings {
        voices: false,
        ..aloud(4)
    };
    let table = started(settings, vec![vec![slowly(LONG)], vec![]]).await;
    pass(seconds(5)).await;
    assert_eq!(asked(&table), [1, 0]);
    table.ended().await;
    nothing_is_wasted(&table).await;
}

/// The voices work on one text at a time. The next speaker must not make a hole in what is heard now.
#[tokio::test(start_paused = true)]
async fn voi_04_the_voice_of_the_next_one_waits_for_all_sentences_of_this_one() {
    let sam = format!("{LONG} {ALSO_LONG} {LONG}");
    let riya = "Restaurants should therefore always offer both of these.";
    let table = draft(
        aloud(2),
        vec![vec![MockReply::says(&sam)], vec![MockReply::says(riya)]],
    )
    .await;
    *table.voices.takes.lock().unwrap() = seconds(3);
    table.talk.start().await.unwrap();
    table.ended().await;
    let said = table.voices.said.lock().unwrap().clone();
    assert_eq!(said, [LONG, ALSO_LONG, LONG, riya]);
}

#[tokio::test(start_paused = true)]
async fn voi_07_if_the_voice_breaks_meanwhile_the_prepared_turn_is_text() {
    let table = started(aloud(2), vec![vec![MockReply::says(LONG)], vec![]]).await;
    table.voices.broken.store(true, Relaxed);
    table.ended().await;
    nothing_is_wasted(&table).await;
    assert_eq!(table.thread().await.len(), 2);
}

/// RUN-02. Nobody knows whom the user will pick.
#[tokio::test(start_paused = true)]
async fn run_02_if_the_user_picks_nothing_is_prepared() {
    let settings = Settings {
        floor_policy: FloorPolicy::UserPicks,
        ..aloud(9)
    };
    let table = started(settings, vec![vec![MockReply::says(LONG)], vec![]]).await;
    table.talk.pick(agent(0)).await.unwrap();
    pass(seconds(20)).await;
    assert_eq!(asked(&table), [1, 0]);
    table.talk.stop().await.unwrap();
}

/// What a file has to say depends on what was said last (CTX-02).
struct Shelf {
    whole: bool,
}

#[async_trait]
impl Files for Shelf {
    async fn whole(&self, _: &[Uuid], _: u64) -> Option<Vec<Place>> {
        self.whole.then(|| vec![place("All about tea.")])
    }

    async fn find(&self, _: &[Uuid], question: &str) -> Vec<Place> {
        tokio::time::sleep(seconds(1)).await;
        vec![place(question)]
    }
}

fn place(text: &str) -> Place {
    Place {
        source: Source {
            number: 1,
            name: "tea.pdf".into(),
            page: Some(1),
        },
        text: text.into(),
    }
}

/// Sam and Riya with a file.
async fn with_a_file(settings: Settings, shelf: Shelf) -> Table {
    let store = Arc::new(MemoryStore::default());
    let mut new = setup(1, 2, settings);
    let file = Uuid::from_u128(88);
    let document = NewDocument {
        id: file,
        title: "tea.pdf".into(),
        source: "tea.pdf".into(),
        sha256: String::new(),
        text: String::new(),
        pieces: Vec::new(),
    };
    store.add_document(&document).await.unwrap();
    new.documents = vec![file];
    create(&*store, &new).await.unwrap();
    let script = || MockProvider::new(vec![MockReply::says(LONG); 2]).with_cost(7);
    let mocks = vec![script(), script()];
    let (clock, heard) = (Arc::new(TestClock::new()), Arc::new(Heard::default()));
    let voices = Arc::new(PretendVoices::default());
    let parts = Parts {
        files: Arc::new(shelf),
        sound: heard.clone(),
        voices: voices.clone(),
        ..Parts::new(store.clone(), clock.clone(), Arc::new(providers(&mocks)))
    };
    let talk = Conversation::open_on(broadcast::channel(LIVE_UPDATES).0, parts, new.id);
    Table {
        id: new.id,
        store,
        clock,
        mocks,
        talk: talk.await.unwrap(),
        heard,
        voices,
    }
}

/// CTX-01, CTX-02: also with files, no reply is made twice. The search is part of what is prepared.
#[tokio::test(start_paused = true)]
async fn ctx_01_a_turn_with_files_is_prepared_as_well() {
    for whole in [true, false] {
        let table = with_a_file(aloud(4), Shelf { whole }).await;
        table.talk.start().await.unwrap();
        pass(seconds(5)).await;
        assert_eq!(asked(&table), [1, 1]);
        table.ended().await;
        nothing_is_wasted(&table).await;
        assert_eq!(table.thread().await.len(), 4);
    }
}

/// The search for Riya goes on while the user presses Pause. After that, no model is asked any more.
#[tokio::test(start_paused = true)]
async fn run_05_a_pause_during_a_search_asks_nobody() {
    let table = with_a_file(aloud(2), Shelf { whole: false }).await;
    table.talk.start().await.unwrap();
    // One second for the search of Sam, and half of the one for Riya.
    pass(Duration::from_millis(1500)).await;
    assert_eq!(asked(&table), [1, 0]);
    table.talk.pause().await.unwrap();
    pass(seconds(60)).await;
    assert_eq!(table.status().await, SessionStatus::Paused);
    assert_eq!(asked(&table), [1, 0]);
    table.talk.resume().await.unwrap();
    table.ended().await;
    nothing_is_wasted(&table).await;
}
