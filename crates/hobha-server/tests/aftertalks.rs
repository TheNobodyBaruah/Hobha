//! After-talks through the local API (PRD section 7.10).

mod common;

use std::env;
use std::sync::Arc;

use common::*;
use hobha_domain::*;
use hobha_server::*;
use hobha_store::EventStore;
use hobha_testkit::MemoryStore;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

/// Sam has fired at Tom, and then Riya said something.
async fn over(api: &Api, store: &MemoryStore) -> SessionView {
    let new = api.create(new_session(&["Sam", "Riya", "Tom"])).await;
    let [sam, riya, tom] = [0, 1, 2].map(|n| new.agents[n].id);
    let reason = EndReason::UserStopped;
    let mut events = store.events(new.id).await.unwrap();
    for payload in [
        EventPayload::SessionStarted {},
        EventPayload::ShotFired {
            shooter: Author::Agent(sam),
            target: tom,
            reason: "Too loud.".into(),
        },
        EventPayload::MessageCommitted {
            author: Author::Agent(riya),
            text: "Poor Tom.".into(),
            to: None,
            replying_to: None,
            spoken_ms: 0,
            cut_off: false,
            sources: Vec::new(),
        },
        EventPayload::SessionEnding { reason },
        EventPayload::SessionEnded {},
    ] {
        let last = events.last().unwrap();
        events.push(Event {
            seq: last.seq.next(),
            payload,
            ..last.clone()
        });
    }
    store.append(&events[1..]).await.unwrap();
    api.view(new.id).await
}

async fn open(api: &Api, of: SessionId, agent: AgentId, status: StatusCode) -> SessionView {
    let response = api
        .post(&path(of, "/aftertalks"), json!({ "agent": agent }))
        .await;
    assert_eq!(response.status(), status);
    response.json().await.unwrap()
}

async fn says_until_answered(api: &Api, id: SessionId, text: &str) {
    let last = api.view(id).await.last_seq.0;
    let mut stream = api.watch(id, last).await;
    api.done(&path(id, "/messages"), json!({ "text": text, "to": null }))
        .await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::MessageCommitted { author: Author::Agent(_), .. })))
        .await;
}

async fn delete(api: &Api, id: SessionId) -> StatusCode {
    let request = api.request(Method::DELETE, &path(id, ""));
    request.send().await.unwrap().status()
}

#[tokio::test]
async fn aft_01_an_aftertalk_opens_with_any_agent() {
    let (api, store) = Api::new(says("Hm.")).await;
    let old = over(&api, &store).await;
    let knows = [Knows::Everything, Knows::Everything, Knows::UntilRemoved];
    for (agent, knows) in old.agents.iter().zip(knows) {
        let talk = open(&api, old.id, agent.id, StatusCode::CREATED).await;
        assert_eq!(
            (talk.kind, talk.status),
            (SessionKind::Aftertalk, SessionStatus::Draft)
        );
        assert_eq!((&talk.topic, talk.agents.len()), (&old.topic, 1));
        assert_eq!(
            (&talk.agents[0].name, talk.agents[0].state),
            (&agent.name, AgentState::Active)
        );
        let about = AftertalkView {
            parent: old.id,
            agent: agent.id,
            knows,
            other_model: false,
        };
        assert_eq!(talk.aftertalk, Some(about));
        // Pressing the button again goes on with the same one.
        assert_eq!(open(&api, old.id, agent.id, StatusCode::OK).await, talk);
    }
    assert_eq!(old.aftertalk, None);
    // They are not conversations of their own.
    assert_eq!(api.library("").await.conversations.len(), 1);
}

#[tokio::test]
async fn aft_01_two_presses_at_once_open_one_aftertalk() {
    let store = Arc::new(SlowStore::default());
    let api = Api::on(store.clone(), says("Hm.")).await;
    let old = over(&api, &store.0).await;
    let body = json!({ "agent": old.agents[0].id });
    let address = path(old.id, "/aftertalks");
    let (one, two) = tokio::join!(api.post(&address, body.clone()), api.post(&address, body));
    let (one, two): (SessionView, SessionView) =
        (one.json().await.unwrap(), two.json().await.unwrap());
    assert_eq!(one.id, two.id);
    assert_eq!(store.aftertalks(old.id).await.unwrap().len(), 1);
}

