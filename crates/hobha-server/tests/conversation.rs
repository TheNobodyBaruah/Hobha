//! A conversation controlled through the API (PRD section 10).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use futures::future::join_all;
use hobha_domain::*;
use hobha_llm::{ProviderError, ToolCall};
use hobha_media::{Loudness, Scene, Shooter, side_of, user_side};
use hobha_server::*;
use hobha_store::{EventStore, PgStore};
use hobha_testkit::{MemoryStore, MockReply, TestClock, with_database};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

#[tokio::test]
async fn u4_the_user_joins_a_conversation_and_stops_it() {
    let (api, _) = Api::new(says("Tea is best.")).await;
    let new = api.create(new_session(&["Sam", "Riya", "Tom"])).await;
    assert_eq!(new.status, SessionStatus::Draft);
    let names: Vec<&str> = new.agents.iter().map(|agent| &*agent.name).collect();
    assert_eq!(names, ["Sam", "Riya", "Tom"]);
    let tom = new.agents[2].id;

    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    let why = json!({ "text": "Tom, why?", "to": tom });
    api.done(&path(new.id, "/messages"), why).await;
    let mut text = String::new();
    loop {
        match stream.next().await.unwrap() {
            Update::Text {
                agent, text: more, ..
            } if agent == tom => text += &more,
            Update::Event { event } => match event.payload {
                EventPayload::MessageCommitted {
                    author: Author::Agent(agent),
                    text: whole,
                    ..
                } if agent == tom => {
                    assert_eq!(text, whole); // word by word, and then the whole message
                    break;
                }
                _ => {}
            },
            _ => {}
        }
    }

    api.done(&path(new.id, "/pause"), json!(null)).await;
    api.done(&path(new.id, "/pause"), json!(null)).await; // twice is not an error
    let is_paused = |update: &Update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::SessionPaused { .. }));
    stream.wait_for(is_paused).await;
    api.done(&path(new.id, "/resume"), json!(null)).await;

    let pressed = Instant::now();
    api.done(&path(new.id, "/stop"), json!(null)).await;
    assert!(pressed.elapsed() < Duration::from_secs(2)); // RUN-06
    api.done(&path(new.id, "/stop"), json!(null)).await;
    while stream.next().await.is_some() {}
    let view = api.view(new.id).await;
    assert_eq!(view.status, SessionStatus::Ended);
    assert_eq!(view.end_reason, Some(EndReason::UserStopped));
}

#[tokio::test]
async fn run_02_the_user_picks_the_speaker_and_changes_settings() {
    let (api, _) = Api::new(says("Tea")).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["floor_policy"] = json!("user_picks");
    let new = api.create(new).await;
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    stream
        .wait_for(|update| *update == Update::WaitingForUser)
        .await;
    let riya = new.agents[1].id;
    api.done(&path(new.id, "/floor"), json!({ "agent": riya }))
        .await;
    let starts = |update: &Update| matches!(update, Update::Event { event } if event.payload == EventPayload::TurnStarted { agent: riya, tools: Vec::new() });
    stream.wait_for(starts).await;

    let setting = json!({ "name": "turn_limit", "value": 7 });
    let request = api.request(Method::PATCH, &path(new.id, "/settings"));
    let response = request.json(&setting).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(api.view(new.id).await.settings.turn_limit, Some(7));
    api.done(&path(new.id, "/stop"), json!(null)).await;
}

