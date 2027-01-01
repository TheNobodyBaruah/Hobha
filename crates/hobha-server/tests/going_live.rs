//! Going live with a pretended recorder (LIV-01 to LIV-08). What is really sent is tested in `hobha-media`.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::{env, fs};

use common::*;
use hobha_domain::*;
use hobha_media::{Link, RecordProblem, Why};
use hobha_server::*;
use hobha_store::{EventStore, Recordings};
use hobha_testkit::{MemoryStore, MockReply, Notebook, PretendRecorder};
use reqwest::{Method, Response, StatusCode};
use serde_json::json;
use tokio::time::sleep;
use uuid::Uuid;

const KEY: &str = "test-SECR-ETke-yabc-defg";
const ADDRESS: &str = "rtmps://a.rtmps.youtube.com/live2";

/// Where the videos go. Deleted at the end.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Trial {
    api: Api,
    store: Arc<MemoryStore>,
    recorder: Arc<PretendRecorder>,
    folder: Folder,
}

impl Trial {
    async fn new() -> Trial {
        Trial::with(hangs("Tea is")).await
    }

    async fn with(reply: MockReply) -> Trial {
        let store = Arc::new(MemoryStore::default());
        let recorder = Arc::new(PretendRecorder::default());
        let folder = Folder(env::temp_dir().join(format!("hobha-live-{}", Uuid::new_v4())));
        let mocks = Mocks { reply, times: 99 };
        let options = Options {
            secrets: Arc::new(Notebook::default()),
            recorder: recorder.clone(),
            recordings: store.clone(),
            videos: folder.0.clone(),
            ..options(store.clone(), Arc::new(mocks))
        };
        let trial = Trial {
            api: Api::start(options).await,
            store,
            recorder,
            folder,
        };
        let choices = json!({ "address": ADDRESS, "key": KEY, "size": "p720", "delayed": true });
        let saved = trial.api.request(Method::PUT, "/api/stream").json(&choices);
        assert_eq!(saved.send().await.unwrap().status(), StatusCode::OK);
        trial
    }

    /// A conversation that goes on until somebody stops it.
    async fn talk(&self) -> SessionId {
        let id = self.api.create(new_session(&["Sam", "Riya"])).await.id;
        self.api.done(&path(id, "/start"), json!(null)).await;
        id
    }

    async fn asks(&self, id: SessionId, record: bool) -> Response {
        let asked = json!({ "session": id, "record": record, "looked": true });
        self.api.post("/api/stream/start", asked).await
    }

    async fn live(&self, id: SessionId, record: bool) -> RunningView {
        let answer = self.asks(id, record).await;
        assert_eq!(answer.status(), StatusCode::OK);
        let view: RecorderView = answer.json().await.unwrap();
        view.running.expect("it is on air")
    }

    async fn refused(&self, id: SessionId) -> Reason {
        problem(self.asks(id, false).await, StatusCode::CONFLICT)
            .await
            .reason
    }

    async fn post(&self, address: &str) -> RecorderView {
        let answer = self.api.post(address, json!(null)).await;
        assert_eq!(answer.status(), StatusCode::OK);
        answer.json().await.unwrap()
    }

    async fn record(&self, id: SessionId) -> Response {
        let asked = json!({ "session": id });
        self.api.post("/api/recordings/start", asked).await
    }

    async fn now(&self) -> RecorderView {
        self.api.get("/api/recordings").await.json().await.unwrap()
    }

