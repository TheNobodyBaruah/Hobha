//! Grants and approvals through the local API, and `read_document` with real files (PRD section 7.5).

mod common;

use std::sync::Arc;

use common::*;
use hobha_domain::*;
use hobha_llm::{ChatProvider, ToolCall};
use hobha_orchestrator::{Connect, Providers};
use hobha_server::*;
use hobha_store::NewSession;
use hobha_testkit::{MemoryStore, MockProvider, MockReply};
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

/// The first agent has this model, and the others say something at once.
struct First(MockProvider);

#[async_trait::async_trait]
impl Connect for First {
    async fn connect(&self, setup: &NewSession) -> Providers {
        let mut providers = Providers::new();
        for (seat, agent) in setup.agents.iter().enumerate() {
            let mock = if seat == 0 {
                self.0.clone()
            } else {
                MockProvider::default()
            };
            providers.insert(agent.id, Arc::new(mock));
        }
        providers
    }

    async fn provider(&self, _: Uuid) -> Option<Arc<dyn ChatProvider>> {
        None
    }
}

fn reads(input: Value) -> MockReply {
    asks_for("read_document", input)
}

fn asks_for(tool: &str, input: Value) -> MockReply {
    MockReply {
        calls: vec![ToolCall {
            id: "call-1".into(),
            name: tool.into(),
            input,
        }],
        ..MockReply::default()
    }
}

async fn start(script: Vec<MockReply>) -> (Api, MockProvider) {
    let store = Arc::new(MemoryStore::default());
    let mock = MockProvider::new(script);
    let options = Options {
        documents: store.clone(),
        ..options(store, Arc::new(First(mock.clone())))
    };
    (Api::start(options).await, mock)
}

async fn add_file(api: &Api, name: &str, content: &str) -> Uuid {
    let request = api.request(Method::POST, "/api/documents");
    let request = request.query(&[("name", name)]).body(content.to_owned());
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    response.json::<DocumentView>().await.unwrap().id
}

/// Only one turn, in which the first agent has this grant for `read_document`.
fn conversation(files: &[Uuid], mode: Option<&str>) -> Value {
    let mut new = new_session(&["Sam", "Riya"]);
    new["documents"] = json!(files);
    new["settings"]["turn_limit"] = json!(1);
    if let Some(mode) = mode {
        new["agents"][0]["grants"] = json!({ "read_document": mode });
    }
    new
}

async fn put(api: &Api, path: &str, body: Value) -> Response {
    let request = api.request(Method::PUT, path).json(&body);
    request.send().await.unwrap()
}

/// What the agent got from its tools in this conversation, which has to end by itself.
async fn outputs(api: &Api, new: Value) -> Vec<(String, Vec<u32>)> {
    let id = api.create(new).await.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), Value::Null).await;
    let mut outputs = Vec::new();
    while let Some(event) = stream.event().await {
        if let EventPayload::ToolCallFinished {
            output, sources, ..
        } = event.payload
        {
            let numbers = sources.iter().map(|source| source.number);
            outputs.push((output, numbers.collect()));
        }
    }
    outputs
}

#[tokio::test]
async fn tool_02_the_user_is_asked_and_answers_through_the_api() {
    let script = vec![
        reads(json!({ "search": "oolong" })),
        MockReply::says("Oolong is half green [1]."),
    ];
    let (api, mock) = start(script).await;
    let file = add_file(&api, "tea.txt", "Oolong is a tea between green and black.").await;
    let session = api.create(conversation(&[file], Some("ask"))).await;
    let id = session.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), Value::Null).await;
    let asked = stream
        .wait_for(|update| {
            matches!(update, Update::Event { event }
                if matches!(event.payload, EventPayload::ToolApprovalAsked { .. }))
        })
        .await;
    let Update::Event { event } = asked else {
        unreachable!()
    };
    let EventPayload::ToolApprovalAsked { call, .. } = event.payload else {
        unreachable!()
    };
    let address = path(id, &format!("/approvals/{}", call.0));
    api.done(&address, json!({ "allow": true })).await;
    let refused = api.post(&address, json!({ "allow": true })).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert!(matches!(refused.reason, Reason::NotAsked | Reason::Over));

    let mut sources = Vec::new();
    while let Some(event) = stream.event().await {
        if let EventPayload::MessageCommitted { sources: named, .. } = event.payload {
            sources = named;
        }
    }
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].name, "tea.txt");
    let requests = format!("{:?}", mock.requests()[1]);
    assert!(requests.contains("> Oolong is a tea between green and black."));
}