#[tokio::test]
async fn aft_01_refusals_say_why() {
    let (api, store) = Api::new(says("Hm.")).await;
    let old = over(&api, &store).await;
    let draft = api.create(new_session(&["Sam", "Riya"])).await;
    let refused = async |of: SessionId, agent: AgentId| {
        let response = api
            .post(&path(of, "/aftertalks"), json!({ "agent": agent }))
            .await;
        problem(response, StatusCode::CONFLICT).await.reason
    };
    assert_eq!(refused(draft.id, draft.agents[0].id).await, Reason::NotOver);
    assert_eq!(
        refused(old.id, draft.agents[0].id).await,
        Reason::UnknownAgent
    );
    let talk = open(&api, old.id, old.agents[0].id, StatusCode::CREATED).await;
    assert_eq!(
        refused(talk.id, talk.agents[0].id).await,
        Reason::NotInAftertalk
    );

    let response = api.post(&path(talk.id, "/read-on"), Value::Null).await;
    let nothing = problem(response, StatusCode::CONFLICT).await.reason;
    assert_eq!(nothing, Reason::NothingToTell);
    let limit = json!({ "name": "turn_limit", "value": 3 });
    let change = api.request(Method::PATCH, &path(talk.id, "/settings"));
    let response = change.json(&limit).send().await.unwrap();
    assert_eq!(
        problem(response, StatusCode::CONFLICT).await.reason,
        Reason::NotInAftertalk
    );
}

#[tokio::test]
async fn aft_06_the_view_says_what_the_agent_knows() {
    let (api, store) = Api::new(says("Hm.")).await;
    let old = over(&api, &store).await;
    let talk = open(&api, old.id, old.agents[2].id, StatusCode::CREATED).await;
    says_until_answered(&api, talk.id, "So?").await;
    api.done(&path(talk.id, "/read-on"), Value::Null).await;
    let now = api.view(talk.id).await.aftertalk.unwrap();
    assert_eq!(now.knows, Knows::TheRestToo);
}

#[tokio::test]
async fn aft_05_stop_answers_at_once_and_ends_nothing() {
    let (api, store) = Api::new(hangs("Well")).await;
    let old = over(&api, &store).await;
    let talk = open(&api, old.id, old.agents[0].id, StatusCode::CREATED).await;
    let mut stream = api.watch(talk.id, 0).await;
    api.done(
        &path(talk.id, "/messages"),
        json!({ "text": "So?", "to": null }),
    )
    .await;
    stream
        .wait_for(|update| matches!(update, Update::Text { .. }))
        .await;
    api.done(&path(talk.id, "/stop"), Value::Null).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::MessageCommitted { cut_off: true, .. })))
        .await;
    assert_eq!(api.view(talk.id).await.status, SessionStatus::Running);
}