/// ELM-14: the switch, what the agents are told, a shot, and one that is taken back.
#[tokio::test]
async fn elm_14_the_user_fires_at_an_agent() {
    let (api, store) = Api::new(says("Tea")).await;
    let mut new = new_session(&["Sam", "Riya", "Tom"]);
    new["settings"]["floor_policy"] = json!("user_picks");
    let without = api.create(new.clone()).await;
    new["settings"]["shots"] = json!({ "enabled": false, "user_may_fire": true, "rounds_without_shots": 2, "max_shots": null });
    let previews = api.post("/api/prompt-preview", new.clone()).await;
    let previews: Vec<PromptPreview> = previews.json().await.unwrap();
    assert!(previews[0].prompt.contains("The user may remove an agent"));

    let shot = |target| json!({ "target": target, "reason": "Enough." });
    let refused = async |id, target| {
        let answer = api.post(&path(id, "/shot"), shot(target)).await;
        problem(answer, StatusCode::CONFLICT).await.reason
    };
    let sam = without.agents[0].id;
    api.done(&path(without.id, "/start"), json!(null)).await;
    assert_eq!(refused(without.id, sam).await, Reason::UserMayNotFire);
    api.done(&path(without.id, "/stop"), json!(null)).await;

    let new = api.create(new).await;
    assert!(new.settings.shots.user_may_fire && !new.settings.shots.enabled);
    let sam = new.agents[0].id;
    assert_eq!(refused(new.id, sam).await, Reason::NotStarted);
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    api.done(&path(new.id, "/shot"), shot(sam)).await;
    let fired = EventPayload::ShotFired {
        shooter: Author::User,
        target: sam,
        reason: "Enough.".into(),
    };
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if event.payload == fired))
        .await;
    assert_eq!(
        api.view(new.id).await.agents[0].state,
        AgentState::Eliminated
    );
    assert_eq!(refused(new.id, sam).await, Reason::AgentIsOut);

    // This one waits for the scene of the first.
    let riya = new.agents[1].id;
    api.done(&path(new.id, "/shot"), shot(riya)).await;
    let back = api.request(Method::DELETE, &path(new.id, "/shot"));
    let back = back.send().await.unwrap();
    assert_eq!(back.status(), StatusCode::NO_CONTENT);
    api.done(&path(new.id, "/stop"), json!(null)).await;
    let session = store.session(new.id).await.unwrap();
    assert_eq!(session.seat(riya).unwrap().state, AgentState::Active);
}

