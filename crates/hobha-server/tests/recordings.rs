//! Recording a conversation, with a pretended recorder. What is really in a video is tested in `hobha-media`.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use std::{env, fs};

use common::*;
use hobha_domain::*;
use hobha_media::{CaptureProblem, RecordProblem, Why};
use hobha_server::*;
use hobha_store::{EventStore, Recordings, SavedRecording};
use hobha_testkit::{MemoryStore, MockReply, PretendRecorder};
use reqwest::{Method, StatusCode};
use serde_json::json;
use tokio::time::sleep;
use uuid::Uuid;

/// Where the videos go. Deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        Folder(env::temp_dir().join(format!("hobha-videos-{}", Uuid::new_v4())))
    }

    /// The names of the files, sorted.
    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let mut names: Vec<_> = files
            .map(|file| file.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Trial {
    api: Api,
    store: Arc<MemoryStore>,
    recorder: Arc<PretendRecorder>,
}

impl Trial {
    async fn new(folder: &Folder) -> Trial {
        Trial::on(Arc::new(MemoryStore::default()), folder).await
    }

    async fn on(store: Arc<MemoryStore>, folder: &Folder) -> Trial {
        Trial::with(hangs("Tea is"), store.clone(), store, folder).await
    }

    /// `slow` is the same store, or one around it.
    async fn with(
        reply: MockReply,
        slow: Arc<dyn EventStore>,
        store: Arc<MemoryStore>,
        folder: &Folder,
    ) -> Trial {
        let recorder = Arc::new(PretendRecorder::default());
        let mocks = Mocks { reply, times: 9 };
        let options = Options {
            recorder: recorder.clone(),
            recordings: store.clone(),
            videos: folder.0.clone(),
            ..options(slow, Arc::new(mocks))
        };
        Trial {
            api: Api::start(options).await,
            store,
            recorder,
        }
    }

    /// A conversation that goes on until somebody stops it.
    async fn talk(&self) -> SessionId {
        let id = self.api.create(new_session(&["Sam", "Riya"])).await.id;
        self.api.done(&path(id, "/start"), json!(null)).await;
        id
    }

    async fn record(&self, id: SessionId) -> RecorderView {
        let asked = self
            .api
            .post("/api/recordings/start", json!({ "session": id }));
        let answer = asked.await;
        assert_eq!(answer.status(), StatusCode::OK);
        answer.json().await.unwrap()
    }

    async fn refused(&self, id: SessionId) -> Reason {
        let asked = self
            .api
            .post("/api/recordings/start", json!({ "session": id }));
        problem(asked.await, StatusCode::CONFLICT).await.reason
    }

    async fn now(&self) -> RecorderView {
        self.api.get("/api/recordings").await.json().await.unwrap()
    }

    async fn stop(&self) -> RecorderView {
        let answer = self.api.post("/api/recordings/stop", json!(null)).await;
        answer.json().await.unwrap()
    }

    async fn cover(&self) -> Covered {
        let answer = self.api.post("/api/recordings/cover", json!(null)).await;
        answer.json().await.unwrap()
    }

    async fn uncover(&self, Covered { ticket }: Covered) -> StatusCode {
        let body = json!({ "ticket": ticket });
        let answer = self.api.post("/api/recordings/uncover", body).await;
        answer.status()
    }

    async fn hold(&self) -> Held {
        let asked = self.api.post("/api/recordings/holding-screen", json!(null));
        asked.await.json().await.unwrap()
    }

    async fn come_back(&self, number: u64) -> reqwest::Response {
        let asked = json!({ "number": number, "thoughts": false });
        self.api.post("/api/recordings/come-back", asked).await
    }

    /// Until somebody has said something that is not over yet.
    async fn somebody_speaks(&self, id: SessionId) {
        let mut stream = self.api.watch(id, 0).await;
        while !matches!(
            stream.next().await.unwrap(),
            Update::Text { .. } | Update::Gap
        ) {}
        sleep(Duration::from_millis(100)).await; // the recording hears it in its own time
    }

    async fn delete(&self, id: SessionId, also: &str) -> reqwest::Response {
        let request = self.api.request(Method::DELETE, &path(id, also));
        request.send().await.unwrap()
    }

    /// Waits until this is so, but not for ever.
    async fn until(&self, is_so: impl Fn(&RecorderView) -> bool) -> RecorderView {
        // Usually at once. But a slow computer may need its time, above all after the scene of a shot.
        for _ in 0..1500 {
            let now = self.now().await;
            if is_so(&now) {
                return now;
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("it did not happen: {:?}", self.now().await);
    }

    async fn ended(&self, id: SessionId) {
        for _ in 0..500 {
            if self.api.view(id).await.status == SessionStatus::Ended {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
        panic!("the conversation does not end");
    }

    async fn finished(&self) -> RecorderView {
        self.until(|now| now.running.is_none() && now.finishing == 0)
            .await
    }
}

/// Requests can overtake each other. The page says "uncover", the user goes to Settings, and the page says "cover": then the
/// first request must not open the recording, however late it comes.
#[tokio::test]
async fn liv_06_a_late_uncover_never_opens_a_recording_that_was_covered_since() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    let before = trial.cover().await;
    trial.record(id).await;
    let late = trial.cover().await;
    let newest = trial.cover().await;
    for old in [before, late] {
        assert_eq!(trial.uncover(old).await, StatusCode::CONFLICT);
    }
    assert_eq!(trial.recorder.did(), ["start", "cover", "cover"]);
    assert_eq!(trial.uncover(newest).await, StatusCode::NO_CONTENT);
    assert_eq!(trial.recorder.did(), ["uncover"]);
}

/// A page that is loaded again does not know what the old one had said.
#[tokio::test]
async fn liv_06_a_page_that_opens_covers_the_recording() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    trial.record(trial.talk().await).await;
    let old = trial.cover().await;
    assert_eq!(trial.uncover(old).await, StatusCode::NO_CONTENT);
    trial.api.server.page_opens();
    assert_eq!(trial.recorder.did(), ["start", "cover", "uncover", "cover"]);
    assert_eq!(trial.uncover(old).await, StatusCode::CONFLICT);
}

/// Finishing a file can take seconds, and the last pictures are still written then.
#[tokio::test]
async fn liv_06_covering_works_while_the_recording_ends() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    trial.record(trial.talk().await).await;
    *trial.recorder.shared.takes.lock().unwrap() = Duration::from_millis(800);
    let (_, ()) = tokio::join!(trial.stop(), async {
        sleep(Duration::from_millis(200)).await;
        let asked = Instant::now();
        assert!(trial.now().await.running.is_some(), "it is not over yet");
        trial.cover().await;
        assert!(asked.elapsed() < Duration::from_millis(400));
    });
    assert_eq!(trial.recorder.did()[..3], ["start", "cover", "stop"]);
}

#[tokio::test]
async fn rec_02_a_recording_becomes_an_mp4_that_belongs_to_its_conversation() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    let begun = trial.record(id).await;
    let running = begun.running.unwrap();
    assert_eq!((running.session, running.seconds_left), (id, Some(7200)));
    let videos = trial.api.view(id).await.recordings;
    assert_eq!((videos.len(), videos[0].state), (1, VideoState::Unfinished));
    assert!(trial.api.server.video(running.id).await.is_err());

    let stopped = trial.stop().await;
    assert_eq!(stopped.running, None);
    let last = trial.finished().await.last.unwrap();
    assert_eq!((last.id, last.problem), (running.id, None));

    // The name says when it was and what it is about.
    let files = folder.files();
    assert_eq!(files.len(), 1);
    let (day, rest) = files[0].split_once(' ').unwrap();
    assert_eq!((day.len(), rest), (10, "Tea.mp4"));
    let answer = trial.api.get(&path(id, "")).await.text().await.unwrap();
    // SEC-07: the page cannot learn where anything is on this computer.
    assert!(!answer.contains("hobha-videos") && !answer.contains(".mp4"));
    let video = &trial.api.view(id).await.recordings[0];
    assert_eq!(video.state, VideoState::Ready);
    assert_eq!((video.length_ms, video.bytes), (Some(60_000), Some(8)));
    let file = trial.api.server.video(video.id).await.unwrap();
    assert_eq!(file, folder.0.join(&files[0]));

    // REC-03: the user can move it, and then Hobha says so.
    fs::remove_file(file).unwrap();
    let video = &trial.api.view(id).await.recordings[0];
    assert_eq!(video.state, VideoState::Missing);
    assert!(trial.api.server.video(video.id).await.is_err());
    // Nothing runs any more, and that is no error.
    assert_eq!(trial.stop().await.running, None);
}

#[tokio::test]
async fn rec_06_it_ends_by_itself_a_few_seconds_after_the_conversation() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    trial.record(id).await;
    // It goes on during a pause.
    trial.api.done(&path(id, "/pause"), json!(null)).await;
    assert_eq!(trial.refused(id).await, Reason::AlreadyRecording);
    trial.api.done(&path(id, "/stop"), json!(null)).await;
    let ended = Instant::now();
    sleep(Duration::from_secs(2)).await;
    assert!(trial.now().await.running.is_some());
    trial.finished().await;
    let seconds = ended.elapsed().as_secs_f64();
    assert!((4.5..7.0).contains(&seconds), "{seconds}");
    assert_eq!(trial.refused(id).await, Reason::Over);
}

