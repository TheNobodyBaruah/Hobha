//! Recording a conversation (REC-01 to REC-06), and what may be seen of it (LIV-06).
//!
//! A recording has one owner here, the task [`look_after`]. It alone ends the recording, whatever the reason is: the user,
//! the end of the conversation, a full disk or the end of Hobha. Everybody else only asks it to.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::{DateTime, Local, Utc};
use futures::StreamExt;
use hobha_domain::{SessionId, SessionKind, SessionStatus};
use hobha_media::{CaptureProblem, RecordProblem, RecordWindow, Recorded, Running, Why};
use hobha_store::{HeldBack, Recordings, SavedRecording, StoreError};
use tokio::sync::{Notify, watch};
use tokio::task::spawn_blocking;
use tokio::time::sleep;
use uuid::Uuid;

use crate::api::{App, Body, Done};
use crate::closed;
use crate::holding::{HeldAgain, Table};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::stream::follow;
use crate::wire::{
    ComeBackRequest, Covered, Held, HiddenView, HoldingView, LastRecording, RecordRequest,
    RecorderView, RecordingView, RunningView, UncoverRequest, VideoState,
};

/// So long a recording goes on after the conversation (REC-06).
const AFTER_THE_END: Duration = Duration::from_secs(5);
/// How often to look whether a recording has ended by itself.
const LOOK: Duration = Duration::from_millis(500);
/// How often to look whether the holding screen may go. Between two speakers there are 200 ms of silence.
const SOON: Duration = Duration::from_millis(20);

pub struct Studio {
    recorder: Arc<dyn RecordWindow>,
    recordings: Arc<dyn Recordings>,
    /// Where videos go, unless the user has chosen another folder.
    usual_folder: PathBuf,
    /// Everybody can wait for a change of it.
    state: watch::Sender<Inside>,
    /// One video after the other, because each of them keeps the disk busy.
    converting: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Inside {
    now: Now,
    /// How often the recording was covered. Whoever wants to open it has to know the newest number.
    ticket: u64,
    /// Videos that are being made into an MP4, or wait for that.
    finishing: HashSet<Uuid>,
    last: Option<LastRecording>,
    closing: bool,
}

#[derive(Default)]
enum Now {
    #[default]
    Nothing,
    Starting(SessionId),
    Runs(Arc<Current>),
}

/// The recording that runs.
struct Current {
    saved: SavedRecording,
    session: SessionId,
    began: Instant,
    running: Arc<dyn Running>,
    /// Somebody wants it to end.
    ends: Notify,
    /// The conversation could not begin, so nobody needs the video.
    unwanted: AtomicBool,
    /// The conversation is over, and the recording soon will be.
    lingers: AtomicBool,
    table: Mutex<Table>,
    /// What is hidden is worked out and saved by one request after the other.
    holding: tokio::sync::Mutex<()>,
    /// The user wants to come back from the holding screen.
    returns: Notify,
}

impl Inside {
    fn current(&self) -> Option<&Arc<Current>> {
        match &self.now {
            Now::Runs(current) => Some(current),
            _ => None,
        }
    }

    /// Is this video still being made?
    fn works_on(&self, id: Uuid) -> bool {
        self.finishing.contains(&id) || self.current().is_some_and(|now| now.saved.id == id)
    }

    fn records(&self, id: SessionId) -> bool {
        match &self.now {
            Now::Nothing => false,
            Now::Starting(session) => *session == id,
            Now::Runs(current) => current.session == id,
        }
    }
}

impl Studio {
    pub fn new(
        recorder: Arc<dyn RecordWindow>,
        recordings: Arc<dyn Recordings>,
        usual_folder: PathBuf,
    ) -> Studio {
        Studio {
            recorder,
            recordings,
            usual_folder,
            state: watch::Sender::default(),
            converting: tokio::sync::Mutex::default(),
        }
    }

