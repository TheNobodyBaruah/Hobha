//! The voices of the agents (VOI-01, VOI-02): the choice, the download and the samples.

mod common;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::*;
use hobha_domain::Voice;
use hobha_server::*;
use hobha_testkit::{MemoryStore, PretendVoices};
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
    let ten = voices(&api).await.voices;
    let names: HashSet<&str> = ten.iter().map(|one| one.name.as_str()).collect();
    let creatures: HashSet<_> = ten.iter().map(|one| one.usual_for).collect();
    assert_eq!((names.len(), creatures.len()), (10, 10));
    for one in &ten {
        assert_eq!(one.voice, one.usual_for.usual_voice());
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
