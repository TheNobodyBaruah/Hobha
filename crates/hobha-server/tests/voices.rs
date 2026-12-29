//! The voices of the agents (VOI-01, VOI-02): the choice, the download and the samples.

mod common;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::*;
use hobha_domain::{AgentId, EventPayload, Speed, Voice};
use hobha_media::side_of;
use hobha_server::*;
use hobha_testkit::{MemoryStore, Notebook, PretendCloud, PretendVoices};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

async fn start(voices: PretendVoices) -> (Api, Arc<PretendVoices>, Arc<PretendSpeakers>) {
    let (voices, speakers) = (Arc::new(voices), Arc::new(PretendSpeakers::default()));
    let mocks = Mocks {
        reply: says("Tea"),
        times: 1,
    };
    let options = Options {
        voices: voices.clone(),
        speakers: speakers.clone(),
        ..options(Arc::new(MemoryStore::default()), Arc::new(mocks))
    };
    let api = Api::start(options).await;
    speakers.told(); // the volume
    (api, voices, speakers)
}

async fn voices(api: &Api) -> VoicesView {
    api.get("/api/voices").await.json().await.unwrap()
}

/// Until the download has ended.
async fn downloaded(api: &Api) -> VoicesView {
    let looking = async {
        loop {
            let now = voices(api).await;
            if now.so_far.is_none() {
                return now;
            }
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(10), looking).await.unwrap()
}

const SAMPLE: &str = "/api/voices/sample";

#[tokio::test]
async fn voi_02_the_voices_are_downloaded_only_when_the_user_agrees() {
    let (api, pretend, speakers) = start(PretendVoices::default()).await;
    let before = voices(&api).await;
    assert_eq!(
        (before.are_here, before.size, before.so_far),
        (false, 100, None)
    );
    let refused = api.post(SAMPLE, json!({ "voice": "kokoro/am_puck" })).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::NoVoices);

    pretend.are_broken.store(true, Ordering::Relaxed);
    api.done("/api/voices", json!(null)).await;
    api.done("/api/voices", json!(null)).await; // twice is no mistake
    assert!(voices(&api).await.so_far.is_some());
    let failed = downloaded(&api).await;
    assert!(!failed.are_here);
    assert_eq!(failed.problem.unwrap(), "The pretend voices are broken.");

    pretend.are_broken.store(false, Ordering::Relaxed);
    api.done("/api/voices", json!(null)).await;
    let after = downloaded(&api).await;
    assert_eq!((after.are_here, after.problem), (true, None));
    assert!(pretend.said.lock().unwrap().is_empty());
    assert!(speakers.told().is_empty());
}

#[tokio::test]
async fn voi_01_there_are_ten_voices_and_each_can_be_heard() {
    let (api, pretend, speakers) = start(PretendVoices::here()).await;
    let mut ten = voices(&api).await.voices;
    let google = ten.split_off(10);
    assert_eq!(google.len(), 30);
    assert!(
        google
            .iter()
            .all(|one| !one.is_local && one.usual_for.is_none())
    );
    let names: HashSet<&str> = ten.iter().map(|one| one.name.as_str()).collect();
    let creatures: HashSet<_> = ten.iter().map(|one| one.usual_for).collect();
    assert_eq!((names.len(), creatures.len()), (10, 10));
    for one in &ten {
        assert!(one.is_local);
        assert_eq!(one.voice, one.usual_for.unwrap().usual_voice());
        api.done(SAMPLE, json!({ "voice": one.voice })).await;
        let sound = PretendVoices::sound(one.voice);
        assert_eq!(speakers.told(), [Told::Try(sound)]);
    }
    // The page cannot choose the words.
    let words = json!({ "voice": "kokoro/am_puck", "text": "Something else" });
    for wrong in [words, json!({ "voice": "kokoro/nobody" })] {
        let refused = api.post(SAMPLE, wrong).await;
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    }
    let said = pretend.said.lock().unwrap();
    assert!(said.iter().all(|(_, text)| *text == said[0].1));
}