    /// Something else than the recorded conversation may be on the screen from now on. When this returns, it cannot get
    /// into the video. It never waits.
    pub fn cover(&self) -> Covered {
        let mut ticket = 0;
        self.state.send_modify(|state| {
            state.ticket += 1;
            ticket = state.ticket;
            if let Some(current) = state.current() {
                current.running.cover();
            }
        });
        Covered { ticket }
    }

    /// Requests can overtake each other, and a page that was loaded again knows nothing of the old one. So this counts only
    /// if nobody has covered the recording since the page looked.
    fn uncover(&self, ticket: u64) -> Result<(), Problem> {
        let mut done = false;
        self.state.send_if_modified(|state| {
            done = state.ticket == ticket;
            if let (true, Some(current)) = (done, state.current()) {
                current.running.uncover();
            }
            false // nobody waits for this
        });
        if done {
            return Ok(());
        }
        Err(Problem::new(
            Reason::CoveredSince,
            "Something else was on the screen meanwhile.",
        ))
    }

    /// Puts the holding screen into the video at once, and only then works out what stays hidden (LIV-07). Without a recording
    /// there is nothing to hide.
    async fn hold(&self, rooms: &Rooms) -> Held {
        let mut ticket = 0;
        let mut held = None;
        self.state.send_modify(|state| {
            state.ticket += 1;
            ticket = state.ticket;
            if let Some(current) = state.current() {
                let mut table = current.table();
                current.running.hold();
                current.running.cover();
                table.cut();
                held = Some(current.clone());
            }
        });
        if let Some(current) = held {
            let _others_wait = current.holding.lock().await;
            if let Err(error) = current.catch_up(rooms).await {
                eprintln!("What the holding screen hides is not known exactly: {error}");
            }
            let part = current.table().hides();
            if let Some(part) = part {
                self.save_hidden(&current, part).await;
            }
        }
        let recorder = self.view().await;
        Held { recorder, ticket }
    }

    /// The page covers nothing itself for this. It hides the messages first, and then opens the video with the new ticket.
    async fn come_back(&self, rooms: &Rooms, asked: ComeBackRequest) -> Result<Held, Problem> {
        let current = self.state.borrow().current().cloned();
        if let Some(current) = current {
            let _others_wait = current.holding.lock().await;
            current.catch_up(rooms).await?;
            let part = current.table().come_back(asked.number, asked.thoughts);
            let part = part.map_err(|HeldAgain| {
                Problem::new(
                    Reason::HeldSince,
                    "The holding screen has come again since then.",
                )
            })?;
            if let Some(part) = part {
                self.save_hidden(&current, part).await;
            }
            // The pictures until now can show what is hidden. So this comes before the holding screen goes.
            let Covered { ticket } = self.cover();
            current.go_if_over(rooms.clock().now());
            current.returns.notify_one();
            let recorder = self.view().await;
            return Ok(Held { recorder, ticket });
        }
        let recorder = self.view().await;
        let ticket = self.state.borrow().ticket;
        Ok(Held { recorder, ticket })
    }

    async fn save_hidden(&self, current: &Current, part: HeldBack) {
        if let Err(error) = self.recordings.hold_back(current.session, part).await {
            // This recording knows it all the same.
            eprintln!("What a video may not show could not be saved: {error}");
        }
    }

    /// A shot has made the hidden part longer.
    async fn save_grown(&self, current: &Current) {
        let _others_wait = current.holding.lock().await;
        let grown = current.table().grown();
        if let Some(part) = grown {
            self.save_hidden(current, part).await;
        }
    }

    async fn view(&self) -> RecorderView {
        let current = self.state.borrow().current().cloned();
        let running = match current {
            Some(current) => Some(current.view().await),
            None => None,
        };
        let state = self.state.borrow();
        RecorderView {
            is_possible: self.recorder.is_possible(),
            running,
            finishing: u32::try_from(state.finishing.len()).unwrap_or(u32::MAX),
            last: state.last.clone(),
        }
    }