/// The next conversation may begin while the last seconds of the one before are recorded.
#[tokio::test]
async fn rec_06_the_next_conversation_does_not_wait_for_those_seconds() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let first = trial.talk().await;
    trial.record(first).await;
    trial.api.done(&path(first, "/stop"), json!(null)).await;
    sleep(Duration::from_millis(1000)).await;
    let second = trial.talk().await;
    let begun = trial.record(second).await;
    assert_eq!(begun.running.unwrap().session, second);
    assert_eq!(trial.api.view(first).await.recordings.len(), 1);
}

#[tokio::test]
async fn rec_06_only_a_conversation_that_is_not_over_is_recorded() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    trial.api.done(&path(id, "/stop"), json!(null)).await;
    trial.ended(id).await;
    let agent = trial.api.view(id).await.agents[0].id;
    let address = path(id, "/aftertalks");
    let opened = trial.api.post(&address, json!({ "agent": agent }));
    let private: SessionView = opened.await.json().await.unwrap();
    assert_eq!(trial.refused(private.id).await, Reason::NotInAftertalk);
    let nobody = json!({ "session": Uuid::new_v4() });
    let unknown = trial.api.post("/api/recordings/start", nobody).await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    // A draft can be recorded, so that nothing of its beginning is missing.
    let draft = trial.api.create(new_session(&["Sam", "Riya"])).await.id;
    assert!(trial.record(draft).await.running.is_some());
}

