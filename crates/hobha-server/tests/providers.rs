//! Saved providers and their keys (SEC-01, PRD section 10). The keychain is one in memory, and the
//! models are a small web server on this computer.

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::HeaderMap;
use axum::routing::post;
use common::*;
use hobha_server::*;
use hobha_store::{EventStore, SavedItems};
use hobha_testkit::{MemoryStore, Notebook};
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};
use tokio::net::TcpListener;

const KEY: &str = "test-SECRET-1";
const OTHER_KEY: &str = "test-SECRET-2";

struct Desk {
    api: Api,
    store: Arc<MemoryStore>,
    keychain: Arc<Notebook>,
}

impl Desk {
    async fn new() -> Desk {
        let store = Arc::new(MemoryStore::default());
        let keychain = Arc::new(Notebook::default());
        let models = SavedModels {
            saved: store.clone(),
            secrets: keychain.clone(),
            keychain_limit: Duration::from_secs(1),
        };
        let mut options = options(store.clone(), Arc::new(models));
        options.saved = store.clone();
        options.secrets = keychain.clone();
        Desk {
            api: Api::start(options).await,
            store,
            keychain,
        }
    }

    async fn add(&self, address: &str, key: Option<&str>) -> ProviderView {
        let response = self.api.post("/api/providers", other(address, key)).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        answer(response).await
    }

    async fn change(&self, provider: &ProviderView, new: Value) -> Response {
        let path = format!("/api/providers/{}", provider.id);
        let request = self.api.request(Method::PATCH, &path).json(&new);
        request.send().await.unwrap()
    }

    async fn delete(&self, provider: &ProviderView) -> Response {
        let path = format!("/api/providers/{}", provider.id);
        let request = self.api.request(Method::DELETE, &path);
        request.send().await.unwrap()
    }

    async fn list(&self) -> Vec<ProviderView> {
        answer(self.api.get("/api/providers").await).await
    }

    /// The keys in the keychain, without the names they are saved under.
    fn keys(&self) -> Vec<String> {
        let saved = self.keychain.saved.lock().unwrap();
        saved.values().cloned().collect()
    }