/// A rule that is broken gives 409 and a reason that a program can read.
#[tokio::test]
async fn prd_10_refusals_say_why() {
    let (api, _) = Api::new(says("Tea")).await;
    let conflict = StatusCode::CONFLICT;
    let same = api
        .post("/api/sessions", new_session(&["Sam", "sam"]))
        .await;
    let text = same.text().await.unwrap();
    assert!(text.contains(r#""reason":"same_name""#), "{text}");
    let eleven: Vec<String> = (0..11).map(|n| format!("Agent {n}")).collect();
    let eleven: Vec<&str> = eleven.iter().map(String::as_str).collect();
    let many = problem(
        api.post("/api/sessions", new_session(&eleven)).await,
        conflict,
    )
    .await;
    assert_eq!(many.reason, Reason::Setup(SetupRefused::TooManyAgents));

    let new = api.create(new_session(&["Sam", "Riya"])).await;
    let early = api.post(&path(new.id, "/stop"), json!(null)).await;
    assert_eq!(problem(early, conflict).await.reason, Reason::NotStarted);
    api.done(&path(new.id, "/start"), json!(null)).await;
    let empty = json!({ "text": " ", "to": null });
    let empty = api.post(&path(new.id, "/messages"), empty).await;
    assert_eq!(problem(empty, conflict).await.reason, Reason::EmptyMessage);
    let second = api.create(new_session(&["Tom", "Mei"])).await;
    let start = api.post(&path(second.id, "/start"), json!(null)).await;
    assert_eq!(
        problem(start, conflict).await.reason,
        Reason::AnotherIsRunning
    );
    api.done(&path(new.id, "/stop"), json!(null)).await;
    let late = api.post(&path(new.id, "/resume"), json!(null)).await;
    assert_eq!(problem(late, conflict).await.reason, Reason::Over);

    let mut keyless = new_session(&["Tom", "Mei"]);
    keyless["agents"][1]["model"] = json!("");
    let keyless = api.create(keyless).await;
    let start = api.post(&path(keyless.id, "/start"), json!(null)).await;
    let refused = problem(start, conflict).await;
    assert_eq!(refused.reason, Reason::NoProvider);
    assert_eq!(refused.agent, Some(keyless.agents[1].id));

    // RUN-09: nobody knows what these pretend models cost.
    let mut limited = new_session(&["Tom", "Mei"]);
    limited["settings"]["cost_limit_micros"] = json!(1000);
    let limited = api.create(limited).await;
    let start = api.post(&path(limited.id, "/start"), json!(null)).await;
    let refused = problem(start, conflict).await;
    assert_eq!(refused.reason, Reason::PriceNotKnown);
    assert_eq!(refused.agent, Some(limited.agents[0].id));
}

#[tokio::test]
async fn prd_10_mistakes_in_a_request_are_not_repeated() {
    let (api, _) = Api::new(says("Tea")).await;
    let bad = StatusCode::BAD_REQUEST;
    for body in [json!({ "topic": "nvapi-SECRET" }), json!("nvapi-SECRET")] {
        let refused = problem(api.post("/api/sessions", body).await, bad).await;
        assert_eq!(refused.reason, Reason::InvalidRequest);
        assert!(!refused.message.contains("SECRET"));
    }
    let unknown = path(SessionId(uuid::Uuid::from_u128(1)), "");
    for path in [unknown.clone(), format!("{unknown}/events")] {
        let refused = problem(api.get(&path).await, StatusCode::NOT_FOUND).await;
        assert_eq!(refused.reason, Reason::NotFound);
    }
    let refused = api.post(&format!("{unknown}/stop"), json!(null)).await;
    problem(refused, StatusCode::NOT_FOUND).await;
    problem(api.get("/api/sessions/1").await, bad).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    problem(api.get(&path(new.id, "/events?after=x")).await, bad).await;
    problem(api.get("/api/nothing").await, StatusCode::NOT_FOUND).await;
}

#[tokio::test]
async fn stg_07_stg_08_stg_09_stg_10_stg_16_ui_07_how_the_stage_looks_is_remembered() {
    let (api, _) = Api::new(says("Tea")).await;
    for (look, realistic, quality, movement, room, automatic) in [
        ("3d", true, "low", "less", "living_room", true),
        ("flat", true, "medium", "system", "sci_fi", false),
        ("3d", false, "high", "system", "horror", true),
    ] {
        let chosen = json!({
            "user_name": null, "confirm_stop": true, "look": look, "realistic": realistic, "quality": quality, "movement": movement,
            "room": room, "automatic_camera": automatic, "menu_open": true, "summary_model": null, "volume": 80, "muted": false, "sound_effects": true,
            "voice_speed": "1.2",
        });
        let request = api.request(Method::PUT, "/api/settings").json(&chosen);
        let answer = request.send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        let saved: Value = api.get("/api/settings").await.json().await.unwrap();
        assert_eq!(saved, chosen);
    }
}

#[tokio::test]
async fn ui_08_the_menu_stays_as_the_user_left_it() {
    let (api, _) = Api::new(says("Tea")).await;
    let mut choices: Value = api.get("/api/settings").await.json().await.unwrap();
    assert_eq!(choices["menu_open"], true);
    for open in [false, true] {
        choices["menu_open"] = json!(open);
        let request = api.request(Method::PUT, "/api/settings").json(&choices);
        let answer = request.send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        let saved: Value = api.get("/api/settings").await.json().await.unwrap();
        assert_eq!(saved, choices);
    }
}

/// The speakers learn the choices at once and at every start, and the choices are remembered.
#[tokio::test]
async fn voi_06_voi_13_volume_mute_and_effects_are_remembered() {
    let store = Arc::new(MemoryStore::default());
    let start = async || {
        let speakers = Arc::new(PretendSpeakers::default());
        let mocks = Mocks {
            reply: says("Tea"),
            times: 1,
        };
        let options = Options {
            speakers: speakers.clone(),
            ..options(store.clone(), Arc::new(mocks))
        };
        (Api::start(options).await, speakers)
    };
    let set = |volume, muted, effects| {
        [Told::Set(Loudness {
            volume,
            muted,
            effects,
        })]
    };
    let (api, speakers) = start().await;
    assert_eq!(speakers.told(), set(80, false, true));
    let mut all: Value = api.get("/api/settings").await.json().await.unwrap();
    // There is nothing louder than 100.
    for (asked, volume) in [(35, 35), (0, 0), (200, 100)] {
        all["volume"] = json!(asked);
        all["muted"] = json!(true);
        all["sound_effects"] = json!(false);
        let request = api.request(Method::PUT, "/api/settings").json(&all);
        let answer = request.send().await.unwrap();
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        assert_eq!(speakers.told(), set(volume, true, false));
        all["volume"] = json!(volume);
        let saved: Value = api.get("/api/settings").await.json().await.unwrap();
        assert_eq!(saved, all);
    }
    api.server.shutdown().await;
    let (_again, speakers) = start().await;
    assert_eq!(speakers.told(), set(100, true, false));
}

/// Everybody is heard from their seat, and with their own weapon. Stop silences this conversation.
#[tokio::test]
async fn voi_05_voi_10_voi_13_a_shot_is_heard_from_the_seats() {
    let speakers = Arc::new(PretendSpeakers::default());
    let mocks = Mocks {
        reply: says("Tea"),
        times: 9,
    };
    let options = Options {
        speakers: speakers.clone(),
        ..options(Arc::new(MemoryStore::default()), Arc::new(mocks))
    };
    let api = Api::start(options).await;
    let mut new = new_session(&["Sam", "Riya", "Tom"]);
    new["settings"]["floor_policy"] = json!("user_picks");
    new["settings"]["shots"] = json!({ "enabled": false, "user_may_fire": true, "rounds_without_shots": 2, "max_shots": null });
    let new = api.create(new).await;
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    speakers.told();
    let shot = json!({ "target": new.agents[2].id, "reason": "Enough." });
    api.done(&path(new.id, "/shot"), shot).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::ShotFired { .. })))
        .await;
    api.done(&path(new.id, "/stop"), json!(null)).await;
    let scene = Scene {
        session: new.id,
        shooter: Shooter::User,
        from: user_side(),
        to: side_of(2, 3),
    };
    let told = speakers.told();
    assert_eq!(told[..2], [Told::Play(scene), Told::Silence(new.id)]);
}