/// Also one that waits for the user. Its files go with it, and those of the conversation as well.
#[tokio::test]
async fn hist_08_deleting_a_conversation_takes_its_aftertalks() {
    let home = env::temp_dir().join(format!("hobha-aftertalks-{}", uuid::Uuid::new_v4()));
    let store = Arc::new(MemoryStore::default());
    let mocks = Arc::new(Mocks {
        reply: says("Hm."),
        times: 9,
    });
    let api = Api::start(Options {
        workspaces: home.clone(),
        ..options(store.clone(), mocks)
    })
    .await;
    let old = over(&api, &store).await;
    let mut talks = Vec::new();
    for agent in &old.agents[..2] {
        let talk = open(&api, old.id, agent.id, StatusCode::CREATED).await;
        says_until_answered(&api, talk.id, "So?").await;
        assert_eq!(api.view(talk.id).await.status, SessionStatus::Running);
        talks.push(talk.id);
    }
    for id in [old.id, talks[0], talks[1]] {
        let folder = home.join(id.0.to_string());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), "a").unwrap();
    }
    // One alone.
    let mut stream = api.watch(talks[1], 0).await;
    assert_eq!(delete(&api, talks[1]).await, StatusCode::NO_CONTENT);
    while stream.next().await.is_some() {}
    assert_eq!(api.view(old.id).await.id, old.id);
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 2);
    // And the rest with the conversation.
    let mut stream = api.watch(talks[0], 0).await;
    assert_eq!(delete(&api, old.id).await, StatusCode::NO_CONTENT);
    while stream.next().await.is_some() {}
    for id in [old.id, talks[0]] {
        let gone = problem(api.get(&path(id, "")).await, StatusCode::NOT_FOUND).await;
        assert_eq!(gone.reason, Reason::NotFound);
    }
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
    std::fs::remove_dir(home).unwrap();
}

#[tokio::test]
async fn aft_05_closing_hobha_pauses_an_aftertalk_and_a_message_goes_on() {
    let store = Arc::new(MemoryStore::default());
    let api = Api::on(store.clone(), says("Hm.")).await;
    let old = over(&api, &store).await;
    let talk = open(&api, old.id, old.agents[2].id, StatusCode::CREATED).await;
    says_until_answered(&api, talk.id, "One").await;
    api.server.shutdown().await;

    let api = Api::on(store.clone(), says("Hm.")).await;
    assert_eq!(api.view(talk.id).await.status, SessionStatus::Paused);
    let again = open(&api, old.id, old.agents[2].id, StatusCode::OK).await;
    assert_eq!(again.id, talk.id);
    says_until_answered(&api, talk.id, "Two").await;
    assert_eq!(api.view(talk.id).await.turns, 2);
}

#[tokio::test]
async fn aft_05_hist_02_the_library_lists_and_finds_private_talks() {
    let home = env::temp_dir().join(format!("hobha-listed-{}", uuid::Uuid::new_v4()));
    let store = Arc::new(MemoryStore::default());
    let mocks = Arc::new(Mocks {
        reply: says("Pancakes, honestly."),
        times: 9,
    });
    let api = Api::start(Options {
        workspaces: home.clone(),
        ..options(store.clone(), mocks)
    })
    .await;
    let old = over(&api, &store).await;
    let [sam, riya] = [0, 1].map(|n| old.agents[n].id);
    let talk = open(&api, old.id, riya, StatusCode::CREATED).await;
    open(&api, old.id, sam, StatusCode::CREATED).await;
    says_until_answered(&api, talk.id, "What do you eat?").await;
    std::fs::create_dir_all(home.join(talk.id.0.to_string())).unwrap();
    std::fs::write(home.join(talk.id.0.to_string()).join("a.txt"), "a").unwrap();

    let page = api.library("").await;
    let listed = &page.conversations[0].private_talks;
    // Nobody has said anything to Sam yet.
    assert_eq!((page.conversations.len(), listed.len()), (1, 1));
    let entry = &listed[0];
    assert_eq!((entry.id, entry.agent), (talk.id, riya));
    assert_eq!((entry.messages, entry.files_written), (2, 1));
    assert_eq!(entry.message, None);

    let page = api.library("?query=pancakes").await;
    let entry = &page.conversations[0];
    assert_eq!((entry.session.id, &entry.message), (old.id, &None));
    let hit = entry.private_talks[0].message.as_ref().unwrap();
    assert_eq!(hit.text, "Pancakes, honestly.");
    assert_eq!(hit.author, Author::Agent(talk.agents[0].id));
    assert_eq!(api.library("?query=waffles").await.conversations.len(), 0);

    // The export of the conversation leaves the talk out, and the talk has a file of its own (HIST-07).
    let whole = api.server.export(old.id).await.unwrap();
    assert!(!whole.json.contains("honestly") && !whole.json.contains("What do you eat"));
    let own = api.server.export(talk.id).await.unwrap();
    assert!(own.json.contains("honestly") && !own.json.contains("Poor Tom"));
    let name = &own.file_name;
    assert!(name.starts_with("Private talk with Riya, Tea 20"), "{name}");

    assert_eq!(delete(&api, talk.id).await, StatusCode::NO_CONTENT);
    assert_eq!(api.library("").await.conversations[0].private_talks, []);
    let again = open(&api, old.id, riya, StatusCode::CREATED).await;
    assert_ne!(again.id, talk.id);
    std::fs::remove_dir_all(home).unwrap();
}