    /// The videos of a conversation, oldest first.
    pub async fn videos_of(&self, id: SessionId) -> Result<Vec<RecordingView>, StoreError> {
        let mut views = Vec::new();
        for saved in self.recordings.recordings_of(id).await? {
            let is_there = exists(&saved).await;
            let state = if self.state.borrow().works_on(saved.id) {
                VideoState::Unfinished
            } else if is_there {
                VideoState::Ready
            } else {
                VideoState::Missing
            };
            let length = saved.ended_at.map(|ended| ended - saved.started_at);
            views.push(RecordingView {
                id: saved.id,
                started_at: saved.started_at,
                length_ms: length.map(|length| length.num_milliseconds()),
                bytes: saved.bytes,
                state,
            });
        }
        Ok(views)
    }

    pub async fn video(&self, id: Uuid) -> Result<PathBuf, Problem> {
        let saved = self.recordings.recording(id).await?;
        if self.state.borrow().works_on(id) {
            return Err(still_recording("This video is not finished yet."));
        }
        if !exists(&saved).await {
            return Err(Problem::new(
                Reason::NotFound,
                "The video is not where Hobha has saved it. It was moved or deleted.",
            ));
        }
        Ok(saved.file.into())
    }

    /// Whoever deletes a conversation may not take it away under a recording.
    pub async fn may_delete(&self, id: SessionId, with_videos: bool) -> Result<(), Problem> {
        if self.state.borrow().records(id) {
            return Err(still_recording(
                "This conversation is being recorded. Stop the recording before you delete it.",
            ));
        }
        if with_videos {
            for saved in self.recordings.recordings_of(id).await? {
                if self.state.borrow().works_on(saved.id) {
                    return Err(still_recording(
                        "A video of this conversation is not finished yet. Try again in a moment.",
                    ));
                }
            }
        }
        Ok(())
    }

    /// HIST-08. What the user has moved or deleted is only forgotten.
    pub async fn delete_videos(&self, id: SessionId) -> Result<(), Problem> {
        for saved in self.recordings.recordings_of(id).await? {
            let file = saved.file.clone();
            let deleted = on_the_disk(move || fs::remove_file(file)).await;
            if let Err(error) = deleted
                && error.kind() != ErrorKind::NotFound
            {
                eprintln!("A video cannot be deleted: {error}");
                return Err(Problem::new(
                    Reason::FilesInUse,
                    "A video of this conversation cannot be deleted now. Close it in other programs, and try again. The \
                     conversation is still there.",
                ));
            }
            self.recordings.forget_recording(saved.id).await?;
        }
        Ok(())
    }

    /// Waits until the recording is saved. An MP4 is made of it at the next start.
    pub async fn close(&self) {
        self.state.send_modify(|state| state.closing = true);
        self.recorder.give_up();
        let is_done =
            |state: &Inside| matches!(state.now, Now::Nothing) && state.finishing.is_empty();
        self.wait_until(is_done).await;
    }

    async fn wait_until(&self, is_so: impl FnMut(&Inside) -> bool) {
        let mut state = self.state.subscribe();
        let _ = state.wait_for(is_so).await; // it fails only without a studio
    }

    /// Makes room for a new recording, or says why there is none.
    async fn reserve(&self, session: SessionId) -> Result<(), Problem> {
        // The conversation before is over, and only its last seconds are still recorded.
        let before = self.state.borrow().current().cloned();
        if let Some(before) = before
            && before.lingers.load(Ordering::Relaxed)
        {
            self.stop(&before).await;
        }
        let mut reserved = Ok(());
        self.state.send_modify(|state| {
            if state.closing {
                reserved = Err(Problem::new(Reason::Closing, "Hobha is closing."));
            } else if matches!(state.now, Now::Nothing) {
                state.now = Now::Starting(session);
                state.last = None;
            } else {
                reserved = Err(Problem::new(
                    Reason::AlreadyRecording,
                    "There is a recording already. Stop it before you begin another one.",
                ));
            }
        });
        reserved
    }

    async fn stop(&self, current: &Current) {
        current.ends.notify_one();
        let id = current.saved.id;
        let is_other = |state: &Inside| state.current().is_none_or(|now| now.saved.id != id);
        self.wait_until(is_other).await;
    }

