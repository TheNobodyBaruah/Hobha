//! Voices that have to be paid for (VOI-02, RUN-09). Each spoken word takes one second here, a sentence costs
//! [`SENTENCE`], and a reply 7.

mod common;

use std::sync::atomic::Ordering::Relaxed;

use common::*;
use hobha_domain::*;
use hobha_orchestrator::Live;
use hobha_testkit::{MockProvider, MockReply};

/// Eight words each, so eight seconds. Both are long enough to be spoken alone.
const ONE: &str = "Honestly, almost everybody underestimates the wonderful afternoon tea. ";
const TWO: &str = "Coffee certainly makes hardworking people nervous every morning.";

const CLOUD: [Voice; 2] = [Voice::GeminiKore, Voice::GeminiPuck];

fn aloud(turns: u32) -> Settings {
    Settings {
        turn_limit: Some(turns),
        voices: true,
        user_takes_part: true,
        ..Settings::default()
    }
}

/// Everybody always says two sentences.
async fn table(settings: Settings, voices: [Voice; 2]) -> Table {
    let mock = || {
        let reply = MockReply::says(&format!("{ONE}{TWO}"));
        MockProvider::new(vec![reply; 20]).with_cost(7)
    };
    Table::with_voices(settings, vec![mock(), mock()], &voices).await
}

async fn started(settings: Settings, voices: [Voice; 2]) -> Table {
    let table = table(settings, voices).await;
    table.talk.start().await.unwrap();
    table
}

/// What was paid for voices, and by whom.
fn paid(events: &[Event]) -> Vec<(AgentId, u64)> {
    let paid = events.iter().filter_map(|event| match &event.payload {
        EventPayload::UsageRecorded {
            agent,
            model,
            cost_micros,
            ..
        } if model == "voice" => Some((agent.unwrap(), cost_micros.unwrap())),
        _ => None,
    });
    paid.collect()
}

fn said(table: &Table) -> u64 {
    table.voices.said.lock().unwrap().len() as u64
}

/// Everything that was made is paid for once, whatever has become of it.
async fn all_is_counted(table: &Table) {
    let events = table.events().await;
    let sum: u64 = paid(&events).iter().map(|(_, cost)| cost).sum();
    assert_eq!(sum, said(table) * SENTENCE);
}

#[tokio::test(start_paused = true)]
async fn run_09_each_sentence_is_counted_once_also_if_it_was_prepared() {
    let table = started(aloud(4), CLOUD).await;
    table.ended().await;
    assert_eq!(
        said(&table),
        8,
        "two sentences in each turn, and none twice"
    );
    all_is_counted(&table).await;
    let events = table.events().await;
    for seat in [0, 1] {
        let own = paid(&events)
            .into_iter()
            .filter(|(who, _)| *who == agent(seat));
        assert_eq!(own.map(|(_, cost)| cost).sum::<u64>(), 4 * SENTENCE);
    }
    table.heard.voices();
    table.check().await;
}

#[tokio::test(start_paused = true)]
async fn voi_02_a_voice_on_this_computer_costs_nothing_beside_one_that_does() {
    let table = started(aloud(2), [Voice::GeminiKore, Voice::Heart]).await;
    table.ended().await;
    let events = table.events().await;
    assert!(paid(&events).iter().all(|(who, _)| *who == agent(0)));
    let sum: u64 = paid(&events).iter().map(|(_, cost)| cost).sum();
    assert_eq!(sum, 2 * SENTENCE);
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8), (1, 8), (1, 8)]);
}

/// The user writes when the first sentence of Riya is already sound. It is never heard, but it was paid for.
#[tokio::test(start_paused = true)]
async fn run_09_a_sentence_that_was_made_for_nothing_counts() {
    let table = started(aloud(2), CLOUD).await;
    pass(seconds(12)).await;
    assert_eq!(said(&table), 3);
    table.talk.say("Wait.", None).await.unwrap();
    table.ended().await;
    assert_eq!(said(&table), 5);
    all_is_counted(&table).await;
}

#[tokio::test(start_paused = true)]
async fn run_09_stop_and_closing_lose_no_cost() {
    for closes in [true, false] {
        let table = started(aloud(9), CLOUD).await;
        pass(seconds(12)).await;
        if closes {
            table.talk.close().await;
        } else {
            table.talk.stop().await.unwrap();
            table.ended().await;
        }
        assert_eq!(said(&table), 3, "one of them was prepared");
        all_is_counted(&table).await;
        table.check().await;
    }
}

/// The turn of Sam costs 7 and 6. With the first sentence of Riya it would be 16, and she could not say it any more.
#[tokio::test(start_paused = true)]
async fn run_09_a_prepared_voice_does_not_end_the_conversation_early() {
    let settings = Settings {
        cost_limit_micros: Some(15),
        ..aloud(9)
    };
    let table = started(settings, CLOUD).await;
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    assert_eq!(table.thread().await.len(), 2);
    all_is_counted(&table).await;
}

/// The replies alone would cost 14, which is not yet too much.
#[tokio::test(start_paused = true)]
async fn run_09_voices_count_towards_the_limit() {
    let settings = Settings {
        cost_limit_micros: Some(13),
        ..aloud(9)
    };
    let table = started(settings, CLOUD).await;
    assert_eq!(table.ended().await, EndReason::BudgetLimit);
    assert_eq!(table.thread().await.len(), 1);
    all_is_counted(&table).await;
}

/// Another voice would not be what the user chose, and asking again would only be refused again.
#[tokio::test(start_paused = true)]
async fn voi_07_after_a_limit_the_rest_is_text_and_the_user_is_told_why() {
    let table = table(aloud(4), [Voice::GeminiKore, Voice::Heart]).await;
    table.voices.limit.store(true, Relaxed);
    let mut watcher = table.talk.watch();
    table.talk.start().await.unwrap();
    assert_eq!(table.ended().await, EndReason::TurnLimit);
    assert_eq!(table.thread().await.len(), 4);
    let failed: Vec<(AgentId, String)> = drain(&mut watcher)
        .into_iter()
        .filter_map(|live| match live {
            Live::VoiceFailed { agent, why, .. } => Some((agent, why)),
            _ => None,
        })
        .collect();
    let told = (agent(0), "The limit is reached.".to_owned());
    assert_eq!(failed, [told.clone(), told]);
    assert!(table.heard.voices().iter().all(|(seat, _)| *seat == 1));
    // Sam was tried once in each of their two turns.
    assert_eq!(said(&table), 2 + 4);
    assert!(paid(&table.events().await).is_empty());
}

#[tokio::test(start_paused = true)]
async fn voi_02_a_cloud_voice_needs_no_download() {
    let table = table(aloud(2), [Voice::GeminiKore, Voice::Heart]).await;
    table.voices.missing.store(true, Relaxed);
    table.talk.start().await.unwrap();
    table.ended().await;
    assert_eq!(table.heard.voices(), [(0, 8), (0, 8)]);
}