#[tokio::test]
async fn tool_01_read_document_reads_and_searches_only_these_files() {
    let script = vec![
        reads(json!({ "file": "tea.txt" })),
        reads(json!({ "file": "tea.txt", "page": 2 })),
        reads(json!({ "search": "oolong" })),
        reads(json!({ "file": "secret.txt" })),
        reads(json!({ "file": "../../etc/passwd" })),
        reads(json!({})),
    ];
    let (api, _) = start(script).await;
    let tea = add_file(&api, "tea.txt", "Oolong is a tea.").await;
    let milk = add_file(&api, "milk.txt", "Milk is white.").await;
    add_file(&api, "secret.txt", "Oolong is a SECRET.").await;
    let got = outputs(&api, conversation(&[milk, tea], Some("allow"))).await;
    let texts: Vec<&str> = got.iter().map(|(text, _)| text.as_str()).collect();
    let list = r#"The user's files are: "milk.txt", no pages; "tea.txt", no pages."#;
    let all_of_it =
        "\"tea.txt\" has no pages. This is its text:\n\n[2] \"tea.txt\":\nOolong is a tea.";
    let nothing = format!("There is no such file. {list}");
    assert_eq!(
        texts,
        [
            all_of_it,
            all_of_it,
            "[2] \"tea.txt\":\nOolong is a tea.",
            &nothing,
            &nothing,
            list,
        ]
    );
    let numbers: Vec<&[u32]> = got.iter().map(|(_, numbers)| numbers.as_slice()).collect();
    assert_eq!(numbers, [&[2][..], &[2], &[2], &[], &[], &[]]);
}

/// Without files there is nothing to read, so the model is not told about the tool.
#[tokio::test]
async fn tool_01_read_document_needs_files() {
    let (api, mock) = start(Vec::new()).await;
    outputs(&api, conversation(&[], Some("allow"))).await;
    assert!(mock.requests()[0].tools.is_empty());
}

/// SEC-03: a request made by hand gives no permission, and none of them runs a tool.
#[tokio::test]
async fn sec_03_hand_made_requests_give_no_permission() {
    let script = vec![reads(json!({})), MockReply::says("No.")];
    let (api, mock) = start(script).await;
    let mut new = conversation(&[], None);
    new["agents"][0]["grants"] = json!({ "no_such_tool": "allow" });
    let refused = problem(api.post("/api/sessions", new).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::UnknownTool);
    let mut new = conversation(&[], None);
    new["agents"][0]["grants"] = json!({ "read_document": "always" });
    problem(
        api.post("/api/sessions", new).await,
        StatusCode::BAD_REQUEST,
    )
    .await;

    let file = add_file(&api, "tea.txt", "Tea.").await;
    let session = api.create(conversation(&[file], None)).await;
    let (id, sam) = (session.id, session.agents[0].id);
    let grants = path(id, "/grants");
    let forged = json!({ "agent": sam, "tool": "no_such_tool", "mode": "allow" });
    let refused = problem(put(&api, &grants, forged).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::UnknownTool);
    let nobody = json!({ "agent": Uuid::new_v4(), "tool": "read_document", "mode": "allow" });
    let refused = problem(put(&api, &grants, nobody).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::UnknownAgent);
    for call in ["0", "1", "18446744073709551615"] {
        let address = path(id, &format!("/approvals/{call}"));
        let refused = api.post(&address, json!({ "allow": true })).await;
        let refused = problem(refused, StatusCode::CONFLICT).await;
        assert_eq!(refused.reason, Reason::NotAsked);
    }
    for (address, body) in [
        ("/approvals/first", json!({ "allow": true })),
        ("/approvals/1", json!({ "allow": true, "always": true })),
        ("/approvals/1", json!({})),
    ] {
        let refused = api.post(&path(id, address), body).await;
        problem(refused, StatusCode::BAD_REQUEST).await;
    }
    // No address runs a tool.
    for address in ["/api/tools", "/api/tools/read_document"] {
        problem(api.post(address, json!({})).await, StatusCode::NOT_FOUND).await;
    }

    // It was never granted, so the model is not told about it, and is refused when it asks all the same.
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), Value::Null).await;
    let (mut refused, mut failed) = (0, false);
    while let Some(event) = stream.event().await {
        if let EventPayload::ToolCallFinished {
            refused: true,
            output,
            ..
        } = &event.payload
        {
            assert!(!output.contains("tea.txt"));
            refused += 1;
        }
        failed |= matches!(&event.payload,
            EventPayload::TurnCancelled { reason: Some(CancelReason::Failed(why)), .. }
                if why == "the model asked for a tool instead of answering");
    }
    assert!(failed);
    assert_eq!(refused, 1);
    assert!(mock.requests()[0].tools.is_empty());
}