#[tokio::test]
async fn agt_05_the_users_name_goes_into_new_conversations() {
    let (api, _) = Api::new(says("Tea")).await;
    let mut all = json!({
        "user_name": " Asha\n", "confirm_stop": false, "look": "usual", "realistic": false, "quality": "high", "movement": "system",
        "room": "simple", "automatic_camera": false, "menu_open": true, "volume": 80, "muted": false, "sound_effects": true,
        "voice_speed": "1.2",
    });
    let save = |choices: &Value| {
        let request = api.request(Method::PUT, "/api/settings");
        request.json(choices).send()
    };
    assert_eq!(save(&all).await.unwrap().status(), StatusCode::NO_CONTENT);
    let choices: AppChoices = api.get("/api/settings").await.json().await.unwrap();
    assert_eq!(choices.user_name.as_deref(), Some("Asha"));
    assert!(!choices.confirm_stop);
    assert_eq!(choices.summary_model, None);
    // CTX-03.
    let provider = uuid::Uuid::new_v4();
    all["summary_model"] = json!({ "provider": provider, "model": " \"small\" " });
    save(&all).await.unwrap();
    let choices: AppChoices = api.get("/api/settings").await.json().await.unwrap();
    assert_eq!(choices.summary_model.unwrap().model, "small");
    all["summary_model"]["model"] = json!(" ");
    save(&all).await.unwrap();
    let choices: AppChoices = api.get("/api/settings").await.json().await.unwrap();
    assert_eq!(choices.summary_model, None);
    // Leaving one out would change it without anybody noticing.
    all["user_name"] = json!("Mina");
    for name in [
        "confirm_stop",
        "look",
        "realistic",
        "quality",
        "movement",
        "room",
        "automatic_camera",
        "menu_open",
        "volume",
        "muted",
        "sound_effects",
        "voice_speed",
    ] {
        let mut half = all.clone();
        half.as_object_mut().unwrap().remove(name);
        problem(save(&half).await.unwrap(), StatusCode::BAD_REQUEST).await;
    }
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    assert_eq!(new.user_name.as_deref(), Some("Asha"));
    let mut named = new_session(&["Sam", "Riya"]);
    named["user_name"] = json!("Mina");
    assert_eq!(api.create(named).await.user_name.as_deref(), Some("Mina"));
}

/// AGT-05: the user can read what each agent is told before anything is saved or sent.
#[tokio::test]
async fn agt_05_the_prompts_can_be_seen_before_the_start() {
    let (api, store) = Api::new(says("Tea")).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["agents"][1]["system_prompt"] = json!("You are Riya,\n  a barista.");
    new["terms"] = json!("Be kind.");
    let answer = api.post("/api/prompt-preview", new.clone()).await;
    let previews: Vec<PromptPreview> = answer.json().await.unwrap();
    assert_eq!(previews.len(), 2);
    assert_eq!(previews[1].agent, "Riya");
    let prompt = &previews[1].prompt;
    assert!(prompt.starts_with("You are Riya,\n  a barista.\n"));
    assert!(prompt.contains("Be kind.") && prompt.contains("The other agents are: Sam."));
    let drafts = store.with_status(&[SessionStatus::Draft]).await.unwrap();
    assert_eq!(drafts, []);

    new["topic"] = json!("");
    let refused = api.post("/api/prompt-preview", new).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::Setup(SetupRefused::NoTopic));
}

