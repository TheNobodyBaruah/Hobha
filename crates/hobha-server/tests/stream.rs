//! The event stream: nothing is lost, nothing comes twice, and nothing private leaves (PRD section 10).

mod common;

use std::time::Duration;

use common::*;
use hobha_domain::*;
use hobha_server::*;
use hobha_store::EventStore;
use hobha_testkit::MockReply;
use serde_json::json;
use tokio::time::sleep;

/// Viewers who come, go and come back while the conversation runs, all see the same.
#[tokio::test(flavor = "multi_thread")]
async fn prd_10_a_viewer_who_comes_back_misses_nothing() {
    let (api, store) = Api::new(MockReply::says("Tea is best.")).await;
    let mut new = new_session(&["Sam", "Riya", "Tom"]);
    new["settings"]["turn_limit"] = json!(60);
    let new = api.create(new).await;
    let viewers = (0..6_u64).map(|viewer| {
        let api = &api;
        async move {
            let mut seen: Vec<Event> = Vec::new();
            loop {
                let last = seen.last().map_or(0, |event| event.seq.0);
                let mut stream = api.watch(new.id, last).await;
                // Each viewer leaves after another number of events.
                for _ in 0..=viewer * 3 {
                    match stream.event().await {
                        Some(event) => seen.push(event),
                        None => return seen, // it has ended
                    }
                }
            }
        }
    });
    let start = async {
        sleep(Duration::from_millis(20)).await;
        api.done(&path(new.id, "/start"), json!(null)).await;
    };
    let (seen, ()) = tokio::join!(futures::future::join_all(viewers), start);
    let events = store.events(new.id).await.unwrap();
    assert!(events.len() > 120);
    for seen in seen {
        assert_eq!(seen, events);
    }
}

/// It reads nothing for a while, and more happens than the server keeps in memory for it.
#[tokio::test(flavor = "multi_thread")]
async fn prd_10_a_slow_viewer_gets_every_event_too() {
    // The network keeps a few million letters for a viewer. It takes more than that to fall behind.
    let long = format!("{} ", "tea".repeat(500)).repeat(500);
    let store = std::sync::Arc::new(hobha_testkit::MemoryStore::default());
    let reply = MockReply::says(&long);
    let api = Api::with(store.clone(), Mocks { reply, times: 6 }).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["turn_limit"] = json!(12);
    let new = api.create(new).await;
    let mut slow = api.watch(new.id, 0).await;
    let mut quick = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    while quick.next().await.is_some() {} // the conversation is over before the slow one reads
    let (slow_words, seen) = everything(&mut slow).await;
    assert!(slow_words < 12 * 500, "it did not fall behind");
    assert!(seen == store.events(new.id).await.unwrap()); // too long to print
}

/// Behind by a whole turn's words, with no new event that would show it.
#[tokio::test(flavor = "multi_thread")]
async fn prd_10_a_slow_viewer_is_told_that_words_are_missing() {
    let long = format!("{} ", "tea".repeat(500)).repeat(6000) + "end";
    let reply = MockReply {
        hangs: true,
        ..MockReply::says(&long)
    };
    let store = std::sync::Arc::new(hobha_testkit::MemoryStore::default());
    let api = Api::with(store, Mocks { reply, times: 1 }).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    let mut slow = api.watch(new.id, 0).await;
    let mut quick = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    // Whoever falls behind still gets the newest words.
    let last =
        |update: &Update| matches!(update, Update::Text { text, .. } if text.contains("end"));
    quick.wait_for(last).await;
    slow.wait_for(|update| *update == Update::Gap).await;
    api.done(&path(new.id, "/stop"), json!(null)).await;
}

/// The number of words, and all the events, until the stream ends.
async fn everything(stream: &mut Stream) -> (usize, Vec<Event>) {
    let (mut words, mut events) = (0, Vec::new());
    while let Some(update) = stream.next().await {
        match update {
            Update::Event { event } => events.push(event),
            Update::Text { .. } => words += 1,
            _ => {}
        }
    }
    (words, events)
}

