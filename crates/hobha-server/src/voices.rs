//! The voices of the agents: their download, those of Google, and trying them out (VOI-01, VOI-02).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_domain::{Avatar, Speed, Voice};
use hobha_store::{ProviderKind, SavedItems, SavedProvider, Secrets, StoreError};
use hobha_voice::{CloudVoices, LocalVoices, Speech, SpeechSynth, VoiceProblem};
use tokio::sync::{MutexGuard, watch};
use tokio::time::Instant;

use crate::api::{App, Body, Done};
use crate::closed;
use crate::models::read_key;
use crate::problem::{Problem, Reason};
use crate::wire::{SampleRequest, VoiceView, VoicesView};

/// What a voice says when the user tries it. It is always the same, so this address cannot read anything else aloud.
const SAMPLE: &str =
    "Hello! I see it differently. Give me one good example, and I will change my mind.";

/// Without a key, no voice of Google can speak.
const NO_KEY: &str = "Google's voices need the key of Google Gemini. Add it in Settings.";
/// The keychain may ask the user something first.
const KEYCHAIN_LIMIT: Duration = Duration::from_secs(30);

// The mixer takes the sound as the voices make it.
const _: () = assert!(hobha_voice::RATE == hobha_media::VOICE_RATE);

pub struct Voices {
    local: Arc<dyn LocalVoices>,
    cloud: Arc<dyn CloudVoices>,
    saved: Arc<dyn SavedItems>,
    secrets: Arc<dyn Secrets>,
    /// Google's voices with the key of the user, once somebody has needed them.
    google: tokio::sync::Mutex<Option<Arc<dyn SpeechSynth>>>,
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
    pub fn new(
        local: Arc<dyn LocalVoices>,
        cloud: Arc<dyn CloudVoices>,
        saved: Arc<dyn SavedItems>,
        secrets: Arc<dyn Secrets>,
    ) -> Voices {
        Voices {
            local,
            cloud,
            saved,
            secrets,
            google: tokio::sync::Mutex::default(),
            status: Mutex::default(),
            speed: Mutex::default(),
            asked: AtomicU64::default(),
            speaking: tokio::sync::Mutex::default(),
        }
    }

    pub fn set(&self, speed: Speed) {
        *self.speed.lock().unwrap() = speed;
    }

    /// A provider or a key changes, so the old key must not be used any more. As long as the answer is kept, nobody can
    /// read a key for a voice.
    pub async fn forget_google(&self) -> MutexGuard<'_, Option<Arc<dyn SpeechSynth>>> {
        let mut google = self.google.lock().await;
        *google = None;
        google
    }

    /// The first saved provider whose key Google's voices can use.
    async fn gemini(&self) -> Result<Option<SavedProvider>, StoreError> {
        let mut providers = self.saved.providers().await?.into_iter();
        Ok(providers.find(|one| one.kind == ProviderKind::Gemini && one.key_name.is_some()))
    }

    /// The key is read only when a voice of Google is needed for the first time (SEC-01).
    async fn google(&self) -> Result<Arc<dyn SpeechSynth>, VoiceProblem> {
        let mut google = self.google.lock().await;
        if let Some(open) = &*google {
            return Ok(open.clone());
        }
        let problem = |message, details| VoiceProblem {
            message,
            details,
            try_again: false,
        };
        let provider = self.gemini().await;
        let provider = provider
            .map_err(|error| problem("The saved providers cannot be read.", error.to_string()))?;
        let name = provider.and_then(|provider| provider.key_name);
        let name = name.ok_or_else(|| problem(NO_KEY, "no saved provider has one".into()))?;
        let deadline = Instant::now() + KEYCHAIN_LIMIT;
        let key = read_key(&self.secrets, &name, deadline).await;
        let key = key.map_err(|why| problem("The key for Google Gemini cannot be read.", why))?;
        let open = self.cloud.open(key)?;
        *google = Some(open.clone());
        Ok(open)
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
    fn can_speak(&self, voice: Voice) -> bool {
        !voice.is_local() || self.local.are_here()
    }

    async fn speak(&self, text: &str, voice: Voice) -> Result<Speech, VoiceProblem> {
        let speed = *self.speed.lock().unwrap();
        if voice.is_local() {
            self.local.speak(text, voice, speed).await
        } else {
            self.google().await?.speak(text, voice, speed).await
        }
    }
}

pub async fn read_voices(State(rooms): App) -> Result<Json<VoicesView>, Problem> {
    let voices = &rooms.voices;
    let has_google_key = voices.gemini().await?.is_some();
    let status = voices.status.lock().unwrap();
    let view = |voice: Voice, usual_for| VoiceView {
        voice,
        name: voice.name(),
        about: about(voice).to_owned(),
        is_local: voice.is_local(),
        usual_for,
    };
    let local = Avatar::ALL.map(|avatar| view(avatar.usual_voice(), Some(avatar)));
    let google = Voice::GEMINI.map(|voice| view(voice, None));
    Ok(Json(VoicesView {
        are_here: voices.local.are_here(),
        size: voices.local.size(),
        so_far: status.so_far,
        problem: status
            .problem
            .as_ref()
            .map(|problem| problem.message.to_owned()),
        has_google_key,
        voices: local.into_iter().chain(google).collect(),
    }))
}

/// Google does not say which of its voices are men or women, so these are its own words.
fn about(voice: Voice) -> &'static str {
    match voice {
        Voice::Heart | Voice::Bella | Voice::Nicole | Voice::Aoede | Voice::Kore | Voice::Sarah => {
            "American woman"
        }
        Voice::Emma => "British woman",
        Voice::Fenrir | Voice::Michael | Voice::Puck => "American man",
        Voice::GeminiZephyr | Voice::GeminiAutonoe => "bright",
        Voice::GeminiPuck | Voice::GeminiLaomedeia => "upbeat",
        Voice::GeminiCharon | Voice::GeminiRasalgethi => "informative",
        Voice::GeminiKore | Voice::GeminiOrus | Voice::GeminiAlnilam => "firm",
        Voice::GeminiFenrir => "excitable",
        Voice::GeminiLeda => "youthful",
        Voice::GeminiAoede => "breezy",
        Voice::GeminiCallirrhoe | Voice::GeminiUmbriel => "easy-going",
        Voice::GeminiEnceladus => "breathy",
        Voice::GeminiIapetus | Voice::GeminiErinome => "clear",
        Voice::GeminiAlgieba | Voice::GeminiDespina => "smooth",
        Voice::GeminiAlgenib => "gravelly",
        Voice::GeminiAchernar => "soft",
        Voice::GeminiSchedar => "even",
        Voice::GeminiGacrux => "mature",
        Voice::GeminiPulcherrima => "forward",
        Voice::GeminiAchird => "friendly",
        Voice::GeminiZubenelgenubi => "casual",
        Voice::GeminiVindemiatrix => "gentle",
        Voice::GeminiSadachbia => "lively",
        Voice::GeminiSadaltager => "knowledgeable",
        Voice::GeminiSulafat => "warm",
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
    if !request.voice.is_local() && voices.gemini().await?.is_none() {
        return Err(Problem::new(Reason::NoVoices, NO_KEY));
    }
    if request.voice.is_local() && !voices.local.are_here() {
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