/// ELM-01, ELM-02 and ELM-11: the user's choice, what the agents are told about it, and a shot in the stream.
#[tokio::test]
async fn elm_01_elimination_is_chosen_during_the_setup() {
    let call = ToolCall {
        id: "call-1".into(),
        name: "fire_at".into(),
        input: json!({ "target": "Tom", "reason": "Too loud." }),
    };
    let fires = MockReply {
        calls: vec![call],
        ..MockReply::says("Enough.")
    };
    let (api, store) = Api::new(fires).await;
    let mut new = new_session(&["Sam", "Riya", "Tom"]);
    let told = async |new: &Value| -> String {
        let answer = api.post("/api/prompt-preview", new.clone()).await;
        let previews: Vec<PromptPreview> = answer.json().await.unwrap();
        previews[0].prompt.clone()
    };
    assert!(!told(&new).await.contains("remove"));
    new["settings"]["shots"] =
        json!({ "enabled": true, "rounds_without_shots": 0, "max_shots": 1 });
    assert!(told(&new).await.contains("You may remove one other agent"));
    let mut wrong = new.clone();
    wrong["settings"]["shots"]["max_shots"] = json!(0);
    let refused = problem(api.post("/api/sessions", wrong).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::Setup(SetupRefused::LimitIsZero));

    let new = api.create(new).await;
    assert!(new.settings.shots.enabled);
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    let is_shot = |event: &Event| matches!(event.payload, EventPayload::ShotFired { .. });
    let shot = loop {
        let event = stream.event().await.expect("the shot should come");
        if is_shot(&event) {
            break event;
        }
    };
    let expected = EventPayload::ShotFired {
        shooter: Author::Agent(new.agents[0].id),
        target: new.agents[2].id,
        reason: "Too loud.".into(),
    };
    assert_eq!(shot.payload, expected);
    let states: Vec<AgentState> = api
        .view(new.id)
        .await
        .agents
        .iter()
        .map(|a| a.state)
        .collect();
    use AgentState::{Active, Eliminated, Silenced};
    assert_eq!(states, [Silenced, Active, Eliminated]);
    let events = store.events(new.id).await.unwrap();
    assert_eq!(events.iter().filter(|event| is_shot(event)).count(), 1);
    api.done(&path(new.id, "/stop"), json!(null)).await;
}

/// So that a window that loads again finds the conversation that must have a Stop button.
#[tokio::test]
async fn prd_10_the_running_conversation_can_be_found() {
    let (api, _) = Api::new(hangs("Tea")).await;
    let running = async || api.library("?state=running").await.conversations;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    assert_eq!(running().await, []);
    api.done(&path(new.id, "/start"), json!(null)).await;
    assert_eq!(running().await[0].session.id, new.id);
    api.done(&path(new.id, "/stop"), json!(null)).await;
    assert_eq!(running().await, []);
    problem(
        api.get("/api/sessions?state=x").await,
        StatusCode::BAD_REQUEST,
    )
    .await;
}

#[tokio::test]
async fn hist_02_the_library_lists_and_searches_conversations() {
    let (api, _) = Api::new(says("Green tea is best.")).await;
    let mut ids = Vec::new();
    for topic in ["Tea?", "Phones?", "Rain?"] {
        let mut new = new_session(&["Sam", "Riya"]);
        new["topic"] = json!(topic);
        ids.push(api.create(new).await.id);
    }
    let library = api.library("").await;
    let listed = library.conversations.iter().map(|one| one.session.id);
    assert_eq!(listed.collect::<Vec<_>>(), [ids[2], ids[1], ids[0]]);
    assert!(!library.more);

    let mut stream = api.watch(ids[1], 0).await;
    api.done(&path(ids[1], "/start"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::MessageCommitted { .. })))
        .await;
    api.done(&path(ids[1], "/stop"), json!(null)).await;
    let found = api.library("?query=best%20GREEN%00").await.conversations;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].session, api.view(ids[1]).await);
    let message = found[0].message.as_ref().unwrap();
    assert_eq!(message.text, "Green tea is best.");
    assert_eq!(message.author, Author::Agent(found[0].session.agents[0].id));

    let found = api.library("?query=phon&state=ended").await.conversations;
    assert_eq!((found.len(), &found[0].message), (1, &None));
    assert!(
        api.library("?query=phon&state=draft")
            .await
            .conversations
            .is_empty()
    );

    // More than fit in one answer.
    for _ in 0..50 {
        api.create(new_session(&["Sam", "Riya"])).await;
    }
    let first = api.library("").await;
    assert_eq!((first.conversations.len(), first.more), (50, true));
    let last = first.conversations[49].session.id.0;
    let rest = api.library(&format!("?older_than={last}")).await;
    assert_eq!((rest.conversations.len(), rest.more), (3, false));
}

