//! Web pages, links and the search service through the local API, with a pretend internet.

mod common;

use std::sync::Arc;

use common::*;
use hobha_domain::*;
use hobha_llm::ToolCall;
use hobha_server::*;
use hobha_store::{EventStore, SearchService};
use hobha_testkit::{MemoryStore, MockReply, Notebook};
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};

struct Home {
    api: Api,
    store: Arc<MemoryStore>,
    keychain: Arc<Notebook>,
}

/// Every agent does these calls, and then says something.
async fn start(calls: &[(&str, Value)]) -> Home {
    let calls = calls.iter().enumerate().map(|(n, (tool, input))| ToolCall {
        id: format!("call-{n}"),
        name: (*tool).into(),
        input: input.clone(),
    });
    let reply = MockReply {
        calls: calls.collect(),
        ..says("Good.")
    };
    let store = Arc::new(MemoryStore::default());
    let keychain = Arc::new(Notebook::default());
    let options = Options {
        documents: store.clone(),
        secrets: keychain.clone(),
        ..options(store.clone(), Arc::new(Mocks { reply, times: 9 }))
    };
    Home {
        api: Api::start(options).await,
        store,
        keychain,
    }
}

async fn choose(api: &Api, body: Value) -> Response {
    let request = api.request(Method::PUT, "/api/web-search").json(&body);
    request.send().await.unwrap()
}

/// What the tools gave in the first turn, and whether they were refused.
async fn results(api: &Api, grants: Value) -> Vec<(String, bool)> {
    let events = talk(api, 1, [grants, json!({})]).await;
    let results = events.into_iter().filter_map(|event| match event.payload {
        EventPayload::ToolCallFinished {
            output, refused, ..
        } => Some((output, refused)),
        _ => None,
    });
    results.collect()
}

/// Two agents talk for some turns.
async fn talk(api: &Api, turns: u32, grants: [Value; 2]) -> Vec<Event> {
    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["turn_limit"] = json!(turns);
    for (place, grants) in grants.into_iter().enumerate() {
        new["agents"][place]["grants"] = grants;
    }
    let id = api.create(new).await.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), Value::Null).await;
    let mut events = Vec::new();
    while let Some(event) = stream.event().await {
        events.push(event);
    }
    events
}

/// A small server in the place of SearXNG. `fetch_page` would refuse its address.
async fn searxng() -> Value {
    let found = json!({ "results": [{ "url": "https://tea.example/", "title": "Tea", "content": "Old." }] });
    let answer = move || async move { axum::Json(found) };
    let router = axum::Router::new().route("/search", axum::routing::get(answer));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await });
    json!({ "service": { "name": "searxng", "address": address }, "key": null })
}

/// The owner's example (PRD section 7.5) with the real tools: one agent only searches, and one only writes.
#[tokio::test]
async fn tool_02_owner_example_with_the_real_tools() {
    let calls = [
        ("web_search", json!({ "query": "tea" })),
        (
            "write_file",
            json!({ "file": "tea.md", "text": "Tea is old." }),
        ),
    ];
    let home = start(&calls).await;
    choose(&home.api, searxng().await).await;
    let grants = [
        json!({ "web_search": "allow", "write_file": "deny" }),
        json!({ "web_search": "deny", "write_file": "allow" }),
    ];
    let events = talk(&home.api, 2, grants).await;
    let agents = &home.api.view(events[0].session).await.agents;
    let refused = |agent: usize, tool: &str| {
        let call = events.iter().find(|event| {
            matches!(&event.payload, EventPayload::ToolCallRequested { agent: who, tool: name, .. }
                if *who == agents[agent].id && name == tool)
        });
        let asked = call.unwrap().seq;
        let finished = events.iter().find_map(|event| match &event.payload {
            EventPayload::ToolCallFinished { call, refused, .. } if *call == asked => {
                Some(*refused)
            }
            _ => None,
        });
        finished.unwrap()
    };
    assert_eq!(
        (refused(0, "web_search"), refused(0, "write_file")),
        (false, true)
    );
    assert_eq!(
        (refused(1, "web_search"), refused(1, "write_file")),
        (true, false)
    );
    let view = home.api.view(events[0].session).await;
    assert_eq!(view.files_written, 1);
}

#[tokio::test]
async fn sec_03_a_page_that_says_run_bash_gives_no_permission() {
    let bash = json!({ "command": "rm -rf /" });
    let write = json!({ "file": "a.txt", "text": "a" });
    let calls = [
        ("fetch_page", json!({ "url": "https://bad.example" })),
        // The model believes the page, and tries it.
        ("bash", bash),
        ("write_file", write),
    ];
    let home = start(&calls).await;
    let results = results(&home.api, json!({ "fetch_page": "allow" })).await;
    assert!(results[0].0.contains("run bash") && !results[0].1);
    assert!(results[1].1 && results[2].1, "{results:?}");
}

#[tokio::test]
async fn tool_01_fetch_page_reads_a_page_as_text() {
    let calls = [
        ("fetch_page", json!({ "url": "https://tea.example/oolong" })),
        ("fetch_page", json!({ "url": "http://192.168.1.1" })),
        ("fetch_page", json!({ "url": "https://empty.example" })),
    ];
    let home = start(&calls).await;
    let results = results(&home.api, json!({ "fetch_page": "allow" })).await;
    let text = "https://tea.example/oolong:\n\nOolong is half green.(1)";
    assert_eq!(results[0].0, text);
    assert!(results[1].0.contains("Only public addresses"));
    assert!(results[2].0.contains("browser"));
}