    /// A draft with one agent for each of these providers.
    async fn draft(&self, providers: &[&ProviderView]) -> SessionView {
        let names = &["Sam", "Riya"][..providers.len()];
        let mut new = new_session(names);
        for (agent, provider) in new["agents"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(providers)
        {
            agent["provider"] = json!(provider.id);
        }
        self.api.create(new).await
    }
}

fn other(address: &str, key: Option<&str>) -> Value {
    json!({ "kind": "openai_compatible", "label": "Mine", "address": address, "key": key })
}

/// What came back, after making sure that it holds no key.
async fn answer<T: serde::de::DeserializeOwned>(response: Response) -> T {
    let text = response.text().await.unwrap();
    assert!(!text.contains("SECRET"), "{text}");
    serde_json::from_str(&text).unwrap()
}

async fn refused(response: Response, status: StatusCode) -> Reason {
    assert_eq!(response.status(), status);
    answer::<Problem>(response).await.reason
}

/// A provider that notes the key it was sent with each request, and answers "Tea".
struct Fake {
    address: String,
    sent: Arc<Mutex<Vec<Option<String>>>>,
}

impl Fake {
    async fn new() -> Fake {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let notes = sent.clone();
        let reply = move |headers: HeaderMap| async move {
            let key = headers.get("Authorization");
            let key = key.map(|key| key.to_str().unwrap().to_owned());
            notes.lock().unwrap().push(key);
            // A moment, so that the conversation does not fill the memory.
            tokio::time::sleep(Duration::from_millis(20)).await;
            "data: {\"choices\":[{\"delta\":{\"content\":\"Tea\"},\"finish_reason\":\"stop\"}]}\n\n\
             data: [DONE]\n\n"
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let app = Router::new().route("/v1/chat/completions", post(reply));
        tokio::spawn(async move { axum::serve(listener, app).await });
        Fake { address, sent }
    }

    fn sent(&self) -> Vec<Option<String>> {
        self.sent.lock().unwrap().clone()
    }
}

#[tokio::test]
async fn sec_01_a_key_can_be_set_and_never_read() {
    let desk = Desk::new().await;
    let new = json!({ "kind": "nvidia", "label": " NVIDIA\n", "address": null, "key": format!(" {KEY}\n") });
    let response = desk.api.post("/api/providers", new).await;
    let added: ProviderView = answer(response).await;
    assert_eq!(added.label, "NVIDIA");
    assert_eq!(added.address, "https://integrate.api.nvidia.com/v1");
    assert!(added.has_key);
    assert_eq!(desk.keys(), [KEY]);
    assert_eq!(desk.list().await, std::slice::from_ref(&added));

    let new = json!({ "kind": "nvidia", "label": "Mine", "address": null, "key": OTHER_KEY });
    let changed: ProviderView = answer(desk.change(&added, new).await).await;
    assert!(changed.has_key);
    assert_eq!(desk.keys(), [OTHER_KEY], "the old key is gone");

    // Without a key in the request, the saved one stays.
    let new = json!({ "kind": "nvidia", "label": "Trial", "address": null, "key": null });
    let changed: ProviderView = answer(desk.change(&added, new).await).await;
    assert!(changed.has_key);
    assert_eq!(desk.keys(), [OTHER_KEY]);

    let row = format!("{:?}", desk.store.providers().await.unwrap());
    assert!(row.contains("Trial") && !row.contains("SECRET"), "{row}");
}

/// Hobha knows where each of them is. Whatever address comes with the request is ignored, so that a key
/// for OpenAI cannot be sent anywhere else.
#[tokio::test]
async fn llm_01_every_service_can_be_added() {
    let desk = Desk::new().await;
    for (kind, address, needs_key) in [
        ("openai", "https://api.openai.com/v1", true),
        ("anthropic", "https://api.anthropic.com/v1", true),
        (
            "gemini",
            "https://generativelanguage.googleapis.com/v1beta",
            true,
        ),
        ("nvidia", "https://integrate.api.nvidia.com/v1", true),
        ("deepseek", "https://api.deepseek.com", true),
        ("minimax", "https://api.minimax.io/v1", true),
        ("openrouter", "https://openrouter.ai/api/v1", true),
        ("ollama", "http://localhost:11434/v1", false),
    ] {
        let new = json!({ "kind": kind, "label": kind, "address": "https://example.com/v1", "key": null });
        let added: ProviderView = answer(desk.api.post("/api/providers", new).await).await;
        assert_eq!(added.address, address);
        // Nothing is asked for more than it needs: a conversation without a needed key does not start.
        if needs_key {
            let draft = desk.draft(&[&added]).await;
            let start = desk.api.post(&path(draft.id, "/start"), json!({})).await;
            let reason = refused(start, StatusCode::CONFLICT).await;
            assert_eq!(reason, Reason::NoProvider, "{kind}");
        }
    }
}

#[tokio::test]
async fn sec_01_a_key_goes_to_its_own_provider_and_nowhere_else() {
    let desk = Desk::new().await;
    let (first, second) = (Fake::new().await, Fake::new().await);
    let with_key = desk.add(&first.address, Some(KEY)).await;
    let without = desk.add(&second.address, None).await;
    assert!(with_key.has_key && !without.has_key);
    let draft = desk.draft(&[&with_key, &without]).await;
    assert_eq!(draft.agents[0].provider, Some(with_key.id));

    desk.api.done(&path(draft.id, "/start"), json!({})).await;
    let mut stream = desk.api.watch(draft.id, 0).await;
    while first.sent().len() < 2 || second.sent().len() < 2 {
        stream.next().await.unwrap();
    }
    desk.api.done(&path(draft.id, "/stop"), json!({})).await;
    let bearer = Some(format!("Bearer {KEY}"));
    assert!(first.sent().iter().all(|sent| *sent == bearer));
    assert!(second.sent().iter().all(Option::is_none));

    let events = desk.store.events(draft.id).await.unwrap();
    assert!(!serde_json::to_string(&events).unwrap().contains("SECRET"));
    let view: SessionView = answer(desk.api.get(&path(draft.id, "")).await).await;
    assert_eq!(view.id, draft.id);
}

/// Otherwise changing the address would send the key to a stranger.
#[tokio::test]
async fn sec_01_a_new_address_does_not_get_the_old_key() {
    let desk = Desk::new().await;
    let (first, second) = (Fake::new().await, Fake::new().await);
    let provider = desk.add(&first.address, Some(KEY)).await;
    let changed = desk.change(&provider, other(&second.address, None)).await;
    assert!(!answer::<ProviderView>(changed).await.has_key);
    assert!(desk.keys().is_empty());

    let changed = desk.change(&provider, other(&first.address, Some(OTHER_KEY)));
    assert!(answer::<ProviderView>(changed.await).await.has_key);
    let nvidia = json!({ "kind": "nvidia", "label": "Mine", "address": null, "key": null });
    let changed: ProviderView = answer(desk.change(&provider, nvidia).await).await;
    assert!(!changed.has_key, "another kind has another address too");
    assert!(desk.keys().is_empty());
}

/// The whole address is the same provider as its first part, so the key stays.
#[tokio::test]
async fn llm_01_a_whole_pasted_address_is_shortened() {
    let desk = Desk::new().await;
    let fake = Fake::new().await;
    let whole = format!("{}/chat/completions", fake.address);
    let provider = desk.add(&whole, Some(KEY)).await;
    assert_eq!(provider.address, fake.address);
    // One that was saved before Hobha shortened them.
    let mut saved = desk.store.providers().await.unwrap().remove(0);
    saved.address = Some(whole);
    desk.store.change_provider(&saved).await.unwrap();
    assert_eq!(desk.list().await, std::slice::from_ref(&provider));
    let changed = desk.change(&provider, other(&fake.address, None)).await;
    assert!(answer::<ProviderView>(changed).await.has_key);
}

#[tokio::test]
async fn sec_01_deleting_a_provider_deletes_its_key() {
    let desk = Desk::new().await;
    let provider = desk.add("http://127.0.0.1:1/v1", Some(KEY)).await;
    // The key cannot be deleted now, so the provider stays where the user can see it.
    desk.keychain.broken.store(true, Ordering::Relaxed);
    let reason = refused(
        desk.delete(&provider).await,
        StatusCode::INTERNAL_SERVER_ERROR,
    )
    .await;
    assert_eq!(reason, Reason::Keychain);
    assert_eq!(desk.list().await.len(), 1);

    desk.keychain.broken.store(false, Ordering::Relaxed);
    assert_eq!(
        desk.delete(&provider).await.status(),
        StatusCode::NO_CONTENT
    );
    assert!(desk.keys().is_empty());
    assert!(desk.list().await.is_empty());
    let reason = refused(desk.delete(&provider).await, StatusCode::NOT_FOUND).await;
    assert_eq!(reason, Reason::NotFound);
}

#[tokio::test]
async fn sec_01_a_key_that_cannot_be_kept_is_not_said_to_be_there() {
    let desk = Desk::new().await;
    desk.keychain.broken.store(true, Ordering::Relaxed);
    let new = other("http://127.0.0.1:1/v1", Some(KEY));
    let response = desk.api.post("/api/providers", new).await;
    let reason = refused(response, StatusCode::INTERNAL_SERVER_ERROR).await;
    assert_eq!(reason, Reason::Keychain);
    let list = desk.list().await;
    assert_eq!(list.len(), 1, "the rest of what the user typed is kept");
    assert!(!list[0].has_key);
}

#[tokio::test]
async fn sec_01_unsafe_addresses_and_broken_keys_are_refused() {
    let desk = Desk::new().await;
    for (address, key, reason) in [
        ("", None, Reason::BadAddress),
        ("ftp://example.com", None, Reason::BadAddress),
        // These would put a secret into the database.
        ("https://me:SECRET@example.com/v1", None, Reason::BadAddress),
        ("https://SECRET@example.com/v1", None, Reason::BadAddress),
        (
            "https://example.com/v1?key=SECRET",
            None,
            Reason::BadAddress,
        ),
        ("https://example.com/v1#SECRET", None, Reason::BadAddress),
        ("http://example.com/v1", Some(KEY), Reason::NotEncrypted),
        ("https://example.com/v1", Some("SECRET key"), Reason::BadKey),
        ("https://example.com/v1", Some("SECRETé"), Reason::BadKey),
    ] {
        let response = desk.api.post("/api/providers", other(address, key)).await;
        assert_eq!(
            refused(response, StatusCode::CONFLICT).await,
            reason,
            "{address}"
        );
    }
    let mut unnamed = other("https://example.com/v1", None);
    unnamed["label"] = json!(" ");
    let response = desk.api.post("/api/providers", unnamed).await;
    assert_eq!(
        refused(response, StatusCode::CONFLICT).await,
        Reason::NoLabel
    );
    // A mistake in the request itself is not repeated either.
    let wrong = json!({ "kind": "nvidia", "label": "N", "address": null, "kee": KEY });
    let response = desk.api.post("/api/providers", wrong).await;
    let reason = refused(response, StatusCode::BAD_REQUEST).await;
    assert_eq!(reason, Reason::InvalidRequest);
    assert!(desk.list().await.is_empty() && desk.keys().is_empty());

    // An address may lose its encryption only together with its key.
    let provider = desk.add("https://example.com/v1", Some(KEY)).await;
    let plain = desk
        .change(&provider, other("http://example.com/v1", None))
        .await;
    assert!(!answer::<ProviderView>(plain).await.has_key);
}

/// Sending the conversation without a key would tell the provider everything for nothing.
#[tokio::test]
async fn sec_01_nothing_is_sent_when_the_key_is_missing() {
    let desk = Desk::new().await;
    let fake = Fake::new().await;
    let provider = desk.add(&fake.address, Some(KEY)).await;
    let draft = desk.draft(&[&provider]).await;
    let start = path(draft.id, "/start");
    let refuses = async || {
        let response = desk.api.post(&start, json!({})).await;
        let problem = problem(response, StatusCode::CONFLICT).await;
        assert_eq!(problem.reason, Reason::NoProvider);
        assert_eq!(problem.agent, Some(draft.agents[0].id));
    };
    // The keychain asks the user something, and nobody answers. Stop and closing must still work.
    desk.keychain.waits.store(true, Ordering::Relaxed);
    refuses().await;
    desk.keychain.waits.store(false, Ordering::Relaxed);

    let key = std::mem::take(&mut *desk.keychain.saved.lock().unwrap());
    refuses().await;
    assert!(fake.sent().is_empty());

    // Pressing Start again is enough once the key is back.
    *desk.keychain.saved.lock().unwrap() = key;
    desk.api.done(&start, json!({})).await;

    let nvidia = json!({ "kind": "nvidia", "label": "N", "address": null, "key": null });
    let nvidia: ProviderView = answer(desk.api.post("/api/providers", nvidia).await).await;
    let draft = desk.draft(&[&nvidia]).await;
    let response = desk.api.post(&path(draft.id, "/start"), json!({})).await;
    let reason = refused(response, StatusCode::CONFLICT).await;
    assert_eq!(reason, Reason::NoProvider, "NVIDIA always needs a key");
}

#[tokio::test]
async fn thk_06_the_page_learns_what_a_model_can_do() {
    let desk = Desk::new().await;
    let new = json!({ "kind": "anthropic", "label": "A", "address": null, "key": null });
    let claude: ProviderView = answer(desk.api.post("/api/providers", new).await).await;
    // Nothing is known about models behind an address of the user's own.
    let other = desk.add("http://127.0.0.1:1/v1", None).await;
    for (provider, model, expected) in [
        (
            &claude,
            "claude-opus-5-6",
            json!({ "support": "has_lowest", "choices": ["default", "low", "medium", "high"] }),
        ),
        (
            &claude,
            "%20claude-haiku-4-5",
            json!({ "support": "can_turn_off", "choices": ["default", "off"] }),
        ),
        (
            &other,
            "any%2Fmodel:4b",
            json!({ "support": "unknown", "choices": ["default"] }),
        ),
    ] {
        let path = format!("/api/providers/{}/thinking?model={model}", provider.id);
        let given: Value = answer(desk.api.get(&path).await).await;
        assert_eq!(given, expected, "{model}");
    }
    let no_model = format!("/api/providers/{}/thinking", claude.id);
    assert_eq!(
        desk.api.get(&no_model).await.status(),
        StatusCode::BAD_REQUEST
    );
    let nobody = format!("/api/providers/{}/thinking?model=m", uuid::Uuid::new_v4());
    assert_eq!(desk.api.get(&nobody).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn agt_01_saved_agents_can_be_used_again() {
    let desk = Desk::new().await;
    let provider = desk.add("http://127.0.0.1:1/v1", None).await;
    let mut agent = json!({ "name": " Sam\n", "avatar": "voltkit", "system_prompt": "You are Sam.\n",
        "provider": provider.id, "model": " \"some/model\" ", "thinking": "off", "reads_at_most": 5 });
    let response = desk.api.post("/api/agents", agent.clone()).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let saved: Value = response.json().await.unwrap();
    assert_eq!(saved["name"], "Sam");
    assert_eq!(saved["model"], "some/model");
    assert_eq!(saved["thinking"], "off");
    assert_eq!(saved["reads_at_most"], 2_000, "CTX-04: less makes no sense");
    assert_eq!(
        saved["system_prompt"], "You are Sam.\n",
        "AGT-05: never rewritten"
    );

    let one = format!("/api/agents/{}", saved["id"].as_str().unwrap());
    let change = async |new: &Value| {
        let request = desk.api.request(Method::PATCH, &one).json(new);
        request.send().await.unwrap()
    };
    agent["name"] = json!("Riya");
    assert_eq!(change(&agent).await.status(), StatusCode::OK);
    let list: Value = desk.api.get("/api/agents").await.json().await.unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "Riya");

    for (field, wrong, reason) in [
        ("name", json!(" "), "no_name"),
        ("name", json!("The user"), "users_label"),
        ("provider", json!(uuid::Uuid::new_v4()), "unknown_provider"),
    ] {
        let mut new = agent.clone();
        new[field] = wrong;
        for response in [
            change(&new).await,
            desk.api.post("/api/agents", new.clone()).await,
        ] {
            assert_eq!(response.status(), StatusCode::CONFLICT);
            let problem: Value = response.json().await.unwrap();
            assert_eq!(problem["reason"], reason);
        }
    }

    // Agents outlive their provider.
    desk.delete(&provider).await;
    let list: Value = desk.api.get("/api/agents").await.json().await.unwrap();
    assert_eq!(list[0]["provider"], Value::Null);
    let delete = async || desk.api.request(Method::DELETE, &one).send().await.unwrap();
    assert_eq!(delete().await.status(), StatusCode::NO_CONTENT);
    assert_eq!(delete().await.status(), StatusCode::NOT_FOUND);
}