#[tokio::test]
async fn hist_04_an_old_conversation_is_read_while_another_runs() {
    let (api, _) = Api::new(hangs("Tea")).await;
    let old = api.create(new_session(&["Sam", "Riya"])).await.id;
    api.done(&path(old, "/start"), json!(null)).await;
    api.done(&path(old, "/stop"), json!(null)).await;
    let running = api.create(new_session(&["Sam", "Riya"])).await.id;
    api.done(&path(running, "/start"), json!(null)).await;

    let mut stream = api.watch(old, 0).await;
    let mut events = 0;
    while stream.event().await.is_some() {
        events += 1;
    }
    assert!(events >= 4);
    assert_eq!(api.view(running).await.status, SessionStatus::Running);
}

#[tokio::test]
async fn hist_08_a_deleted_conversation_is_gone_for_good() {
    let (api, _) = Api::new(says("Tea is best.")).await;
    let delete = async |id: SessionId| {
        let request = api.request(Method::DELETE, &path(id, ""));
        request.send().await.unwrap()
    };
    let id = api.create(new_session(&["Sam", "Riya"])).await.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), json!(null)).await;
    let refused = problem(delete(id).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::StillRunning);
    assert_eq!(api.view(id).await.status, SessionStatus::Running); // nothing happened to it

    // A paused one is still open in the backend, and somebody is watching it.
    api.done(&path(id, "/pause"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::SessionPaused { .. })))
        .await;
    assert_eq!(delete(id).await.status(), StatusCode::NO_CONTENT);
    while stream.next().await.is_some() {} // the stream ends
    for response in [
        delete(id).await,
        api.get(&path(id, "")).await,
        api.get(&path(id, "/events")).await,
        api.post(&path(id, "/resume"), json!(null)).await,
    ] {
        let gone = problem(response, StatusCode::NOT_FOUND).await;
        assert_eq!(gone.reason, Reason::NotFound);
    }
    assert!(api.library("").await.conversations.is_empty());
}

/// The owner's decision: a clock time also ends a paused conversation. After a restart nobody has
/// opened it, and it still has to end. The limit was chosen after the start, so only an event has it.
#[tokio::test]
async fn run_07_a_clock_time_ends_a_paused_conversation_after_a_restart() {
    let store = std::sync::Arc::new(MemoryStore::default());
    let start = async |hours: u64| {
        let clock = std::sync::Arc::new(TestClock::new());
        clock.sleep_computer(Duration::from_secs(hours * 3600));
        let mocks = Mocks {
            reply: hangs("Tea"),
            times: 1,
        };
        let mut options = options(store.clone(), std::sync::Arc::new(mocks));
        options.clock = clock.clone();
        (Api::start(options).await, clock)
    };
    let (api, _) = start(0).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    let limit = Setting::TimeLimit(Some(TimeLimit::Until(
        TestClock::START + chrono::TimeDelta::hours(1),
    )));
    let change = api.request(Method::PATCH, &path(new.id, "/settings"));
    let changed = change.json(&limit).send().await.unwrap();
    assert_eq!(changed.status(), StatusCode::NO_CONTENT);
    api.server.shutdown().await;

    let (api, clock) = start(2).await;
    let mut stream = api.watch(new.id, 0).await;
    let warned = |update: &Update| {
        matches!(update, Update::Event { event }
            if matches!(event.payload, EventPayload::TimeWarning { .. }))
    };
    stream.wait_for(warned).await;
    assert_eq!(api.view(new.id).await.status, SessionStatus::Paused);
    clock.sleep_computer(Duration::from_secs(121));
    while stream.next().await.is_some() {}
    let ended = api.view(new.id).await;
    assert_eq!(ended.end_reason, Some(EndReason::TimeLimit));
}

