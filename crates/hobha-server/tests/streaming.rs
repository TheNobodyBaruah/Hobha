//! Streaming to YouTube, with a pretended recorder (LIV-01 to LIV-08). What is really sent is tested in `hobha-media`.

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use common::*;
use hobha_server::*;
use hobha_store::EventStore;
use hobha_testkit::{MemoryStore, Notebook};
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};

const KEY: &str = "test-SECR-ETke-yabc-defg";
const OTHER_KEY: &str = "next-SECR-ETke-yabc-defg";
const ADDRESS: &str = "rtmps://a.rtmps.youtube.com/live2";

struct Desk {
    api: Api,
    store: Arc<MemoryStore>,
    keychain: Arc<Notebook>,
}

impl Desk {
    async fn new() -> Desk {
        let (store, keychain) = (
            Arc::new(MemoryStore::default()),
            Arc::new(Notebook::default()),
        );
        let mocks = Mocks {
            reply: says("Tea"),
            times: 9,
        };
        let options = Options {
            secrets: keychain.clone(),
            ..options(store.clone(), Arc::new(mocks))
        };
        Desk {
            api: Api::start(options).await,
            store,
            keychain,
        }
    }

    async fn save(&self, body: Value) -> Response {
        let request = self.api.request(Method::PUT, "/api/stream");
        request.json(&body).send().await.unwrap()
    }

    /// Everything that the API says about it, as it is sent.
    async fn says(&self) -> String {
        let answer = self.api.get("/api/stream").await;
        assert_eq!(answer.status(), StatusCode::OK);
        answer.text().await.unwrap()
    }

    async fn view(&self) -> StreamView {
        serde_json::from_str(&self.says().await).unwrap()
    }

    fn keys(&self) -> Vec<String> {
        let saved = self.keychain.saved.lock().unwrap();
        saved.values().cloned().collect()
    }

    /// What is in the database.
    async fn row(&self) -> String {
        let settings = self.store.app_settings().await.unwrap();
        serde_json::to_string(&settings).unwrap() + &format!("{settings:?}")
    }
}

fn choices(address: &str, key: Option<&str>) -> Value {
    json!({ "address": address, "key": key, "size": "p1080", "delayed": true })
}

#[tokio::test]
async fn sec_01_the_stream_key_is_only_in_the_keychain() {
    let desk = Desk::new().await;
    let nothing = desk.view().await;
    assert!(!nothing.has_key && nothing.address.is_empty());
    assert!(nothing.delayed, "the delay is on at first");

    let saved = desk
        .save(choices(ADDRESS, Some(&format!(" {KEY}\n"))))
        .await;
    assert_eq!(saved.status(), StatusCode::OK);
    let said = saved.text().await.unwrap();
    assert!(!said.contains("SECR"), "{said}");
    assert_eq!(desk.keys(), [KEY]);
    assert!(desk.view().await.has_key);
    assert_eq!(desk.view().await.address, ADDRESS);
    for words in [desk.says().await, desk.row().await] {
        assert!(!words.contains("SECR"), "{words}");
    }

    // Without a key in the request, the saved one stays. A new one takes its place.
    desk.save(choices(ADDRESS, None)).await;
    assert_eq!(desk.keys(), [KEY]);
    desk.save(choices(ADDRESS, Some(OTHER_KEY))).await;
    assert_eq!(desk.keys(), [OTHER_KEY], "the old key is gone");

    let gone = desk.api.request(Method::DELETE, "/api/stream/key").send();
    assert_eq!(gone.await.unwrap().status(), StatusCode::NO_CONTENT);
    assert!(desk.keys().is_empty() && !desk.view().await.has_key);
    assert_eq!(desk.view().await.address, ADDRESS, "the rest stays");
}

/// It is the database that keeps the address, so this is where a key could slip through.
#[tokio::test]
async fn sec_01_a_key_in_the_wrong_place_is_neither_kept_nor_repeated() {
    let desk = Desk::new().await;
    let with_key = format!("{ADDRESS}/{KEY}");
    for (body, reason) in [
        (choices(&with_key, None), Reason::BadAddress),
        (choices(KEY, None), Reason::BadAddress),
        (
            choices("rtmp://a.rtmp.youtube.com/live2", Some(KEY)),
            Reason::NotEncrypted,
        ),
        (
            choices("rtmps://example.com/live2", Some(KEY)),
            Reason::BadAddress,
        ),
        (choices(ADDRESS, Some(&with_key)), Reason::BadKey),
        (choices(ADDRESS, Some("SECR ET")), Reason::BadKey),
    ] {
        let refused = desk.save(body).await;
        assert_eq!(refused.status(), StatusCode::CONFLICT);
        let said = refused.text().await.unwrap();
        assert!(!said.contains("SECR"), "{said}");
        let problem: Problem = serde_json::from_str(&said).unwrap();
        assert_eq!(problem.reason, reason);
    }
    // A mistake in the request itself is not repeated either.
    for wrong in [
        json!({ "address": ADDRESS, "kee": KEY, "size": "p1080", "delayed": true }),
        json!({ "address": ADDRESS, "key": [KEY], "size": "p1080", "delayed": true }),
        json!({ "address": ADDRESS, "key": null, "size": KEY, "delayed": true }),
        json!(KEY),
    ] {
        let refused = desk.save(wrong).await;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
        let said = refused.text().await.unwrap();
        assert!(!said.contains("SECR"), "{said}");
    }
    assert!(desk.keys().is_empty());
    assert!(!desk.row().await.contains("SECR"));
}

#[tokio::test]
async fn sec_01_a_stream_key_that_cannot_be_kept_is_not_said_to_be_there() {
    let desk = Desk::new().await;
    desk.keychain.broken.store(true, Ordering::Relaxed);
    let refused = desk.save(choices(ADDRESS, Some(KEY))).await;
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let said = refused.text().await.unwrap();
    assert!(!said.contains("SECR"), "{said}");
    assert!(!desk.view().await.has_key);

    // One that cannot be deleted is still there, and Hobha says so.
    desk.keychain.broken.store(false, Ordering::Relaxed);
    desk.save(choices(ADDRESS, Some(KEY))).await;
    desk.keychain.broken.store(true, Ordering::Relaxed);
    let refused = desk.api.request(Method::DELETE, "/api/stream/key").send();
    let refused = refused.await.unwrap();
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(desk.view().await.has_key);
}