/// The conversation ends while the stream is reading what was saved before.
#[tokio::test]
async fn prd_10_what_happens_while_a_viewer_connects_is_not_lost() {
    let store = std::sync::Arc::new(SlowStore::default());
    let api = Api::on(store, hangs("Tea")).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    let watch = async {
        let mut stream = api.watch(new.id, 0).await;
        everything(&mut stream).await.1
    };
    let stop = async {
        sleep(Duration::from_millis(50)).await;
        api.done(&path(new.id, "/stop"), json!(null)).await;
    };
    let (seen, ()) = tokio::join!(watch, stop);
    assert_eq!(seen.last().unwrap().payload, EventPayload::SessionEnded {});
}

/// A viewer who joins in the middle of a turn is told that the first words are missing.
#[tokio::test]
async fn prd_10_a_viewer_in_the_middle_of_a_turn_knows_that_words_are_missing() {
    let (api, _) = Api::new(hangs("One two")).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    let mut first = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    first
        .wait_for(|update| matches!(update, Update::Text { .. }))
        .await;
    let mut second = api.watch(new.id, 0).await;
    let turn = second.wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::TurnStarted { .. }))).await;
    assert!(matches!(turn, Update::Event { .. }));
    assert_eq!(second.next().await, Some(Update::Gap));
    // Asking for more than there is gives whatever comes next.
    let mut third = api.watch(new.id, 1_000_000).await;
    api.done(&path(new.id, "/stop"), json!(null)).await;
    let next = third.event().await.unwrap();
    assert!(matches!(next.payload, EventPayload::SessionEnding { .. }));
}

/// THK-04: data that only the provider understands stays in the backend, live and later.
#[tokio::test]
async fn thk_04_internal_events_never_leave_the_backend() {
    let (api, store) = Api::new(says("Tea")).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    let sam = new.agents[0].id;
    let mut live = api.watch(new.id, 0).await;
    live.event().await.unwrap();
    let add = async |seq, payload| {
        let event = Event {
            session: new.id,
            seq: Seq(seq),
            at: chrono::Utc::now(),
            payload,
        };
        store.append(&[event]).await.unwrap();
    };
    add(2, EventPayload::SessionStarted {}).await;
    add(
        3,
        EventPayload::TurnStarted {
            agent: sam,
            tools: Vec::new(),
        },
    )
    .await;
    let secret = Thought::ProviderData(json!("SECRET"));
    let thought = |thought| EventPayload::ThoughtRecorded {
        agent: sam,
        turn: Seq(3),
        thought,
    };
    add(4, thought(secret)).await;
    add(5, thought(Thought::Raw("Hmm".into()))).await;
    add(
        6,
        EventPayload::SessionPaused {
            interrupted: true,
            after_failures: false,
            cost_unknown: false,
        },
    )
    .await;
    api.done(&path(new.id, "/resume"), json!(null)).await;
    api.done(&path(new.id, "/stop"), json!(null)).await;

    let mut later = api.watch(new.id, 0).await;
    later.event().await.unwrap();
    for stream in [&mut live, &mut later] {
        let mut seen = Vec::new();
        while let Some(event) = stream.event().await {
            assert!(!format!("{event:?}").contains("SECRET"));
            seen.push(event.seq.0);
        }
        assert_eq!(seen[..5], [2, 3, 5, 6, 7]); // 4 is missing, and the rest comes in order
    }
}

/// The stream ends by itself, and does not wait for something that will never come.
#[tokio::test]
async fn prd_10_the_stream_of_an_ended_conversation_ends() {
    let (api, _) = Api::new(MockReply::says("Tea is best.")).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["turn_limit"] = json!(2);
    let new = api.create(new).await;
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    while stream.next().await.is_some() {}
    let last = api.view(new.id).await.last_seq.0;
    assert_eq!(api.watch(new.id, last).await.next().await, None);
    let mut end = api.watch(new.id, last - 1).await;
    let event = end.event().await.unwrap();
    assert_eq!(event.payload, EventPayload::SessionEnded {});
    assert_eq!(end.next().await, None);
}