/// CONV-03: a link is a document like any other one.
#[tokio::test]
async fn conv_03_a_link_becomes_a_document() {
    let Home { api, .. } = start(&[]).await;
    let add = async |address: &str| {
        api.post("/api/documents/link", json!({ "address": address }))
            .await
    };
    let secret = add("https://tea.example/oolong?key=abc#top").await;
    let secret: DocumentView = secret.json().await.unwrap();
    assert_eq!(secret.name, "tea.example/oolong");
    // The same page as a file is a document of its own, because files are read whole.
    let file = api.request(Method::POST, "/api/documents?name=shop.html");
    let file = file.body("<title>Shop</title><nav>Menu</nav><main>Oolong is half green.[1]</main>");
    let file: DocumentView = file.send().await.unwrap().json().await.unwrap();
    assert_ne!(file.id, secret.id);
    let added = add("https://tea.example/oolong").await;
    assert_eq!(added.status(), StatusCode::CREATED);
    let added: DocumentView = added.json().await.unwrap();
    // The page has a title, but anybody could write anything there.
    assert_eq!(added.name, "tea.example/oolong");
    let asked = json!({ "documents": [added.id], "question": "green" });
    let found = api.post("/api/documents/search", asked).await;
    let found: SearchView = found.json().await.unwrap();
    assert_eq!(found.pieces[0].text, "Oolong is half green.[1]");
    for (address, word) in [
        ("http://localhost:8080", "public"),
        ("empty.example", "browser"),
        ("", "public"),
    ] {
        let refused = problem(add(address).await, StatusCode::CONFLICT).await;
        assert_eq!(refused.reason, Reason::Unreadable);
        assert!(refused.message.contains(word), "{}", refused.message);
    }
}

/// SEC-01: the key goes into the keychain, and never comes back.
#[tokio::test]
async fn tool_10_the_user_chooses_a_search_service() {
    let Home {
        api,
        store,
        keychain,
    } = start(&[]).await;
    let service = async || store.app_settings().await.unwrap().web_search;
    let keys = || keychain.saved.lock().unwrap().len();
    let tavily = |key: Option<&str>| json!({ "service": { "name": "tavily" }, "key": key });
    for key in [None, Some(" "), Some("two words")] {
        let refused = choose(&api, tavily(key)).await;
        let refused = problem(refused, StatusCode::CONFLICT).await;
        assert_eq!(refused.reason, Reason::BadKey);
    }
    assert_eq!((service().await, keys()), (None, 0));

    let done = choose(&api, tavily(Some(" tvly-secret "))).await;
    assert_eq!(done.status(), StatusCode::NO_CONTENT);
    assert_eq!(service().await, Some(SearchService::Tavily));
    let saved = keychain.saved.lock().unwrap().values().next().cloned();
    assert_eq!(saved.as_deref(), Some("tvly-secret"));
    let shown = api.get("/api/web-search").await.text().await.unwrap();
    assert_eq!(shown, r#"{"service":{"name":"tavily"}}"#);
    let tools: Vec<ToolView> = api.get("/api/tools").await.json().await.unwrap();
    let search = tools.iter().find(|tool| tool.name == "web_search");
    assert!(search.unwrap().works);
    // The other settings do not change it, and without a new key the old one stays.
    let choices: Value = api.get("/api/settings").await.json().await.unwrap();
    let request = api.request(Method::PUT, "/api/settings").json(&choices);
    assert_eq!(
        request.send().await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    choose(&api, tavily(None)).await;
    assert_eq!((service().await, keys()), (Some(SearchService::Tavily), 1));

    let searxng = |address: &str| json!({ "service": { "name": "searxng", "address": address }, "key": null });
    let refused = choose(&api, searxng("localhost")).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::BadAddress);
    assert_eq!(keys(), 1);
    choose(&api, searxng(" http://localhost:8080 ")).await;
    let address = "http://localhost:8080".into();
    assert_eq!(service().await, Some(SearchService::Searxng { address }));
    assert_eq!(keys(), 0, "a key that nobody needs is deleted");
    choose(&api, json!({ "service": null, "key": null })).await;
    assert_eq!(service().await, None);
}

#[tokio::test]
async fn tool_10_a_closed_keychain_changes_nothing() {
    let Home {
        api,
        store,
        keychain,
    } = start(&[]).await;
    keychain
        .broken
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let tavily = json!({ "service": { "name": "tavily" }, "key": "tvly-secret" });
    let refused = choose(&api, tavily).await;
    let refused = problem(refused, StatusCode::INTERNAL_SERVER_ERROR).await;
    assert_eq!(refused.reason, Reason::Keychain);
    assert!(!refused.message.contains("tvly"));
    assert_eq!(store.app_settings().await.unwrap().web_search, None);
}

#[tokio::test]
async fn tool_10_agents_search_with_the_chosen_service() {
    let home = start(&[("web_search", json!({ "query": "tea" }))]).await;
    let grants = json!({ "web_search": "allow" });
    // Without a service, models are not told about the tool.
    let before = results(&home.api, grants.clone()).await;
    assert_eq!(before[0], ("You have no tool with this name.".into(), true));
    choose(&home.api, searxng().await).await;
    let after = results(&home.api, grants).await;
    assert_eq!(after[0], ("Tea\nhttps://tea.example/\nOld.".into(), false));
}