/// Whoever presses "Listen" five times in a row hears only the last one, and waits only for that.
#[tokio::test]
async fn voi_01_only_the_last_voice_is_heard() {
    let (api, pretend, speakers) = start(PretendVoices::here()).await;
    let ask = async |voice: Voice, wait| {
        sleep(Duration::from_millis(wait)).await;
        api.done(SAMPLE, json!({ "voice": voice })).await;
    };
    tokio::join!(
        ask(Voice::Heart, 0),
        ask(Voice::Bella, 20),
        ask(Voice::Kore, 40),
        ask(Voice::Puck, 60),
    );
    assert_eq!(
        speakers.told(),
        [Told::Try(PretendVoices::sound(Voice::Puck))]
    );
    let said: Vec<Voice> = pretend
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|one| one.0)
        .collect();
    assert_eq!(said, [Voice::Heart, Voice::Puck]);
}

#[tokio::test]
async fn voi_06_voi_07_no_sound_and_a_broken_voice_are_told() {
    let (api, pretend, speakers) = start(PretendVoices::here()).await;
    let sample = json!({ "voice": "kokoro/af_heart" });
    let mut choices: Value = api.get("/api/settings").await.json().await.unwrap();
    for (name, silent, usual) in [
        ("muted", json!(true), json!(false)),
        ("volume", json!(0), json!(80)),
    ] {
        for (value, status) in [
            (silent, StatusCode::CONFLICT),
            (usual, StatusCode::NO_CONTENT),
        ] {
            choices[name] = value;
            let request = api.request(Method::PUT, "/api/settings").json(&choices);
            assert_eq!(
                request.send().await.unwrap().status(),
                StatusCode::NO_CONTENT
            );
            speakers.told();
            assert_eq!(
                api.post(SAMPLE, sample.clone()).await.status(),
                status,
                "{name}"
            );
            assert_eq!(speakers.told().len(), usize::from(status.is_success()));
        }
    }
    pretend.are_broken.store(true, Ordering::Relaxed);
    let refused = problem(api.post(SAMPLE, sample).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::VoiceFailed);
    assert_eq!(refused.message, "The pretend voices are broken.");
    assert!(speakers.told().is_empty());
}

#[tokio::test]
async fn voi_01_an_agent_has_the_voice_that_was_chosen_or_the_one_of_its_creature() {
    let (api, ..) = start(PretendVoices::default()).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["agents"][1]["voice"] = json!("kokoro/bf_emma");
    let made = api.create(new).await;
    let heard: Vec<Voice> = api
        .view(made.id)
        .await
        .agents
        .iter()
        .map(|agent| agent.voice)
        .collect();
    assert_eq!(heard, [made.agents[0].avatar.usual_voice(), Voice::Emma]);

    // A saved agent remembers whether somebody chose it.
    let mut agent = json!({ "name": "Sam", "avatar": "voltkit", "system_prompt": "", "provider": null,
        "model": "", "thinking": "off", "reads_at_most": null });
    for chosen in [json!(null), json!("kokoro/am_michael")] {
        agent["voice"] = chosen.clone();
        let saved = api.post("/api/agents", agent.clone()).await;
        assert_eq!(saved.status(), StatusCode::CREATED);
        let list: Value = api.get("/api/agents").await.json().await.unwrap();
        let mut voices = list.as_array().unwrap().iter().map(|agent| &agent["voice"]);
        assert!(voices.any(|voice| *voice == chosen));
    }
}