    /// Makes an MP4 of it (REC-02). If that fails, the MKV stays, and the next start tries again.
    async fn convert(&self, mut saved: SavedRecording) {
        let _others_wait = self.converting.lock().await;
        let (recorder, file) = (self.recorder.clone(), PathBuf::from(&saved.file));
        let made = spawn_blocking(move || recorder.convert(&file)).await;
        let mut problem = None;
        match made.unwrap_or_else(|crash| Err(crash.to_string())) {
            Ok(video) => {
                saved.bytes = fs::metadata(&video).ok().map(|data| data.len());
                saved.file = video.to_string_lossy().into_owned();
                if let Err(error) = self.recordings.change_recording(&saved).await {
                    eprintln!("Where a video is could not be saved: {error}");
                }
            }
            // Nothing is wrong if Hobha is closing.
            Err(reason) if !self.state.borrow().closing => {
                eprintln!("A recording could not be made into an MP4: {reason}");
                problem = Some(
                    "The video could not be made into an MP4. It is saved as an MKV, which some players can open. Hobha \
                     tries again at the next start.",
                );
            }
            Err(_) => {}
        }
        self.state.send_modify(|state| {
            state.finishing.remove(&saved.id);
            if let (Some(last), Some(problem)) = (&mut state.last, problem)
                && last.id == saved.id
            {
                last.problem.get_or_insert_with(|| problem.into());
            }
        });
    }
}

impl Current {
    /// If somebody panicked while they had it, that is no reason to show what is hidden.
    fn table(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn catch_up(&self, rooms: &Rooms) -> Result<(), StoreError> {
        // First the shot and then the events. If it does not wait any more, it is among them.
        let waits = rooms.shot_waits(self.session).await;
        let events = rooms.store.events(self.session).await?;
        let mut table = self.table();
        table.catch_up(&events);
        table.shot_waits(waits);
        Ok(())
    }

    /// The table stays locked meanwhile, so that a new click cannot come between looking and going.
    fn go_if_over(&self, now: DateTime<Utc>) {
        let mut table = self.table();
        if table.may_go(now) {
            self.running.come_back();
            table.go();
        }
    }

    /// The holding screen, and what is hidden. Both are read under one lock: a second one would wait for the first forever.
    fn held(&self) -> (Option<HoldingView>, Vec<HiddenView>) {
        let table = self.table();
        let part = |&HeldBack { from, to }: &HeldBack| HiddenView { from, to };
        (table.holding(), table.hidden().iter().map(part).collect())
    }

    async fn view(&self) -> RunningView {
        let running = self.running.clone();
        let left = spawn_blocking(move || running.time_left()).await;
        let length = self.began.elapsed().as_millis();
        let problem = self.running.problem();
        let (holding, hidden) = self.held();
        RunningView {
            id: self.saved.id,
            session: self.session,
            length_ms: u64::try_from(length).unwrap_or(u64::MAX),
            seconds_left: left.ok().flatten().map(|left| left.as_secs()),
            problem: problem.map(|problem| problem.to_string()),
            holding,
            hidden,
        }
    }
}

impl Rooms {
    pub async fn videos_folder(&self) -> Result<PathBuf, Problem> {
        let chosen = self.store.app_settings().await?.recordings;
        Ok(chosen.map_or_else(|| self.studio.usual_folder.clone(), PathBuf::from))
    }

    pub async fn choose_videos_folder(&self, folder: &Path) -> Result<(), Problem> {
        let _others_wait = self.changing.lock().await;
        let mut settings = self.store.app_settings().await?;
        settings.recordings = Some(folder.to_string_lossy().into_owned());
        self.store.save_app_settings(&settings).await?;
        Ok(())
    }

    /// What was not made into an MP4 before Hobha ended, also by a crash (REC-02). Only files that Hobha has noted, because
    /// the others in that folder are the user's.
    pub async fn recordings_left(&self) -> Result<Vec<SavedRecording>, StoreError> {
        self.studio.recordings.end_held_back().await?;
        let left = self.studio.recordings.unfinished_recordings().await?;
        self.studio.state.send_modify(|state| {
            state.finishing.extend(left.iter().map(|saved| saved.id));
        });
        Ok(left)
    }