    async fn until(&self, is_so: impl Fn(&RecorderView) -> bool) -> RecorderView {
        for _ in 0..1500 {
            let now = self.now().await;
            if is_so(&now) {
                return now;
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("it did not happen: {:?}", self.now().await);
    }

    async fn finished(&self) -> RecorderView {
        self.until(|now| now.running.is_none() && now.finishing == 0)
            .await
    }

    async fn post_hold(&self) -> Held {
        let asked = self.api.post("/api/recordings/holding-screen", json!(null));
        asked.await.json().await.unwrap()
    }

    async fn hold(&self) -> RunningView {
        self.post_hold().await.recorder.running.unwrap()
    }

    fn files(&self) -> usize {
        fs::read_dir(&self.folder.0).map_or(0, Iterator::count)
    }
}

#[tokio::test]
async fn liv_03_a_stream_begins_only_after_the_user_has_looked_and_with_everything_it_needs() {
    let trial = Trial::new().await;
    let draft = trial.api.create(new_session(&["Sam", "Riya"])).await.id;
    assert_eq!(trial.refused(draft).await, Reason::NotStarted);
    let id = trial.talk().await;
    let not_looked = json!({ "session": id, "record": false, "looked": false });
    let refused = trial.api.post("/api/stream/start", not_looked).await;
    let refused = problem(refused, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::NotLooked);
    assert_eq!(trial.recorder.did(), [""; 0]);

    let running = trial.live(id, false).await;
    assert_eq!((running.session, running.records), (id, false));
    let live = running.live.unwrap();
    assert!(live.delayed && !live.rests && !live.ends);
    assert_eq!((live.link, live.speed), (StreamLink::Good, 14_000));
    {
        // What the user has chosen, and the key from the keychain.
        let target = trial.recorder.target.lock().unwrap();
        let target = target.as_ref().unwrap();
        assert_eq!(target.key.expose(), KEY);
        assert_eq!(target.address.to_string(), ADDRESS);
        assert!(target.small && target.delayed);
    }
    // SEC-01
    let said = trial.api.get("/api/recordings").await.text().await.unwrap();
    assert!(!said.contains("SECR"), "{said}");
    assert_eq!(trial.refused(id).await, Reason::AlreadyLive);
    assert_eq!(trial.files(), 0, "nobody wanted a video");

    let ending = trial.post("/api/stream/end").await;
    assert!(ending.running.is_none_or(|now| now.live.unwrap().ends));
    let over = trial.finished().await;
    assert_eq!((over.stream_broke, over.last), (None, None));
    assert_eq!(trial.recorder.did(), ["go live", "end"]);
    // Nothing is on air, and that is no error.
    trial.post("/api/stream/end").await;
    trial.post("/api/stream/try-again").await;
}

#[tokio::test]
async fn liv_01_without_a_key_nothing_begins_and_a_recording_goes_on() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    assert_eq!(trial.record(id).await.status(), StatusCode::OK);
    let gone = trial.api.request(Method::DELETE, "/api/stream/key").send();
    assert_eq!(gone.await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(trial.refused(id).await, Reason::NoStreamKey);
    assert_eq!(trial.recorder.did(), ["start"]);
    assert!(trial.now().await.running.unwrap().records);
}

#[tokio::test]
async fn liv_04_a_recording_ends_and_a_new_one_begins_together_with_the_stream() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.record(id).await;
    let running = trial.live(id, false).await;
    assert!(running.records && running.live.is_some());
    trial
        .until(|now| now.finishing == 0 && now.running.is_some())
        .await;
    let did = trial.recorder.did();
    let wanted = ["start", "stop", "go live", "record"];
    let without: Vec<_> = did.into_iter().filter(|did| *did != "convert").collect();
    assert_eq!(without, wanted);

    // The recording can end and begin again, and the stream goes on.
    let second = trial.record(id).await;
    let second = problem(second, StatusCode::CONFLICT).await;
    assert_eq!(second.reason, Reason::AlreadyRecording);
    let stopped = trial.post("/api/recordings/stop").await.running.unwrap();
    assert!(!stopped.records && stopped.live.is_some());
    assert_eq!(stopped.id, running.id, "for the page it is the same stream");
    assert_eq!(trial.record(id).await.status(), StatusCode::OK);
    assert!(trial.now().await.running.unwrap().records);
    trial.post("/api/stream/end").await;
    trial.finished().await;
    let videos = trial.api.view(id).await.recordings;
    assert_eq!((videos.len(), trial.files()), (3, 3));
    assert!(videos.iter().all(|video| video.state == VideoState::Ready));
}

#[tokio::test]
async fn liv_04_a_stream_that_does_not_begin_leaves_the_recording_going() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.record(id).await;
    *trial.recorder.refuses_streams.lock().unwrap() = Some(RecordProblem::Video("x".into()));
    assert_eq!(trial.refused(id).await, Reason::RecordingFailed);
    let now = trial.now().await.running.unwrap();
    assert!(now.records && now.live.is_none());