/// A whole conversation with voices, from the switch to the speakers.
#[tokio::test]
async fn voi_05_voi_08_agents_speak_in_a_conversation() {
    let (api, pretend, speakers) = start(PretendVoices::here()).await;
    let mut choices: Value = api.get("/api/settings").await.json().await.unwrap();
    choices["voice_speed"] = json!("1.5");
    let saved = api.request(Method::PUT, "/api/settings").json(&choices);
    assert_eq!(saved.send().await.unwrap().status(), StatusCode::NO_CONTENT);

    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["voices"] = json!(true);
    new["settings"]["turn_limit"] = json!(2);
    let session = api.create(new).await;
    assert!(session.settings.voices);
    let mut stream = api.watch(session.id, 0).await;
    // Too late, or for a turn that never was: nothing happens.
    api.done(&path(session.id, "/skip"), json!({ "turn": 99 }))
        .await;
    api.done(&path(session.id, "/start"), json!(null)).await;

    let mut sentences = Vec::new();
    let mut messages = 0;
    while let Some(update) = stream.next().await {
        match update {
            Update::Sentence {
                agent,
                text,
                loudness,
                unspoken,
                ..
            } => {
                assert!(loudness.iter().all(|one| *one > 0) && !loudness.is_empty());
                assert!(unspoken.is_empty());
                sentences.push((agent, text));
            }
            Update::Text { .. } => panic!("it was spoken"),
            Update::Event { event } => {
                messages += usize::from(matches!(
                    event.payload,
                    EventPayload::MessageCommitted { .. }
                ));
            }
            _ => {}
        }
    }
    let [sam, riya] = [0, 1].map(|seat| session.agents[seat].id);
    assert_eq!(sentences, [(sam, "Tea".into()), (riya, "Tea".into())]);
    assert_eq!(messages, 2);
    assert_eq!(*pretend.speed.lock().unwrap(), Speed::Fastest);
    let voices = [0, 1].map(|seat| session.agents[seat].voice);
    let said: Vec<Voice> = pretend
        .said
        .lock()
        .unwrap()
        .iter()
        .map(|(voice, _)| *voice)
        .collect();
    assert_eq!(said, voices);
    // Each from their own side.
    let told = speakers.told();
    let sides = told.iter().filter_map(|told| match told {
        Told::Say(spoken) => Some(spoken.from),
        _ => None,
    });
    let sides: Vec<_> = sides.collect();
    assert_eq!(sides, [side_of(0, 2), side_of(1, 2)]);
    assert_eq!(told.last(), Some(&Told::Silence(session.id)));
}

/// Two voices are never heard at once.
#[tokio::test]
async fn voi_01_no_sample_is_played_while_a_conversation_speaks() {
    let (api, _, speakers) = start(PretendVoices::here()).await;
    let mut new = new_session(&["Sam", "Riya"]);
    new["settings"]["voices"] = json!(true);
    new["settings"]["floor_policy"] = json!("user_picks");
    let session = api.create(new).await;
    api.done(&path(session.id, "/start"), json!(null)).await;
    let first = json!({ "agent": session.agents[0].id });
    api.done(&path(session.id, "/floor"), first).await;
    let speaks = async {
        while !speakers
            .told()
            .iter()
            .any(|told| matches!(told, Told::Say(_)))
        {
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(10), speaks).await.unwrap();
    let refused = api.post(SAMPLE, json!({ "voice": "kokoro/am_puck" })).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::SomebodySpeaks);
    api.done(&path(session.id, "/stop"), json!(null)).await;
    api.done(SAMPLE, json!({ "voice": "kokoro/am_puck" })).await;
}

/// An app with a keychain, and with a pretended Google.
struct WithGoogle {
    api: Api,
    google: Arc<PretendCloud>,
    keychain: Arc<Notebook>,
    speakers: Arc<PretendSpeakers>,
}

impl WithGoogle {
    async fn start() -> WithGoogle {
        let google = Arc::new(PretendCloud::default());
        let keychain = Arc::new(Notebook::default());
        let speakers = Arc::new(PretendSpeakers::default());
        let mocks = Mocks {
            reply: says("Tea"),
            times: 1,
        };
        let api = Api::start(Options {
            cloud_voices: google.clone(),
            secrets: keychain.clone(),
            speakers: speakers.clone(),
            ..options(Arc::new(MemoryStore::default()), Arc::new(mocks))
        });
        let api = api.await;
        speakers.told(); // the volume
        WithGoogle {
            api,
            google,
            keychain,
            speakers,
        }
    }

    async fn add_gemini(&self) -> ProviderView {
        let added = self.api.post("/api/providers", gemini("test-SECRET-1"));
        let added = added.await;
        assert_eq!(added.status(), StatusCode::CREATED);
        added.json().await.unwrap()
    }

    fn opened(&self) -> usize {
        self.google.opened.load(Ordering::Relaxed)
    }
}

fn gemini(key: &str) -> Value {
    json!({ "kind": "gemini", "label": "My Gemini", "address": null, "key": key })
}

fn kore() -> Value {
    json!({ "voice": "gemini/Kore" })
}