    pub async fn finish_recordings(self: Arc<Rooms>, left: Vec<SavedRecording>) {
        let studio = &self.studio;
        for mut saved in left {
            let file = saved.file.clone();
            // On a disk that is not connected, or moved by the user.
            let Ok(data) = on_the_disk(move || fs::metadata(file)).await else {
                studio.state.send_modify(|state| {
                    state.finishing.remove(&saved.id);
                });
                continue;
            };
            if saved.ended_at.is_none() {
                // After a crash, nobody noted it. The file was written until then.
                let written = data.modified().map(DateTime::<Utc>::from).ok();
                saved.ended_at = written.filter(|at| *at > saved.started_at);
                saved.bytes = Some(data.len());
                if let Err(error) = studio.recordings.change_recording(&saved).await {
                    eprintln!("When a recording ended could not be saved: {error}");
                }
            }
            studio.convert(saved).await;
        }
    }
}

pub async fn read(State(rooms): App) -> Json<RecorderView> {
    Json(rooms.studio.view().await)
}

/// Begins to record a conversation, covered. The page uncovers it once it is on the screen.
pub async fn start(
    State(rooms): App,
    Body(asked): Body<RecordRequest>,
) -> Result<Json<RecorderView>, Problem> {
    let task = {
        let rooms = rooms.clone();
        // It has to be finished also if the page does not wait for the answer.
        tokio::spawn(async move { begin(&rooms, asked.session).await })
    };
    task.await.unwrap_or_else(|crash| {
        eprintln!("A recording could not begin: {crash}");
        Err(failed("This computer could not make a video."))
    })?;
    Ok(Json(rooms.studio.view().await))
}

/// Answers when the file is complete. Without a recording, this is not an error.
pub async fn stop(State(rooms): App) -> Json<RecorderView> {
    let current = rooms.studio.state.borrow().current().cloned();
    if let Some(current) = current {
        rooms.studio.stop(&current).await;
    }
    Json(rooms.studio.view().await)
}

/// Ends the recording of a conversation that could not begin, and deletes it. Nothing of a conversation is ever deleted
/// here: only a draft counts, and in its video there is nothing yet.
pub async fn discard(State(rooms): App) -> Result<Json<RecorderView>, Problem> {
    let current = rooms.studio.state.borrow().current().cloned();
    if let Some(current) = current {
        let session = rooms.store.session(current.session).await?;
        let is_draft = session.status == SessionStatus::Draft;
        current.unwanted.store(is_draft, Ordering::Relaxed);
        rooms.studio.stop(&current).await;
    }
    Ok(Json(rooms.studio.view().await))
}

pub async fn cover(State(rooms): App) -> Json<Covered> {
    Json(rooms.studio.cover())
}

pub async fn uncover(State(rooms): App, Body(asked): Body<UncoverRequest>) -> Done {
    rooms.studio.uncover(asked.ticket)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn hold(State(rooms): App) -> Json<Held> {
    Json(rooms.studio.hold(&rooms).await)
}

pub async fn come_back(
    State(rooms): App,
    Body(asked): Body<ComeBackRequest>,
) -> Result<Json<Held>, Problem> {
    Ok(Json(rooms.studio.come_back(&rooms, asked).await?))
}

async fn begin(rooms: &Arc<Rooms>, session: SessionId) -> Result<(), Problem> {
    let studio = &rooms.studio;
    if !studio.recorder.is_possible() {
        return Err(Problem::new(
            Reason::CannotRecord,
            "Hobha can record only on Windows and on a Mac for now.",
        ));
    }
    let found = rooms.store.session(session).await?;
    if found.kind == SessionKind::Aftertalk {
        return Err(Problem::new(
            Reason::NotInAftertalk,
            "Private talks are not recorded.",
        ));
    }
    if found.status == SessionStatus::Ended {
        return Err(Problem::new(Reason::Over, "This conversation is over."));
    }
    studio.reserve(session).await?;
    let begun = record(rooms, session).await;
    let (next, answer) = match begun {
        Ok(current) => (Now::Runs(current.clone()), Ok(current)),
        Err(problem) => (Now::Nothing, Err(problem)),
    };
    studio.state.send_modify(|state| state.now = next);
    let current = answer?;
    tokio::spawn(look_after(rooms.clone(), current));
    Ok(())
}

/// Only after `reserve`.
async fn record(rooms: &Rooms, session: SessionId) -> Result<Arc<Current>, Problem> {
    let studio = &rooms.studio;
    let folder = rooms.videos_folder().await?;
    let topic = rooms.store.setup(session).await?.topic;
    // Read before the recording begins. Without this, it could show what the user has hidden.
    let hidden = studio.recordings.held_back(session).await?;
    let table = Table::new(&rooms.store.events(session).await?, hidden);
    let started_at = rooms.clock().now();
    let day = started_at.with_timezone(&Local).format("%Y-%m-%d");
    let name = format!("{day} {topic}");
    let recorder = studio.recorder.clone();
    let begun = spawn_blocking(move || recorder.start(session, &folder, &name)).await;
    let running = begun.unwrap_or_else(|crash| Err(RecordProblem::Video(crash.to_string())))?;
    let saved = SavedRecording {
        id: Uuid::new_v4(),
        session: Some(session),
        file: running.file().to_string_lossy().into_owned(),
        started_at,
        ended_at: None,
        bytes: None,
    };
    if let Err(error) = studio.recordings.add_recording(&saved).await {
        // Nobody would ever find it. It has only a moment of a covered picture.
        let _ = spawn_blocking(move || {
            let _ = running.stop();
            fs::remove_file(running.file())
        })
        .await;
        return Err(error.into());
    }
    Ok(Arc::new(Current {
        saved,
        session,
        began: Instant::now(),
        running,
        ends: Notify::new(),
        unwanted: AtomicBool::new(false),
        lingers: AtomicBool::new(false),
        table: Mutex::new(table),
        holding: tokio::sync::Mutex::default(),
        returns: Notify::new(),
    }))
}

/// Waits for whatever ends this recording, and then saves it.
async fn look_after(rooms: Arc<Rooms>, current: Arc<Current>) {
    let over = async {
        conversation_ends(&rooms, &current).await;
        current.lingers.store(true, Ordering::Relaxed);
        sleep(AFTER_THE_END).await;
    };
    let breaks = async {
        while !current.running.is_over() {
            sleep(LOOK).await;
        }
    };
    tokio::select! {
        () = over => {}
        () = breaks => {}
        () = bring_back(&rooms, &current) => {}
        () = current.ends.notified() => {}
        () = closed(rooms.closing()) => {}
    }
    let running = current.running.clone();
    let recorded = spawn_blocking(move || running.stop()).await;
    if let Err(error) = current.catch_up(&rooms).await {
        eprintln!("The end of what a video may not show is not known exactly: {error}");
    }
    rooms.studio.save_grown(&current).await;
    let others_wait = current.holding.lock().await; // a click that is still being saved
    let hidden = current.table().end();
    if let Some(part) = hidden {
        rooms.studio.save_hidden(&current, part).await;
    }
    drop(others_wait);
    let recorded = recorded.unwrap_or_else(|crash| Recorded {
        file: current.running.file().to_owned(),
        length: Duration::ZERO,
        bytes: 0,
        why: Why::Failed(crash.to_string()),
    });
    if current.unwanted.load(Ordering::Relaxed) {
        return throw_away(&rooms.studio, &current).await;
    }
    let is_closing = *rooms.closing().borrow();
    save(&rooms.studio, &current, recorded, is_closing).await;
}

async fn throw_away(studio: &Studio, current: &Current) {
    let file = current.saved.file.clone();
    if let Err(error) = on_the_disk(move || fs::remove_file(file)).await {
        eprintln!("An empty recording could not be deleted: {error}");
    }
    if let Err(error) = studio.recordings.forget_recording(current.saved.id).await {
        eprintln!("An empty recording could not be forgotten: {error}");
    }
    studio.state.send_modify(|state| state.now = Now::Nothing);
}

async fn save(studio: &Studio, current: &Current, recorded: Recorded, is_closing: bool) {
    let mut saved = current.saved.clone();
    let length = chrono::TimeDelta::from_std(recorded.length).unwrap_or_default();
    saved.ended_at = Some(saved.started_at + length);
    saved.bytes = Some(recorded.bytes);
    if let Err(error) = studio.recordings.change_recording(&saved).await {
        eprintln!("The end of a recording could not be saved: {error}"); // the next start does it
    }
    let problem = match recorded.why {
        Why::Asked => None,
        Why::DiskFull => Some(
            "The recording has ended, because the disk is nearly full. The video until then is saved.",
        ),
        Why::Failed(reason) => {
            eprintln!("A recording broke off: {reason}");
            Some("The recording broke off. The video until then is saved.")
        }
    };
    let id = saved.id;
    studio.state.send_modify(|state| {
        state.now = Now::Nothing;
        if !is_closing {
            state.finishing.insert(id);
        }
        state.last = Some(LastRecording {
            id,
            session: current.session,
            problem: problem.map(Into::into),
        });
    });
    if !is_closing {
        studio.convert(saved).await;
    }
}

/// Takes the holding screen away as soon as what the user has hidden is over (LIV-07). It never ends.
async fn bring_back(rooms: &Rooms, current: &Current) {
    loop {
        current.returns.notified().await;
        while current.table().returns() {
            let waits = rooms.shot_waits(current.session).await;
            current.table().shot_waits(waits);
            // A shot is saved together with the last words, but announced after them. So the store is asked before it goes.
            if current.table().may_go(rooms.clock().now()) && current.catch_up(rooms).await.is_ok()
            {
                current.go_if_over(rooms.clock().now());
            }
            rooms.studio.save_grown(current).await;
            sleep(SOON).await;
        }
    }
}

/// Also if it was deleted. Meanwhile, the table hears what happens.
async fn conversation_ends(rooms: &Rooms, current: &Current) {
    let id = current.session;
    loop {
        let session = rooms.store.session(id).await;
        match session {
            Ok(session) if session.status == SessionStatus::Ended => return,
            Err(StoreError::NotFound) => return,
            Ok(_) => {
                let last = current.table().last();
                if let Ok(updates) = follow(rooms, id, last).await {
                    let mut updates = pin!(updates);
                    while let Some(update) = updates.next().await {
                        current.table().hear(&update);
                    }
                }
            }
            Err(_) => {}
        }
        // The stream can also end because the database did not answer.
        sleep(LOOK).await;
    }
}

async fn exists(saved: &SavedRecording) -> bool {
    let file = saved.file.clone();
    on_the_disk(move || fs::metadata(file)).await.is_ok()
}

/// A disk can be slow, and the conversations must not wait for it.
async fn on_the_disk<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    let done = spawn_blocking(work).await;
    done.unwrap_or_else(|crash| Err(io::Error::other(crash)))
}

fn still_recording(message: &str) -> Problem {
    Problem::new(Reason::StillRecording, message)
}

fn failed(message: &str) -> Problem {
    Problem::new(Reason::RecordingFailed, message)
}

impl From<RecordProblem> for Problem {
    fn from(problem: RecordProblem) -> Problem {
        if let Some(details) = problem.details() {
            eprintln!("A recording could not begin: {details}");
        }
        match problem {
            // REC-04. A Mac says "no" at once, while it is still asking the user.
            RecordProblem::Window(CaptureProblem::NoPermission) => Problem::new(
                Reason::MayNotRecord,
                "Your computer asks you first whether Hobha may record. Hobha records only its own window and its own \
                 sound. Allow it in System Settings, under Privacy & Security, Screen & System Audio Recording. Then close \
                 Hobha and open it again.",
            ),
            RecordProblem::Window(CaptureProblem::Unsupported) => {
                Problem::new(Reason::CannotRecord, &problem.to_string())
            }
            _ => failed(&problem.to_string()),
        }
    }
}