    // And the other way round: a full disk does not stop a stream.
    trial.post("/api/recordings/stop").await;
    *trial.recorder.refuses_streams.lock().unwrap() = None;
    *trial.recorder.refuses.lock().unwrap() = Some(RecordProblem::NoSpace);
    let running = trial.live(id, true).await;
    assert!(!running.records);
    assert!(running.live.unwrap().no_video.is_some());
}

/// A stream begins with a new table, and that one knows nothing of a holding screen from before.
#[tokio::test]
async fn liv_07_going_live_does_not_end_the_holding_screen() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.record(id).await;
    trial.hold().await;
    assert_eq!(trial.refused(id).await, Reason::StillHeld);
    let now = trial.now().await.running.unwrap();
    assert!(now.records && now.live.is_none() && now.holding.is_some());
    assert_eq!(trial.recorder.did(), ["start", "hold", "cover"]);
}

#[tokio::test]
async fn liv_07_the_holding_screen_counts_also_while_a_stream_is_being_made() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    let hold = async || {
        sleep(Duration::from_millis(400)).await;
        trial.post_hold().await;
    };
    *trial.recorder.shared.takes.lock().unwrap() = Duration::from_millis(800);
    let (live, ()) = tokio::join!(trial.live(id, false), hold());
    assert!(live.holding.is_some_and(|holding| !holding.returns));
    assert_eq!(trial.recorder.did(), ["go live", "hold", "cover"]);
    trial.post("/api/stream/end").await;
    trial.finished().await;

    // The stream fails, and the recording from before goes on.
    *trial.recorder.shared.takes.lock().unwrap() = Duration::ZERO;
    trial.record(id).await;
    *trial.recorder.shared.takes.lock().unwrap() = Duration::from_millis(300);
    *trial.recorder.refuses_streams.lock().unwrap() = Some(RecordProblem::Video("x".into()));
    let (why, ()) = tokio::join!(trial.refused(id), hold());
    assert_eq!(why, Reason::RecordingFailed);
    let now = trial.now().await.running.unwrap();
    assert!(now.records && now.holding.is_some());
}

/// LIV-08, and REC-05: each of both can fail alone.
#[tokio::test]
async fn liv_08_the_user_hears_what_is_wrong_and_the_conversation_goes_on() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.live(id, true).await;
    *trial.recorder.shared.link.lock().unwrap() = Some(Link::Lost("No internet".into()));
    let live = trial.now().await.running.unwrap().live.unwrap();
    assert_eq!(
        (live.link, live.why.as_deref()),
        (StreamLink::Lost, Some("No internet"))
    );
    let _ = trial.recorder.did();
    trial.post("/api/stream/try-again").await;
    assert_eq!(trial.recorder.did(), ["try again"]);

    *trial.recorder.shared.breaks.lock().unwrap() = Some(Why::DiskFull);
    let now = trial.until(|now| now.last.is_some()).await;
    assert!(now.last.unwrap().problem.unwrap().contains("disk"));
    assert!(now.running.unwrap().live.is_some(), "the stream goes on");

    *trial.recorder.shared.stream_breaks.lock().unwrap() = Some("the encoder".into());
    let over = trial.finished().await;
    assert!(over.stream_broke.is_some());
    assert_eq!(trial.api.view(id).await.status, SessionStatus::Running);
}