#[tokio::test]
async fn rec_06_two_clicks_make_one_recording() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    *trial.recorder.shared.takes.lock().unwrap() = Duration::from_millis(300);
    let (_, second) = tokio::join!(trial.record(id), async {
        sleep(Duration::from_millis(100)).await;
        trial.refused(id).await
    });
    assert_eq!(second, Reason::AlreadyRecording);
    assert_eq!(trial.recorder.did(), ["start"]);
}

/// The page begins the recording before the conversation. If that cannot start, nothing is left behind.
#[tokio::test]
async fn rec_06_the_recording_of_a_conversation_that_never_began_is_thrown_away() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let draft = trial.api.create(new_session(&["Sam", "Riya"])).await.id;
    trial.record(draft).await;
    let discard = async || {
        let answer = trial.api.post("/api/recordings/discard", json!(null)).await;
        answer.json::<RecorderView>().await.unwrap()
    };
    let left = discard().await;
    assert_eq!((left.running, left.finishing, left.last), (None, 0, None));
    assert_eq!(folder.files(), [""; 0]);
    assert!(trial.api.view(draft).await.recordings.is_empty());

    // But a conversation that has begun keeps its video, whatever is asked for.
    let id = trial.talk().await;
    trial.record(id).await;
    discard().await;
    trial.finished().await;
    assert_eq!(folder.files().len(), 1);
    assert_eq!(trial.api.view(id).await.recordings.len(), 1);
}

/// REC-04, and REC-01 for Linux.
#[tokio::test]
async fn rec_04_it_says_why_it_cannot_record_and_can_try_again() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    let refuse = |problem| *trial.recorder.refuses.lock().unwrap() = problem;
    refuse(Some(CaptureProblem::NoPermission.into()));
    let asked = trial
        .api
        .post("/api/recordings/start", json!({ "session": id }));
    let answer = problem(asked.await, StatusCode::CONFLICT).await;
    assert_eq!(answer.reason, Reason::MayNotRecord);
    assert!(answer.message.contains("System Settings") && answer.message.contains("open it again"));
    refuse(Some(RecordProblem::NoSpace));
    assert_eq!(trial.refused(id).await, Reason::RecordingFailed);
    refuse(None);
    assert!(trial.record(id).await.running.is_some());
    trial.stop().await;
    trial.recorder.is_impossible.store(true, Ordering::Relaxed);
    assert!(!trial.now().await.is_possible);
    assert_eq!(trial.refused(id).await, Reason::CannotRecord);
}