/// UI-03: the window shows the time from this, because only the backend knows what counts.
#[tokio::test]
async fn ui_03_the_view_says_how_long_it_has_been_running() {
    let clock = std::sync::Arc::new(TestClock::new());
    let store = std::sync::Arc::new(MemoryStore::default());
    let mocks = Mocks {
        reply: hangs("Tea"),
        times: 1,
    };
    let mut options = options(store, std::sync::Arc::new(mocks));
    options.clock = clock.clone();
    let api = Api::start(options).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    assert_eq!((new.running_ms, new.clock_runs, new.turns), (0, false, 0));

    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Text { .. }))
        .await;
    clock.sleep_computer(Duration::from_secs(90));
    let view = api.view(new.id).await;
    assert!(view.clock_runs);
    assert_eq!(view.turns, 1);
    assert!((90_000..100_000).contains(&view.running_ms));

    api.done(&path(new.id, "/stop"), json!(null)).await;
    while stream.next().await.is_some() {}
    let ended = api.view(new.id).await;
    clock.sleep_computer(Duration::from_secs(90));
    assert_eq!(api.view(new.id).await, ended); // the clock stands still
    assert!(!ended.clock_runs && ended.running_ms >= view.running_ms);
}

/// D6: however many requests come at once, one actor owns the conversation.
#[tokio::test(flavor = "multi_thread")]
async fn d6_requests_at_the_same_moment_open_a_conversation_once() {
    let store = std::sync::Arc::new(SlowStore::default());
    let api = Api::on(store.clone(), says("Tea is best.")).await;
    for _ in 0..3 {
        let new = api.create(new_session(&["Sam", "Riya"])).await;
        let start = path(new.id, "/start");
        for response in join_all((0..8).map(|_| api.post(&start, json!(null)))).await {
            assert_eq!(response.status(), StatusCode::NO_CONTENT);
        }
        api.done(&path(new.id, "/stop"), json!(null)).await;
        let events = store.events(new.id).await.unwrap();
        let started = events.iter();
        let started = started.filter(|event| event.payload == EventPayload::SessionStarted {});
        assert_eq!(started.count(), 1);
        assert_eq!(
            events.last().unwrap().payload,
            EventPayload::SessionEnded {}
        );
    }
}