/// Three short messages and one of the user are on their way to the viewers when the user clicks.
#[tokio::test]
async fn liv_07_a_cut_hides_everything_that_was_not_sent_yet() {
    for unsent in [0, 60] {
        // Short messages, one after the other.
        let trial = Trial::with(MockReply {
            word_time: Duration::from_millis(200),
            ..says("Tea is good")
        })
        .await;
        let id = trial.talk().await;
        trial.live(id, false).await;
        *trial.recorder.shared.unsent.lock().unwrap() = Duration::from_secs(unsent);
        for text in ["One", "My address", "Three"] {
            let mut stream = trial.api.watch(id, 0).await;
            let said = json!({ "text": text, "to": null });
            trial.api.done(&path(id, "/messages"), said).await;
            let is_it = |update: &Update| matches!(update, Update::Event { event } if matches!(&event.payload, EventPayload::MessageCommitted { text: words, .. } if words == text));
            stream.wait_for(is_it).await;
            sleep(Duration::from_millis(1100)).await;
        }
        let events = trial.store.events(id).await.unwrap();
        let mine = |event: &&Event| {
            matches!(
                event.payload,
                EventPayload::MessageCommitted {
                    author: Author::User,
                    ..
                }
            )
        };
        let mine: Vec<Seq> = events.iter().filter(mine).map(|event| event.seq).collect();
        assert_eq!(mine.len(), 3);
        let held = trial.hold().await;
        assert!(held.holding.is_some());
        let hidden = held.hidden[0];
        assert_eq!(hidden.from <= mine[0], unsent > 0, "{hidden:?} {mine:?}");
        let saved = trial.store.held_back(id).await.unwrap();
        assert_eq!(saved[0].from, hidden.from);
    }
}

/// The last words are not taken back, and nothing but a click ends the stream.
#[tokio::test]
async fn liv_03_after_the_conversation_the_holding_screen_stays_until_the_user_ends_the_stream() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.live(id, true).await;
    trial.api.done(&path(id, "/stop"), json!(null)).await;
    let rests = |now: &RecorderView| {
        now.running
            .as_ref()
            .is_some_and(|now| now.live.as_ref().unwrap().rests && !now.records)
    };
    trial.until(rests).await;
    let did = trial.recorder.did();
    assert_eq!(did[..2], ["go live", "record"]);
    assert!(did.contains(&"rest") && did.contains(&"stop"));
    assert!(!did.contains(&"hold") && !did.contains(&"end"), "{did:?}");

    // The user can still take back the end of it. But the way back never shows the window again.
    let number = trial.hold().await.holding.unwrap().number;
    let back = json!({ "number": number, "thoughts": false });
    let back = trial.api.post("/api/recordings/come-back", back).await;
    assert_eq!(back.status(), StatusCode::OK);
    trial
        .until(|now| now.running.as_ref().unwrap().holding.is_none())
        .await;
    assert!(!trial.recorder.did().contains(&"come back"));

    // One conversation in one stream.
    let next = trial.talk().await;
    assert_eq!(trial.refused(next).await, Reason::AlreadyLive);
    let recorded = problem(trial.record(next).await, StatusCode::CONFLICT).await;
    assert_eq!(recorded.reason, Reason::AlreadyLive);
    let same = problem(trial.record(id).await, StatusCode::CONFLICT).await;
    assert_eq!(same.reason, Reason::Over);
    trial.post("/api/stream/end").await;
    trial.finished().await;
    trial.live(next, false).await;
}

#[tokio::test]
async fn liv_03_closing_hobha_ends_the_stream_at_once_and_keeps_the_video() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.live(id, true).await;
    let (recorder, store) = (trial.recorder.clone(), trial.store.clone());
    trial.api.server.shutdown().await;
    let did = recorder.did();
    assert!(
        did.contains(&"end at once") && did.contains(&"stop"),
        "{did:?}"
    );
    let saved = store.recordings_of(id).await.unwrap();
    assert!(saved.len() == 1 && saved[0].ended_at.is_some());
}

#[tokio::test]
async fn hist_08_a_conversation_that_is_streamed_cannot_be_deleted() {
    let trial = Trial::new().await;
    let id = trial.talk().await;
    trial.live(id, false).await;
    trial.api.done(&path(id, "/stop"), json!(null)).await;
    trial
        .until(|now| now.running.as_ref().unwrap().live.as_ref().unwrap().rests)
        .await;
    let delete = async || {
        let asked = trial.api.request(Method::DELETE, &path(id, "")).send();
        asked.await.unwrap()
    };
    let refused = problem(delete().await, StatusCode::CONFLICT).await;
    assert_eq!(refused.reason, Reason::StillRecording);
    trial.post("/api/stream/end").await;
    trial.finished().await;
    assert_eq!(delete().await.status(), StatusCode::NO_CONTENT);
}