#[tokio::test]
async fn rec_05_a_recording_that_ends_by_itself_says_why_and_is_saved() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    trial.record(id).await;
    *trial.recorder.shared.problem.lock().unwrap() = Some(CaptureProblem::Failed("x".into()));
    assert!(trial.now().await.running.unwrap().problem.is_some());
    *trial.recorder.shared.breaks.lock().unwrap() = Some(Why::DiskFull);
    let last = trial.finished().await.last.unwrap();
    assert!(last.problem.unwrap().contains("disk"));
    assert_eq!(trial.api.view(id).await.status, SessionStatus::Running);
    assert_eq!(folder.files().len(), 1);
}

/// Closing must not wait for a long conversion. The next start does it, and touches nothing that is not Hobha's.
#[tokio::test]
async fn rec_02_what_is_not_converted_when_hobha_ends_is_converted_at_the_next_start() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    let running = trial.record(id).await.running.unwrap();
    let (recorder, store) = (trial.recorder.clone(), trial.store.clone());
    trial.api.server.shutdown().await;
    let mut did = recorder.did();
    did.sort_unstable();
    assert_eq!(did, ["give up", "start", "stop"]);
    assert!(folder.files()[0].ends_with(".mkv"));
    let saved = store.recording(running.id).await.unwrap();
    assert!(saved.ended_at.is_some() && saved.is_unfinished());

    // This one was broken off by a crash, and that one is the user's own.
    let crashed = SavedRecording {
        id: Uuid::new_v4(),
        file: folder.0.join("crashed.mkv").to_string_lossy().into_owned(),
        started_at: saved.started_at - Duration::from_secs(100),
        ended_at: None,
        bytes: None,
        ..saved.clone()
    };
    store.add_recording(&crashed).await.unwrap();
    let lost = SavedRecording {
        id: Uuid::new_v4(),
        file: folder.0.join("moved.mkv").to_string_lossy().into_owned(),
        ..crashed.clone()
    };
    store.add_recording(&lost).await.unwrap();
    for name in ["crashed.mkv", "holiday.mkv"] {
        fs::write(folder.0.join(name), "pictures").unwrap();
    }

    let next = Trial::on(store.clone(), &folder).await;
    next.finished().await;
    let files = folder.files();
    assert_eq!(files.len(), 3);
    assert!(files[0].ends_with(".mp4"));
    assert_eq!(files[1..], ["crashed.mp4", "holiday.mkv"]);
    let videos = next.api.view(id).await.recordings;
    let states: Vec<_> = videos.iter().map(|video| video.state).collect();
    assert_eq!(
        states
            .iter()
            .filter(|state| **state == VideoState::Ready)
            .count(),
        2
    );
    assert_eq!(
        states
            .iter()
            .filter(|state| **state == VideoState::Missing)
            .count(),
        1
    );
    let crashed = store.recording(crashed.id).await.unwrap();
    let length = crashed.ended_at.unwrap() - crashed.started_at;
    assert!((99..200).contains(&length.num_seconds()), "{length}");
}

#[tokio::test]
async fn rec_02_a_video_that_cannot_be_converted_stays_an_mkv() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    trial.recorder.cannot_convert.store(true, Ordering::Relaxed);
    trial.record(id).await;
    trial.stop().await;
    let last = trial.finished().await.last.unwrap();
    assert!(last.problem.unwrap().contains("MKV"));
    let file = trial.api.server.video(last.id).await.unwrap();
    assert!(file.exists() && file.extension().is_some_and(|end| end == "mkv"));
}