/// Without a key nothing can be sent, and the voices on this computer are not needed.
#[tokio::test]
async fn voi_02_google_speaks_with_the_key_of_the_saved_gemini() {
    let desk = WithGoogle::start().await;
    assert!(!voices(&desk.api).await.has_google_key);
    let refused = problem(desk.api.post(SAMPLE, kore()).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::NoVoices);
    assert!(refused.message.contains("Add it in Settings"));

    desk.add_gemini().await;
    let now = voices(&desk.api).await;
    assert_eq!((now.has_google_key, now.are_here), (true, false));
    assert_eq!(desk.opened(), 0, "the key is read only for a voice");
    for _ in 0..2 {
        desk.api.done(SAMPLE, kore()).await;
        let sound = PretendVoices::sound(Voice::GeminiKore);
        assert_eq!(desk.speakers.told(), [Told::Try(sound)]);
    }
    assert_eq!(desk.opened(), 1);
}

/// A key that the user has replaced or deleted must not be used any more.
#[tokio::test]
async fn sec_01_a_changed_or_deleted_key_counts_at_once() {
    let desk = WithGoogle::start().await;
    let provider = desk.add_gemini().await;
    desk.api.done(SAMPLE, kore()).await;
    let path = format!("/api/providers/{}", provider.id);
    let change = desk.api.request(Method::PATCH, &path);
    let changed = change.json(&gemini("test-SECRET-2")).send().await.unwrap();
    assert_eq!(changed.status(), StatusCode::OK);
    desk.api.done(SAMPLE, kore()).await;
    assert_eq!(desk.opened(), 2, "with the new key");

    let deleted = desk
        .api
        .request(Method::DELETE, &path)
        .send()
        .await
        .unwrap();
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let refused = problem(desk.api.post(SAMPLE, kore()).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::NoVoices);
    assert_eq!(desk.google.voices.said.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn voi_07_a_locked_keychain_is_told() {
    let desk = WithGoogle::start().await;
    desk.add_gemini().await;
    desk.keychain.broken.store(true, Ordering::Relaxed);
    let refused = problem(desk.api.post(SAMPLE, kore()).await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::VoiceFailed);
    assert_eq!(refused.message, "The key for Google Gemini cannot be read.");
    desk.keychain.broken.store(false, Ordering::Relaxed);
    desk.api.done(SAMPLE, kore()).await;
}

/// Everything that a conversation with one voice of Google shows the page.
async fn talk_with_kore(desk: &WithGoogle) -> (AgentId, Vec<Update>) {
    let mut new = new_session(&["Sam", "Riya"]);
    new["agents"][0]["voice"] = json!("gemini/Kore");
    new["settings"]["voices"] = json!(true);
    new["settings"]["turn_limit"] = json!(2);
    let session = desk.api.create(new).await;
    let mut stream = desk.api.watch(session.id, 0).await;
    let start = path(session.id, "/start");
    desk.api.done(&start, json!(null)).await;
    let mut updates = Vec::new();
    while let Some(update) = stream.next().await {
        updates.push(update);
    }
    (session.agents[0].id, updates)
}

#[tokio::test]
async fn run_09_a_conversation_shows_what_google_costs() {
    let desk = WithGoogle::start().await;
    desk.add_gemini().await;
    let (sam, updates) = talk_with_kore(&desk).await;
    let paid = updates.iter().filter_map(|update| match update {
        Update::Event { event } => match &event.payload {
            EventPayload::UsageRecorded {
                agent,
                model,
                cost_micros,
                ..
            } if model == "pretend-voice" => Some((*agent, *cost_micros)),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(paid.collect::<Vec<_>>(), [(Some(sam), Some(5))]);
    let heard = updates
        .iter()
        .filter(|update| matches!(update, Update::Sentence { .. }));
    assert_eq!(heard.count(), 1, "the voice of Riya is not downloaded");
}

/// The page can say why, and nobody else speaks instead.
#[tokio::test]
async fn voi_07_without_a_key_the_page_is_told_why_it_is_only_text() {
    let desk = WithGoogle::start().await;
    let (sam, updates) = talk_with_kore(&desk).await;
    let failed = updates.iter().filter_map(|update| match update {
        Update::VoiceFailed { agent, why, .. } => Some((*agent, why.as_str())),
        _ => None,
    });
    let why = "Google's voices need the key of Google Gemini. Add it in Settings.";
    assert_eq!(failed.collect::<Vec<_>>(), [(sam, why)]);
    assert!(
        !updates
            .iter()
            .any(|one| matches!(one, Update::Sentence { .. }))
    );
}