#[tokio::test]
async fn aft_07_the_view_says_that_another_model_answers() {
    let (api, store) = Api::new(says("Hm.")).await;
    let old = over(&api, &store).await;
    let talk = open(&api, old.id, old.agents[0].id, StatusCode::CREATED).await;
    let choose = async |id: SessionId, model: &str| {
        let chosen = json!({ "provider": uuid::Uuid::from_u128(7), "model": model });
        let request = api.request(Method::PUT, &path(id, "/model"));
        request.json(&chosen).send().await.unwrap()
    };
    let refused = choose(talk.id, " ").await;
    assert!(refused.status().is_client_error());
    assert!(!api.view(talk.id).await.aftertalk.unwrap().other_model);

    assert_eq!(
        choose(talk.id, "other/model").await.status(),
        StatusCode::NO_CONTENT
    );
    let now = api.view(talk.id).await;
    assert!(now.aftertalk.unwrap().other_model);
    assert_eq!(now.agents[0].model, "other/model");
    assert_eq!(now.agents[0].provider, Some(uuid::Uuid::from_u128(7)));
    // The conversation keeps its model.
    assert_eq!(api.view(old.id).await, old);
    let refused = problem(choose(old.id, "other/model").await, StatusCode::CONFLICT).await;
    assert!([Reason::Over, Reason::NotInAftertalk].contains(&refused.reason));
}

/// Otherwise the user would get to see one that is gone a moment later.
#[tokio::test]
async fn aft_05_hist_08_an_aftertalk_that_is_being_deleted_is_not_opened_again() {
    let store = Arc::new(SlowStore::default());
    let api = Api::on(store.clone(), says("Hm.")).await;
    let old = over(&api, &store.0).await;
    let riya = old.agents[1].id;
    let talk = open(&api, old.id, riya, StatusCode::CREATED).await;
    let (deleted, again) = tokio::join!(delete(&api, talk.id), async {
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        open(&api, old.id, riya, StatusCode::CREATED).await
    });
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_ne!(again.id, talk.id);
    assert_eq!(api.view(again.id).await.id, again.id);
}

/// HIST-07: the file names each service that has answered, and not only the last one.
#[tokio::test]
async fn aft_07_the_export_names_every_service_that_answered() {
    let store = Arc::new(MemoryStore::default());
    let mocks = Arc::new(Mocks {
        reply: says("Hm."),
        times: 9,
    });
    let api = Api::start(Options {
        saved: store.clone(),
        ..options(store.clone(), mocks)
    })
    .await;
    let old = over(&api, &store).await;
    let talk = open(&api, old.id, old.agents[0].id, StatusCode::CREATED).await;
    for label in ["First", "Second", "Never used"] {
        let service = json!({ "kind": "ollama", "label": label, "address": null, "key": null });
        let saved = api.post("/api/providers", service).await;
        let saved: ProviderView = saved.json().await.unwrap();
        if label != "Never used" {
            let chosen = json!({ "provider": saved.id, "model": "small" });
            let request = api.request(Method::PUT, &path(talk.id, "/model"));
            let answer = request.json(&chosen).send().await.unwrap();
            assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        }
    }
    let file: Value =
        serde_json::from_str(&api.server.export(talk.id).await.unwrap().json).unwrap();
    let names = file["services"].as_array().unwrap().iter();
    let names: Vec<&str> = names.map(|one| one["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["First", "Second"]);
}