#[tokio::test]
async fn rec_02_the_user_can_choose_another_folder() {
    let (folder, other) = (Folder::new(), Folder::new());
    let trial = Trial::new(&folder).await;
    let server = &trial.api.server;
    assert_eq!(server.videos_folder().await.unwrap(), folder.0);
    server.choose_videos_folder(&other.0).await.unwrap();
    assert_eq!(server.videos_folder().await.unwrap(), other.0);
    // The other choices, which are saved together, leave it as it is.
    let choices: AppChoices = trial.api.get("/api/settings").await.json().await.unwrap();
    let request = trial
        .api
        .request(Method::PUT, "/api/settings")
        .json(&choices);
    assert_eq!(
        request.send().await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    trial.record(trial.talk().await).await;
    trial.stop().await;
    trial.finished().await;
    assert_eq!((folder.files().len(), other.files().len()), (0, 1));
}

#[tokio::test]
async fn hist_08_videos_are_kept_unless_the_user_wants_them_gone() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let mut talks = Vec::new();
    for _ in 0..2 {
        // A draft can be deleted, but not while it is recorded.
        let id = trial.api.create(new_session(&["Sam", "Riya"])).await.id;
        let video = trial.record(id).await.running.unwrap().id;
        let refused = trial.delete(id, "").await;
        let refused = problem(refused, StatusCode::CONFLICT).await;
        assert_eq!(refused.reason, Reason::StillRecording);
        trial.stop().await;
        trial.finished().await;
        talks.push((id, video));
    }
    let [(kept, video), (gone, other)] = talks[..] else {
        panic!("two talks")
    };
    assert_eq!(folder.files().len(), 2);
    assert_eq!(
        trial.delete(kept, "").await.status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(folder.files().len(), 2);
    assert_eq!(trial.store.recording(video).await.unwrap().session, None);
    let wrong = trial.delete(gone, "?recordings=perhaps").await;
    assert_eq!(wrong.status(), StatusCode::BAD_REQUEST);
    let deleted = trial.delete(gone, "?recordings=true").await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert_eq!(folder.files().len(), 1);
    assert!(trial.store.recording(other).await.is_err());
    assert!(trial.store.session(gone).await.is_err());
}

fn holding(view: &RecorderView) -> Option<HoldingView> {
    view.running.as_ref().unwrap().holding
}

fn hidden(view: &RecorderView) -> Vec<HiddenView> {
    view.running.as_ref().unwrap().hidden.clone()
}

/// LIV-07: at once, and nothing opens it again before the user wants to come back and the speaker has finished.
#[tokio::test]
async fn liv_07_the_holding_screen_comes_at_once_and_goes_after_the_message() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.talk().await;
    trial.record(id).await;
    let before = trial.cover().await;
    trial.somebody_speaks(id).await;
    let _ = trial.recorder.did();
    let held = trial.hold().await;
    assert_eq!(trial.recorder.did(), ["hold", "cover"]);
    let screen = holding(&held.recorder).unwrap();
    assert!(!screen.returns);
    assert_eq!(hidden(&held.recorder)[0].to, None);
    assert_eq!(trial.uncover(before).await, StatusCode::CONFLICT);

    let back = trial.come_back(screen.number).await;
    assert_eq!(back.status(), StatusCode::OK);
    let back: Held = back.json().await.unwrap();
    assert!(back.ticket > held.ticket);
    assert!(holding(&back.recorder).unwrap().returns);
    // The page can say where the hidden part ends, before the video shows anything again.
    assert!(hidden(&back.recorder)[0].to.is_some());
    sleep(Duration::from_millis(300)).await;
    assert_eq!(
        trial.recorder.did(),
        ["cover"],
        "somebody is still speaking"
    );
    let ticket = back.ticket;
    assert_eq!(
        trial.uncover(Covered { ticket }).await,
        StatusCode::NO_CONTENT
    );
    trial.api.done(&path(id, "/stop"), json!(null)).await;
    trial.until(|now| holding(now).is_none()).await;
    assert_eq!(trial.recorder.did(), ["uncover", "come back"]);
    // The way back changes nothing any more.
    let again = trial.come_back(screen.number).await;
    assert_eq!(again.status(), StatusCode::OK);
}

/// The user fires under the holding screen, and clicks "Come back" while the shot still waits for the speaker.
#[tokio::test]
async fn liv_07_elm_14_the_reason_of_a_shot_that_waits_is_never_in_the_video() {
    let words = "One two three four five six seven eight nine ten";
    // An agent that only thinks holds nothing up otherwise.
    tokio::join!(
        fires_and_comes_back("", words),
        fires_and_comes_back(words, "Tea")
    );
}

