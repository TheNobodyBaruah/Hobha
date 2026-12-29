//! The voices of the agents: their download, and trying them out (VOI-01, VOI-02).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_domain::{Avatar, Speed, Voice};
use hobha_voice::{LocalVoices, Speech, VoiceProblem};
use tokio::sync::watch;

use crate::api::{App, Body, Done};
use crate::closed;
use crate::problem::{Problem, Reason};
use crate::wire::{SampleRequest, VoiceView, VoicesView};

/// What a voice says when the user tries it. It is always the same, so this address cannot read anything else aloud.
const SAMPLE: &str =
    "Hello! I see it differently. Give me one good example, and I will change my mind.";

// The mixer takes the sound as the voices make it.
const _: () = assert!(hobha_voice::RATE == hobha_media::VOICE_RATE);

pub struct Voices {
    local: Arc<dyn LocalVoices>,
    status: Mutex<Status>,
    /// What the user chose. It counts from the next sentence on.
    speed: Mutex<Speed>,
    /// How many samples were asked for. Only the last one is heard.
    asked: AtomicU64,
    /// One at a time. Whoever waits here for longer than the next one, is not calculated at all.
    speaking: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Status {
    /// How many bytes have been downloaded, while that goes on.
    so_far: Option<u64>,
    problem: Option<VoiceProblem>,
}

impl Voices {
    pub fn new(local: Arc<dyn LocalVoices>) -> Voices {
        Voices {
            local,
            status: Mutex::default(),
            speed: Mutex::default(),
            asked: AtomicU64::default(),
            speaking: tokio::sync::Mutex::default(),
        }
    }

    pub fn set(&self, speed: Speed) {
        *self.speed.lock().unwrap() = speed;
    }

    async fn download(self: Arc<Self>, closing: watch::Receiver<bool>) {
        let so_far = |bytes| self.status.lock().unwrap().so_far = Some(bytes);
        let result = tokio::select! {
            result = self.local.download(&so_far) => result,
            () = closed(closing) => return,
        };
        let mut status = self.status.lock().unwrap();
        status.so_far = None;
        status.problem = result.err();
        if let Some(problem) = &status.problem {
            eprintln!("The voices were not downloaded: {problem}");
        }
    }
}

/// For the conversations.
#[async_trait::async_trait]
impl hobha_orchestrator::Voices for Voices {
    fn are_here(&self) -> bool {
        self.local.are_here()
    }

    async fn speak(&self, text: &str, voice: Voice) -> Result<Speech, VoiceProblem> {
        let speed = *self.speed.lock().unwrap();
        self.local.speak(text, voice, speed).await
    }
}

pub async fn read_voices(State(rooms): App) -> Json<VoicesView> {
    let voices = &rooms.voices;
    let status = voices.status.lock().unwrap();
    let all = Avatar::ALL.map(|avatar| {
        let voice = avatar.usual_voice();
        VoiceView {
            voice,
            name: format!("{voice:?}"),
            about: about(voice).to_owned(),
            usual_for: avatar,
        }
    });
    Json(VoicesView {
        are_here: voices.local.are_here(),
        size: voices.local.size(),
        so_far: status.so_far,
        problem: status
            .problem
            .as_ref()
            .map(|problem| problem.message.to_owned()),
        voices: all.into(),
    })
}

fn about(voice: Voice) -> &'static str {
    match voice {
        Voice::Heart | Voice::Bella | Voice::Nicole | Voice::Aoede | Voice::Kore | Voice::Sarah => {
            "American woman"
        }
        Voice::Emma => "British woman",
        Voice::Fenrir | Voice::Michael | Voice::Puck => "American man",
    }
}

/// The user agreed to the download.
pub async fn get_voices(State(rooms): App) -> StatusCode {
    let voices = &rooms.voices;
    let mut status = voices.status.lock().unwrap();
    if status.so_far.is_none() && !voices.local.are_here() {
        status.problem = None;
        status.so_far = Some(0);
        tokio::spawn(voices.clone().download(rooms.closing()));
    }
    StatusCode::NO_CONTENT
}

/// Answers when the voice begins to speak, or when another one was asked for meanwhile.
pub async fn try_voice(State(rooms): App, Body(request): Body<SampleRequest>) -> Done {
    let voices = &rooms.voices;
    if !voices.local.are_here() {
        return Err(Problem::new(
            Reason::NoVoices,
            "The voices are not on this computer yet. Download them in Settings.",
        ));
    }
    let settings = rooms.store.app_settings().await?;
    if settings.muted || settings.volume == 0 {
        return Err(Problem::new(
            Reason::Muted,
            "The sound of Hobha is off, so you would hear nothing. Volume and “Mute” are in Settings.",
        ));
    }
    if rooms.heard.somebody_speaks() {
        return Err(Problem::new(
            Reason::SomebodySpeaks,
            "An agent is speaking in a conversation. Pause it first, and then try the voice.",
        ));
    }
    let number = voices.asked.fetch_add(1, Ordering::Relaxed) + 1;
    let is_last = || voices.asked.load(Ordering::Relaxed) == number;
    let _others_wait = voices.speaking.lock().await;
    if is_last() {
        let speech = hobha_orchestrator::Voices::speak(&**voices, SAMPLE, request.voice).await;
        let speech = speech.map_err(|problem| {
            eprintln!("A voice did not speak: {problem}");
            Problem::new(Reason::VoiceFailed, problem.message)
        })?;
        // Somebody may have begun while it was calculated.
        if is_last() && !rooms.heard.somebody_speaks() {
            rooms.speakers.try_voice(speech.sound);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
