//! One conversation on the real database, in real time.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use hobha_domain::*;
use hobha_orchestrator::{Conversation, SystemClock, create, recover};
use hobha_store::{EventStore, PgStore};
use hobha_testkit::{MockProvider, MockReply, with_database};
use tokio::time::sleep;

/// However slow the computer is. A fixed time would be too short on some of them.
async fn wait_for_messages(store: &PgStore, id: SessionId, count: usize) {
    let enough = async {
        loop {
            let events = store.events(id).await.unwrap();
            if events.iter().filter_map(line).count() >= count {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
    };
    let limit = Duration::from_secs(30);
    tokio::time::timeout(limit, enough).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn run_06_a_conversation_survives_a_restart_and_stops_in_time() {
    with_database(async |url| {
        let clock = Arc::new(SystemClock);
        let quick = MockReply {
            word_time: Duration::from_millis(5),
            ..MockReply::says("Tea is best.")
        };
        let mocks = vec![MockProvider::new(always(&quick)); 3];
        let new = setup(1, 3, settings(true));

        let store = Arc::new(PgStore::open(&url).await.unwrap());
        create(&*store, &new).await.unwrap();
        let open = Conversation::open(
            store.clone(),
            clock.clone(),
            Arc::new(providers(&mocks)),
            new.id,
        );
        let talk = open.await.unwrap();
        talk.start().await.unwrap();
        wait_for_messages(&store, new.id, 4).await;
        // Every connection is cut, as in a crash. Nothing can be saved any more.
        store.close().await;
        talk.closed().await;

        let store = Arc::new(PgStore::open(&url).await.unwrap());
        let before = store.events(new.id).await.unwrap();
        let said = before.iter().filter_map(line).count();
        assert!(said >= 4);
        let found = recover(store.clone(), clock.clone()).await.unwrap();
        assert_eq!(found, [new.id]);

        let open = Conversation::open(store.clone(), clock, Arc::new(providers(&mocks)), new.id);
        let talk = open.await.unwrap();
        talk.say("Why?", Some(agent(1))).await.unwrap();
        talk.resume().await.unwrap();
        wait_for_messages(&store, new.id, said + 3).await;
        let pressed = Instant::now();
        talk.stop().await.unwrap();
        assert!(pressed.elapsed() < Duration::from_secs(2));

        let events = store.events(new.id).await.unwrap();
        assert_eq!(events[..before.len()], before);
        let session = store.session(new.id).await.unwrap();
        assert_eq!(session.status, SessionStatus::Ended);
        assert_eq!(session, Session::replay(&events).unwrap());
        store.close().await;
    })
    .await;
}