async fn fires_and_comes_back(thought: &str, text: &str) {
    let folder = Folder::new();
    let reply = MockReply {
        thought: thought.into(),
        word_time: Duration::from_millis(300),
        ..says(text)
    };
    let store = Arc::new(MemoryStore::default());
    let slow = Arc::new(SlowStore(store.clone()));
    let trial = Trial::with(reply, slow, store, &folder).await;
    let mut new = new_session(&["Sam", "Riya", "Tom"]);
    new["settings"]["floor_policy"] = json!("round_robin");
    new["settings"]["shots"] = json!({ "enabled": false, "user_may_fire": true, "rounds_without_shots": 2, "max_shots": null });
    let new = trial.api.create(new).await;
    let id = new.id;
    // First the recording. Whoever has the turn when it begins counts as somebody who has spoken.
    trial.record(id).await;
    trial.api.done(&path(id, "/start"), json!(null)).await;
    let begun = |update: &Update| matches!(update, Update::Text { .. } | Update::Thought { .. });
    trial.api.watch(id, 0).await.wait_for(begun).await;
    let screen = holding(&trial.hold().await.recorder).unwrap();
    let shot = json!({ "target": new.agents[2].id, "reason": "You told a secret." });
    trial.api.done(&path(id, "/shot"), shot).await;
    let back = trial.come_back(screen.number).await;
    assert_eq!(back.status(), StatusCode::OK);
    let fired = |events: &[Event]| {
        let is_it = |event: &&Event| matches!(event.payload, EventPayload::ShotFired { .. });
        events.iter().find(is_it).map(|event| (event.seq, event.at))
    };
    let events = trial.store.events(id).await.unwrap();
    assert_eq!(fired(&events), None, "it still waits");
    // Known at the click, because the shot can still be taken back in the middle of the message.
    let is_turn = |event: &&Event| matches!(event.payload, EventPayload::TurnStarted { .. });
    let turn = events.iter().rfind(is_turn).unwrap().seq;
    assert!(hidden(&trial.now().await)[0].to.unwrap() >= turn);
    let now = trial.until(|now| holding(now).is_none()).await;
    let events = trial.store.events(id).await.unwrap();
    let (seq, at) = fired(&events).expect("the video came back before the shot");
    assert!((chrono::Utc::now() - at).num_milliseconds() >= 3900);
    let part = hidden(&now)[0];
    assert!(
        part.from < seq && part.to.unwrap() >= seq,
        "{part:?} {seq:?}"
    );
    // Another recording knows it too.
    let saved = trial.store.held_back(id).await.unwrap();
    assert_eq!(saved[0].to, part.to);
}

/// The key only cuts. So a click on "Come back" that was on its way must not end the holding screen that came after it.
#[tokio::test]
async fn liv_07_a_late_way_back_does_not_end_a_newer_holding_screen() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    let id = trial.api.create(new_session(&["Sam", "Riya"])).await.id;
    trial.record(id).await;
    let old = holding(&trial.hold().await.recorder).unwrap();
    let new = holding(&trial.hold().await.recorder).unwrap();
    let late = problem(trial.come_back(old.number).await, StatusCode::CONFLICT).await;
    assert_eq!(late.reason, Reason::HeldSince);
    assert!(holding(&trial.now().await).is_some());
    // Nobody speaks, so it goes at once.
    let back: Held = trial.come_back(new.number).await.json().await.unwrap();
    assert_eq!(holding(&back.recorder), None);
    assert_eq!(trial.recorder.did().last(), Some(&"come back"));
}

#[tokio::test]
async fn liv_07_a_later_recording_hides_the_same_words_also_after_a_restart() {
    let folder = Folder::new();
    let store = Arc::new(MemoryStore::default());
    let trial = Trial::on(store.clone(), &folder).await;
    let id = trial.talk().await;
    trial.record(id).await;
    trial.somebody_speaks(id).await;
    trial.hold().await;
    // It ends while the holding screen is on.
    assert_eq!(trial.stop().await.running, None);
    trial.finished().await;
    let begun = trial.record(id).await;
    assert_eq!(holding(&begun), None);
    let parts = hidden(&begun);
    assert!(parts.len() == 1 && parts[0].to.is_some(), "{parts:?}");

    // As after a crash: nobody noted where the last one ended.
    let part = hobha_store::HeldBack {
        from: Seq(2),
        to: None,
    };
    store.hold_back(id, part).await.unwrap();
    trial.api.server.shutdown().await;
    let trial = Trial::on(store, &folder).await;
    let parts = hidden(&trial.record(id).await);
    assert!(parts.iter().all(|part| part.to.is_some()), "{parts:?}");
    assert_eq!(parts[0].from, Seq(2));
}

#[tokio::test]
async fn liv_07_without_a_recording_there_is_nothing_to_hold() {
    let folder = Folder::new();
    let trial = Trial::new(&folder).await;
    assert_eq!(trial.hold().await.recorder.running, None);
    assert_eq!(trial.come_back(1).await.status(), StatusCode::OK);
    assert!(trial.recorder.did().is_empty());
}