#[tokio::test]
async fn tool_02_the_view_has_the_grants_as_they_are_now() {
    let (api, _) = start(Vec::new()).await;
    let tools: Vec<ToolView> = api.get("/api/tools").await.json().await.unwrap();
    let known: Vec<_> = tools
        .iter()
        .map(|tool| (tool.name.as_str(), tool.dangerous, tool.usual, tool.works))
        .collect();
    assert_eq!(
        known,
        [
            ("read_document", false, GrantMode::Allow, true),
            ("recall", false, GrantMode::Allow, true),
            ("web_search", false, GrantMode::Ask, false), // there is no service yet
            ("fetch_page", false, GrantMode::Ask, true),
            ("write_file", true, GrantMode::Deny, true),
            ("bash", true, GrantMode::Deny, false), // there is no Docker in this test
        ]
    );
    let session = api.create(conversation(&[], Some("ask"))).await;
    let grants = |mode| Grants::from([("read_document".to_owned(), mode)]);
    assert_eq!(session.agents[0].grants, grants(GrantMode::Ask));
    assert_eq!(session.agents[1].grants, Grants::new());
    let new = json!({ "agent": session.agents[1].id, "tool": "read_document", "mode": "deny" });
    let changed = put(&api, &path(session.id, "/grants"), new).await;
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    let session = api.view(session.id).await;
    assert_eq!(session.agents[0].grants, grants(GrantMode::Ask));
    assert_eq!(session.agents[1].grants, grants(GrantMode::Deny));
}

#[tokio::test]
async fn tool_02_a_saved_agent_keeps_its_grants() {
    let (api, _) = start(Vec::new()).await;
    let agent = |tool: &str| {
        json!({ "name": "Sam", "avatar": Avatar::ALL[0], "system_prompt": "", "provider": null,
            "model": "mock", "thinking": "default", "reads_at_most": null, "grants": { tool: "ask" } })
    };
    let saved = api.post("/api/agents", agent("read_document")).await;
    assert_eq!(saved.status(), StatusCode::CREATED);
    for (tool, reason) in [
        ("no_such_tool", Reason::UnknownTool),
        ("bash", Reason::DangerousTool),
        ("write_file", Reason::DangerousTool),
    ] {
        let refused = api.post("/api/agents", agent(tool)).await;
        let refused = problem(refused, StatusCode::CONFLICT).await;
        assert_eq!(refused.reason, reason, "{tool}");
    }
    let agents: Value = api.get("/api/agents").await.json().await.unwrap();
    assert_eq!(agents[0]["grants"], json!({ "read_document": "ask" }));
}

/// TOOL-05: one agent writes, and the next one can read it. Before that there was nothing to read.
#[tokio::test]
async fn tool_05_an_agent_writes_a_file_and_reads_it_again() {
    let script = vec![
        asks_for(
            "write_file",
            json!({ "file": "../plan.md", "text": "Bad." }),
        ),
        asks_for(
            "write_file",
            json!({ "file": "plan.md", "text": "Buy tea." }),
        ),
        MockReply::says("It is written."),
        MockReply::says("Riya, look at it."),
        reads(json!({ "file": "plan.md" })),
        MockReply::says("Good."),
    ];
    let (api, mock) = start(script).await;
    let mut new = conversation(&[], Some("allow"));
    new["agents"][0]["grants"]["write_file"] = json!("allow");
    new["settings"]["turn_limit"] = json!(5);
    let session = api.create(new).await;
    assert_eq!(session.files_written, 0);
    let id = session.id;
    assert!(api.server.folder(id).await.is_none());
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), Value::Null).await;
    let mut results = Vec::new();
    while let Some(event) = stream.event().await {
        if let EventPayload::ToolCallFinished { output, failed, .. } = event.payload {
            results.push((output, failed));
        }
    }
    assert!(results[0].1, "{results:?}");
    assert_eq!(results[1], ("Saved as \"plan.md\".".into(), false));
    assert_eq!(
        results[2].0,
        "\"plan.md\", written by an agent:\n\nBuy tea."
    );
    let tools = |request: usize| {
        let tools = mock.requests()[request].tools.clone();
        tools.into_iter().map(|tool| tool.name).collect::<Vec<_>>()
    };
    assert_eq!(tools(0), ["write_file"]);
    assert_eq!(tools(3), ["read_document", "write_file"]);

    // HIST-08: the view says how many files go away with the conversation.
    assert_eq!(api.view(id).await.files_written, 1);
    let folder = api.server.folder(id).await.unwrap();
    assert!(folder.join("plan.md").exists());
    let deleted = api.request(Method::DELETE, &path(id, "")).send().await;
    assert_eq!(deleted.unwrap().status(), StatusCode::NO_CONTENT);
    assert!(!folder.exists());
}

/// TOOL-03: nobody can write until the user turns it on, in each conversation anew.
#[tokio::test]
async fn tool_03_writing_is_denied_until_the_user_allows_it() {
    let script = vec![
        asks_for("write_file", json!({ "file": "a.txt", "text": "a" })),
        MockReply::says("I may not."),
    ];
    let (api, mock) = start(script).await;
    let session = api.create(conversation(&[], None)).await;
    let mut stream = api.watch(session.id, 0).await;
    api.done(&path(session.id, "/start"), Value::Null).await;
    while stream.event().await.is_some() {}
    assert!(mock.requests()[0].tools.is_empty());
    assert_eq!(api.view(session.id).await.files_written, 0);

    let tools: Vec<ToolView> = api.get("/api/tools").await.json().await.unwrap();
    let write = tools.iter().find(|tool| tool.name == "write_file").unwrap();
    assert!(write.dangerous);
    assert_eq!(write.usual, GrantMode::Deny);
}