/// Something else writes into the conversation, so the next save fails and the actor stops. The app
/// does not have to be restarted.
#[tokio::test]
async fn d6_a_halted_conversation_can_be_resumed() {
    let (api, store) = Api::new(hangs("Tea")).await;
    let new = api.create(new_session(&["Sam", "Riya"])).await;
    let mut stream = api.watch(new.id, 0).await;
    api.done(&path(new.id, "/start"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Text { .. }))
        .await;
    let last = store.session(new.id).await.unwrap().last_seq;
    let stranger = Event {
        session: new.id,
        seq: last.next(),
        at: chrono::Utc::now(),
        payload: EventPayload::TimeWarning { seconds_left: 1 },
    };
    store.append(std::slice::from_ref(&stranger)).await.unwrap();
    let stop = api.post(&path(new.id, "/stop"), json!(null)).await;
    assert_eq!(
        problem(stop, StatusCode::CONFLICT).await.reason,
        Reason::Halted
    );

    // The viewer hears of it, and gets the event that was never announced too.
    stream.wait_for(|update| *update == Update::Halted).await;
    let payloads = [
        stream.event().await,
        stream.event().await,
        stream.event().await,
    ];
    let payloads = payloads.map(|event| event.unwrap().payload);
    assert_eq!(payloads[0], stranger.payload);
    assert!(matches!(
        payloads[1],
        EventPayload::SessionPaused {
            interrupted: true,
            ..
        }
    ));
    assert!(matches!(payloads[2], EventPayload::TurnCancelled { .. }));
    api.done(&path(new.id, "/resume"), json!(null)).await;
    assert_eq!(api.view(new.id).await.status, SessionStatus::Running);
    api.done(&path(new.id, "/stop"), json!(null)).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn prd_5_1_closing_the_app_and_opening_it_again_with_postgres() {
    with_database(async |url| {
        let store = std::sync::Arc::new(PgStore::open(&url).await.unwrap());
        let api = Api::on(store.clone(), says("Tea is best.")).await;
        let new = api.create(new_session(&["Sam", "Riya"])).await;
        let mut stream = api.watch(new.id, 0).await;
        api.done(&path(new.id, "/start"), json!(null)).await;
        stream
            .wait_for(|update| matches!(update, Update::Text { .. }))
            .await;
        let closing = Instant::now();
        api.server.shutdown().await; // with the stream still open
        assert!(closing.elapsed() < Duration::from_secs(3));
        while stream.next().await.is_some() {}
        store.close().await;

        let store = std::sync::Arc::new(PgStore::open(&url).await.unwrap());
        let api = Api::on(store.clone(), says("Tea is best.")).await;
        assert_eq!(api.view(new.id).await.status, SessionStatus::Paused);
        api.done(&path(new.id, "/resume"), json!(null)).await;
        let pressed = Instant::now();
        api.done(&path(new.id, "/stop"), json!(null)).await;
        assert!(pressed.elapsed() < Duration::from_secs(2));
        assert_eq!(api.view(new.id).await.status, SessionStatus::Ended);
        api.server.shutdown().await;
        store.close().await;
    })
    .await;
}

#[tokio::test]
async fn hist_07_an_export_has_everything_except_what_is_secret() {
    let store = Arc::new(MemoryStore::default());
    let reply = MockReply {
        thought: "I like tea.".into(),
        reasoning: Some(json!({ "blob": "only-for-the-provider" })),
        ..says("Tea is best.")
    };
    let options = Options {
        saved: store.clone(),
        ..options(store.clone(), Arc::new(Mocks { reply, times: 100 }))
    };
    let api = Api::start(options).await;
    let provider = json!({ "kind": "openai_compatible", "label": "My service",
        "address": "https://private.example/v1", "key": "test-SECRET" });
    let provider: Value = api
        .post("/api/providers", provider)
        .await
        .json()
        .await
        .unwrap();

    let mut new = new_session(&["Sam", "Riya"]);
    new["user_name"] = json!("Asha");
    new["agents"][0]["provider"] = provider["id"].clone();
    new["agents"][0]["system_prompt"] = json!("Be kind.");
    let id = api.create(new).await.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::MessageCommitted { .. })))
        .await;
    api.done(&path(id, "/stop"), json!(null)).await;
    while stream.next().await.is_some() {}

    let exported = api.server.export(id).await.unwrap();
    assert!(
        exported.file_name.starts_with("Tea 20"),
        "{}",
        exported.file_name
    );
    let saved = store.events(id).await.unwrap();
    assert!(
        saved
            .iter()
            .any(|event| format!("{event:?}").contains("only-for-the-provider")),
        "otherwise this test proves nothing"
    );
    for secret in ["test-SECRET", "private.example", "only-for-the-provider"] {
        assert!(!exported.json.contains(secret), "{secret}");
    }

    let file: Value = serde_json::from_str(&exported.json).unwrap();
    assert_eq!(file["format"], "hobha-conversation");
    assert_eq!(file["version"], 1);
    assert_eq!(file["conversation"]["topic"], "Tea?");
    assert_eq!(
        file["conversation"]["agents"][0]["system_prompt"],
        "Be kind."
    );
    assert_eq!(
        file["services"],
        json!([{ "id": provider["id"], "name": "My service" }])
    );
    assert_eq!(file["messages"][0]["from"], "Sam");
    assert_eq!(file["messages"][0]["text"], "Tea is best.");
    assert!(file["totals"]["output_tokens"].as_u64().unwrap() > 0);
    assert!(exported.json.contains("I like tea."));
    let readable = saved
        .iter()
        .filter(|event| event.payload.visibility() != Visibility::Internal);
    assert_eq!(file["events"].as_array().unwrap().len(), readable.count());

    let nobody = SessionId(uuid::Uuid::new_v4());
    let refused = api.server.export(nobody).await.unwrap_err();
    assert_eq!(refused.reason, Reason::NotFound);
}

/// The text of an error can have the address in it, for example when a service cannot be reached.
#[tokio::test]
async fn hist_07_sec_01_an_export_says_that_a_turn_failed_but_not_where() {
    let store = Arc::new(MemoryStore::default());
    let error = ProviderError::NotFound("https://private.example/v1 has no such model".into());
    let mocks = Mocks {
        reply: MockReply::fails(error),
        times: 100,
    };
    let api = Api::with(store.clone(), mocks).await;
    let id = api.create(new_session(&["Sam", "Riya"])).await.id;
    let mut stream = api.watch(id, 0).await;
    api.done(&path(id, "/start"), json!(null)).await;
    stream
        .wait_for(|update| matches!(update, Update::Event { event } if matches!(event.payload, EventPayload::TurnCancelled { .. })))
        .await;
    api.done(&path(id, "/stop"), json!(null)).await;
    while stream.next().await.is_some() {}

    let saved = format!("{:?}", store.events(id).await.unwrap());
    assert!(
        saved.contains("private.example"),
        "otherwise this test proves nothing"
    );
    let exported = api.server.export(id).await.unwrap();
    assert!(!exported.json.contains("private.example"));
    assert!(exported.json.contains("The model did not answer."));
}
