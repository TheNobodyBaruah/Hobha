//! A stream to YouTube, and a file of it if the user wants one (LIV-01 to LIV-08).
//!
//! One ffmpeg encodes the window and the sound, as for a recording. What it makes comes back to Hobha and waits in
//! [`Late`], so that it can be taken back. From there, one thread gives everything that is due to the network and to the
//! file. So both always show the same.

use std::fs;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hobha_domain::SessionId;

use super::{
    AWAKE, DISK, FINISH, Filing, FreeSpace, Hold, LEAST, OnAir, RecordProblem, Recorded, Recorder,
    STUCK, Shared, SoundDoor, Sources, Streaming, Why, film, is_full, new_file, size, time_for,
    time_of, wait_for_first,
};
use crate::ffmpeg::{FPS, Ffmpeg, STREAM_RATE, Said, stream_rate, wait};
use crate::fit::holding;
use crate::flv::{HEADER, Kind, Tag, read_header, read_tag};
use crate::late::{Holding, Late, SOUND_FRAMES};
use crate::sender::{Line, send};
use crate::window::CaptureProblem;
use crate::{Health, Seen, StreamAddress, StreamKey, lock};

/// A group of pictures: only the first of them needs no other one.
const GROUP: u32 = 2 * FPS;
/// So many pictures of the holding screen come first. The second group of them is kept for every later time.
const LEAD: u32 = 2 * GROUP;
/// The user can take back so much, in thousandths of a second (LIV-07).
pub(super) const DELAY: i64 = if cfg!(test) { 3000 } else { 10_000 };
/// Without the delay, the encoder still needs a moment.
const SHORT_DELAY: i64 = 1000;
/// So long the holding screen is seen at the end (LIV-03).
const CLOSING: i64 = if cfg!(test) { 1000 } else { 3000 };
/// The same when Hobha closes.
const CLOSING_SOON: i64 = 500;
/// A piece of sound has a part of the one before it in it, and the encoder puts it a little beside its place.
const MIXED: i64 = 2 * SOUND_FRAMES * 1000 / STREAM_RATE + 5;
/// How long the last part may need to get to YouTube. It waits no longer, because Hobha may be closing.
const GOODBYE: Duration = Duration::from_secs(3);
/// How often to look whether something is due.
const LOOK: Duration = Duration::from_millis(5);

/// Where a stream goes, and how. It has no `Debug`, because the key is in it.
pub struct Target {
    pub address: StreamAddress,
    pub key: StreamKey,
    /// 720 lines instead of 1080, for a slow connection.
    pub small: bool,
    /// Everybody sees it 10 seconds later, so that the holding screen can take back what was just said.
    pub delayed: bool,
}

/// A stream that runs. It ends when this is dropped.
pub struct Stream {
    shared: Arc<Shared>,
    outlet: Arc<Mutex<Outlet>>,
    line: Arc<Line>,
    ending: Arc<Ending>,
    /// Where the clock has its zero.
    started: Instant,
    ffmpeg: Arc<Ffmpeg>,
    free_space: FreeSpace,
    /// How many bytes one second of it has.
    second: u64,
    gives: JoinHandle<()>,
}

/// Everything goes through this lock on its way out. So whoever has it knows that nothing leaves meanwhile.
struct Outlet {
    late: Late,
    /// What every file needs first.
    setup: Vec<Tag>,
    sink: Option<Sink>,
    /// Nobody takes anything out of here any more.
    over: bool,
}

#[derive(Default)]
struct Ending {
    /// The encoder has nothing more.
    made_all: AtomicBool,
    /// Hobha is closing.
    at_once: AtomicBool,
    why: OnceLock<Why>,
}

impl Recorder {
    /// Streams what is heard and seen of `session`. It takes up to a few seconds until it is ready, so not on a thread that
    /// has other work. It begins with the holding screen, and covered (LIV-03, LIV-06). Whether YouTube takes the stream is
    /// known only later: see [`Streaming::health`].
    pub fn go_live(&self, session: SessionId, target: Target) -> Result<Stream, RecordProblem> {
        let encoder = self.ffmpeg.encoder().map_err(RecordProblem::Video)?;
        let screen = holding().map_err(RecordProblem::Video)?;
        let seen = Arc::new(Seen::default());
        let watching = self.window.watch(seen.clone())?;
        wait_for_first(&seen)?;

        let (door, sound) = SoundDoor::open().map_err(|e| RecordProblem::Video(e.to_string()))?;
        let begun = self.ffmpeg.stream(encoder, &sound, target.small);
        let (mut child, said) = begun.map_err(RecordProblem::Video)?;
        let made = child.stdout.take();
        let sources = Sources {
            pipe: child.stdin.take(),
            door,
            speakers: self.speakers.clone(),
            session,
            disk: None,
            holding: screen,
        };
        let shared = Arc::new(Shared {
            lead: LEAD,
            begins_held: true,
            seen,
            hold: Mutex::new(Hold::Off(None)),
            gate: OnceLock::new(),
            child: Mutex::new(child),
            said,
            stop: AtomicBool::new(false),
            why: OnceLock::new(),
            ends: OnceLock::new(),
            pictures: AtomicU64::new(0),
        });
        let ending = Arc::new(Ending::default());
        let (begins, begun) = channel();
        {
            let (shared, ending) = (shared.clone(), ending.clone());
            thread::spawn(move || {
                let _watching = watching;
                let (_, why) = film(&shared, sources, &begins);
                let _ = ending.why.set(why);
            });
        }
        let (give_first, first) = channel();
        let (give_outlet, outlet) = channel();
        {
            let ending = ending.clone();
            thread::spawn(move || {
                if let Some(made) = made {
                    read_all(Made::new(made), &give_first, &outlet);
                }
                ending.made_all.store(true, Ordering::Release);
            });
        }
        let deadline = Instant::now() + AWAKE;
        let left = || deadline.saturating_duration_since(Instant::now());
        let started = begun.recv_timeout(left());
        let (Ok(started), Ok(first)) = (started, first.recv_timeout(left())) else {
            shared.stop(Why::Failed("the encoder did not begin".into()));
            let _ = lock(&shared.child).kill();
            return Err(RecordProblem::Video(shared.said.text()));
        };

        let delay = if target.delayed { DELAY } else { SHORT_DELAY };
        let begins = place(started) - delay;
        let mut late = Late::new(first.holding, begins);
        // What is older has lost its place already. It only has the holding screen in it, which is seen there in any case.
        let in_time = first.tags.into_iter().filter(|tag| tag.at > begins);
        in_time.for_each(|tag| late.push(tag));
        let rate = stream_rate(target.small);
        let line = Arc::new(Line::new(first.setup.clone(), rate));
        let outlet = Arc::new(Mutex::new(Outlet {
            late,
            setup: first.setup,
            sink: None,
            over: false,
        }));
        let _ = give_outlet.send(outlet.clone());
        let sends;
        {
            let (line, dial) = (line.clone(), self.dial.clone());
            let Target { address, key, .. } = target;
            sends = thread::spawn(move || send(&line, &*dial, &address, &key));
        }
        let gives = {
            let (outlet, line, ending) = (outlet.clone(), line.clone(), ending.clone());
            thread::spawn(move || {
                give_out(started, delay, &outlet, &line, &ending);
                line.finish();
                let begun = Instant::now();
                while !sends.is_finished() && begun.elapsed() < GOODBYE {
                    thread::sleep(LOOK);
                }
            })
        };
        Ok(Stream {
            shared,
            outlet,
            line,
            ending,
            started,
            ffmpeg: self.ffmpeg.clone(),
            free_space: self.free_space.clone(),
            second: if target.small { 1_016_000 } else { 1_766_000 },
            gives,
        })
    }
}

/// How far the clock of a stream is, in thousandths of a second.
fn place(started: Instant) -> i64 {
    millis(started.elapsed())
}

fn millis(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
}

/// What comes out of the encoder.
struct Made<R> {
    from: BufReader<R>,
    setup: Vec<Tag>,
    /// ffmpeg puts everything a little later, because its sound begins before zero. Here, the first picture is at zero.
    shift: Option<i64>,
}

impl<R: Read> Made<R> {
    fn new(made: R) -> Made<R> {
        Made {
            from: BufReader::new(made),
            setup: Vec::new(),
            shift: None,
        }
    }

    /// The next picture or sound.
    fn next(&mut self) -> Option<Tag> {
        loop {
            let mut tag = read_tag(&mut self.from).ok().flatten()?;
            match tag.kind {
                Kind::Info | Kind::PictureSetup | Kind::SoundSetup => {
                    self.setup.push(tag);
                    continue;
                }
                Kind::Picture { .. } => {
                    self.shift.get_or_insert(tag.at);
                }
                Kind::Sound => {}
            }
            tag.at -= self.shift.unwrap_or(0);
            return Some(tag);
        }
    }
}

/// What the encoder has made by the time that the stream can begin.
struct First {
    setup: Vec<Tag>,
    holding: Holding,
    tags: Vec<Tag>,
}

impl First {
    /// Keeps the second group of pictures, and a piece of silence from the same time.
    fn read(made: &mut Made<impl Read>) -> Option<First> {
        let group = millis(time_of(GROUP.into()));
        let fresh = Kind::Picture { fresh: true };
        let mut tags = Vec::new();
        loop {
            let tag = made.next()?;
            let (is_next, kind) = (tag.at + 10 >= 2 * group, tag.kind);
            tags.push(tag);
            if is_next && kind == fresh {
                break;
            }
        }
        let second = tags
            .iter()
            .filter(|tag| (group - 10..2 * group - 10).contains(&tag.at));
        let pictures: Vec<_> = second
            .clone()
            .filter(|tag| tag.kind != Kind::Sound)
            .skip_while(|tag| tag.kind != fresh)
            .map(|tag| tag.body.clone())
            .collect();
        let silence = second
            .clone()
            .find(|tag| tag.kind == Kind::Sound)?
            .body
            .clone();
        if pictures.is_empty() {
            return None;
        }
        Some(First {
            setup: made.setup.clone(),
            holding: Holding { pictures, silence },
            tags,
        })
    }
}

/// Reads what the encoder makes, all the time. If nobody did, it would stop and wait.
fn read_all(
    mut made: Made<impl Read>,
    first: &Sender<First>,
    outlet: &Receiver<Arc<Mutex<Outlet>>>,
) {
    if read_header(&mut made.from).is_err() {
        return;
    }
    let Some(begun) = First::read(&mut made) else {
        return;
    };
    let _ = first.send(begun);
    let Ok(outlet) = outlet.recv() else {
        return;
    };
    while let Some(tag) = made.next() {
        lock(&outlet).late.push(tag);
    }
}

/// Gives what is due to the network and to the file, until the stream is over.
fn give_out(started: Instant, delay: i64, outlet: &Mutex<Outlet>, line: &Line, ending: &Ending) {
    let mut until = None;
    loop {
        thread::sleep(LOOK);
        let due = place(started) - delay;
        let mut outlet = lock(outlet);
        let Outlet {
            late, setup, sink, ..
        } = &mut *outlet;
        // Asked before the last look at what it made.
        if ending.made_all.load(Ordering::Acquire) {
            late.end();
        }
        for tag in late.take(due) {
            if sink.as_mut().is_some_and(|sink| !sink.take(&tag, setup)) {
                *sink = None; // and so its ffmpeg finishes the file
            }
            line.push(tag);
        }
        if ending.at_once.load(Ordering::Relaxed) {
            until.get_or_insert(due + CLOSING_SOON);
        } else if late.is_over() {
            until.get_or_insert(due + CLOSING);
        }
        if until.is_some_and(|until| due >= until) {
            *sink = None;
            outlet.over = true;
            return;
        }
    }
}

impl Stream {
    fn cut(&self) -> Duration {
        let safe = millis(self.shared.hold()) + MIXED;
        let mut outlet = lock(&self.outlet);
        let unseen = outlet.late.cut(safe);
        let unsent = self.line.cut().unwrap_or(unseen);
        let ago = place(self.started) - unseen.min(unsent);
        Duration::from_millis(u64::try_from(ago).unwrap_or(0))
    }
}

impl OnAir for Stream {
    fn cover(&self) {
        self.shared.seen.cover();
    }

    fn uncover(&self) {
        self.shared.seen.uncover(Instant::now());
    }

    fn hold(&self) -> Duration {
        self.cut()
    }

    fn come_back(&self) {
        self.shared.come_back();
    }

    fn problem(&self) -> Option<CaptureProblem> {
        self.shared.seen.problem()
    }
}

impl Streaming for Stream {
    fn rest(&self) {
        self.shared.hold();
    }

    fn record(&self, folder: &Path, name: &str) -> Result<Arc<dyn Filing>, RecordProblem> {
        let no_folder = |error: std::io::Error| RecordProblem::Folder(error.to_string());
        fs::create_dir_all(folder).map_err(no_folder)?;
        let free = (self.free_space)(folder).map_err(no_folder)?;
        if time_for(free, 0, self.second) < LEAST {
            return Err(RecordProblem::NoSpace);
        }
        let file = new_file(folder, name).map_err(no_folder)?;
        let (child, said) = self.ffmpeg.keep(&file).map_err(|reason| {
            let _ = fs::remove_file(&file); // it is still empty
            RecordProblem::Video(reason)
        })?;
        // A file from the beginning of the stream also has a little of the holding screen.
        let (now, lead) = (place(self.started), millis(time_of(LEAD.into())));
        let from = if now < lead + 3000 { lead / 2 } else { now };
        let (kept, sink) = Kept::new(file, child, said, self, from);
        let mut outlet = lock(&self.outlet);
        if outlet.over {
            drop((outlet, sink));
            kept.stop();
            let _ = fs::remove_file(&kept.file); // it is still empty
            return Err(RecordProblem::Video("the stream is over".into()));
        }
        outlet.sink = Some(sink);
        Ok(Arc::new(kept))
    }

    fn health(&self) -> Health {
        self.line.health()
    }

    fn try_again(&self) {
        self.line.try_again();
    }

    fn end(&self) {
        let now = place(self.started);
        if let Some(sink) = &mut lock(&self.outlet).sink {
            sink.until.get_or_insert(now);
        }
        self.shared.stop(Why::Asked);
    }

    fn end_at_once(&self) {
        self.cut();
        self.shared.stop(Why::Asked);
        self.ending.at_once.store(true, Ordering::Relaxed);
    }

    fn is_over(&self) -> bool {
        self.gives.is_finished()
    }

    fn broke(&self) -> Option<String> {
        match self.ending.why.get() {
            Some(Why::Failed(reason)) => Some(reason.clone()),
            _ => None,
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.shared.stop(Why::Asked);
    }
}

/// Where the tags for a file go. When this is dropped, the file is finished.
struct Sink {
    /// It begins with the first fresh picture from this place on.
    from: i64,
    /// It ends here, if that is known.
    until: Option<i64>,
    begins: Option<i64>,
    bytes: Sender<Vec<u8>>,
    progress: Arc<Progress>,
}

#[derive(Default)]
struct Progress {
    /// How long the video is, in thousandths of a second.
    length: AtomicU64,
    /// How many tags were given away, and how many of them ffmpeg has taken.
    given: AtomicU64,
    taken: AtomicU64,
    full: AtomicBool,
}

impl Sink {
    /// Says no if the file needs nothing more.
    fn take(&mut self, tag: &Tag, setup: &[Tag]) -> bool {
        if self.until.is_some_and(|until| tag.at >= until)
            || self.progress.full.load(Ordering::Relaxed)
        {
            return false;
        }
        let mut bytes = Vec::new();
        let begins = match self.begins {
            Some(begins) => begins,
            None if tag.kind == (Kind::Picture { fresh: true }) && tag.at >= self.from => {
                bytes.extend(HEADER);
                setup.iter().for_each(|tag| tag.write(0, &mut bytes));
                *self.begins.insert(tag.at)
            }
            None => return true,
        };
        let at = u32::try_from(tag.at - begins).unwrap_or(0);
        tag.write(at, &mut bytes);
        self.progress.length.store(at.into(), Ordering::Relaxed);
        self.progress.given.fetch_add(1, Ordering::Relaxed);
        self.bytes.send(bytes).is_ok()
    }
}

/// The file of a stream.
struct Kept {
    file: PathBuf,
    free_space: FreeSpace,
    second: u64,
    started: Instant,
    outlet: Arc<Mutex<Outlet>>,
    worker: Mutex<Option<JoinHandle<Recorded>>>,
}

impl Kept {
    fn new(file: PathBuf, child: Child, said: Said, stream: &Stream, from: i64) -> (Kept, Sink) {
        let (bytes, given) = channel();
        let progress = Arc::new(Progress::default());
        let worker = {
            let (file, progress) = (file.clone(), progress.clone());
            let (free_space, second) = (stream.free_space.clone(), stream.second);
            thread::spawn(move || {
                let child = Arc::new(Mutex::new(child));
                let guard = {
                    let (child, file, progress) = (child.clone(), file.clone(), progress.clone());
                    move || watch_file(&child, &file, &progress, &free_space, second)
                };
                thread::spawn(guard);
                write_file(file, &child, &said, &given, &progress)
            })
        };
        let kept = Kept {
            file,
            free_space: stream.free_space.clone(),
            second: stream.second,
            started: stream.started,
            outlet: stream.outlet.clone(),
            worker: Mutex::new(Some(worker)),
        };
        let sink = Sink {
            from,
            until: None,
            begins: None,
            bytes,
            progress,
        };
        (kept, sink)
    }
}

/// Gives ffmpeg everything for the file, until there is nothing more.
fn write_file(
    file: PathBuf,
    child: &Mutex<Child>,
    said: &Said,
    given: &Receiver<Vec<u8>>,
    progress: &Progress,
) -> Recorded {
    let pipe = lock(child).stdin.take();
    if let Some(mut pipe) = pipe {
        for bytes in given {
            if pipe.write_all(&bytes).is_err() {
                break;
            }
            progress.taken.fetch_add(1, Ordering::Relaxed);
        }
    }
    let why = match wait(child, FINISH) {
        _ if progress.full.load(Ordering::Relaxed) => Why::DiskFull,
        Ok(status) if status.success() => Why::Asked,
        Ok(status) => Why::Failed(format!("{status}\n{}", said.text())),
        Err(error) => Why::Failed(format!("{error}\n{}", said.text())),
    };
    Recorded {
        length: Duration::from_millis(progress.length.load(Ordering::Relaxed)),
        bytes: size(&file),
        file,
        why,
    }
}

/// Ends the file before the disk is full, and its ffmpeg if that hangs. The stream goes on in both cases.
fn watch_file(
    child: &Mutex<Child>,
    file: &Path,
    progress: &Progress,
    free_space: &FreeSpace,
    second: u64,
) {
    let (mut before, mut moved) = (0, Instant::now());
    while matches!(lock(child).try_wait(), Ok(None)) {
        thread::sleep(DISK);
        let taken = progress.taken.load(Ordering::Relaxed);
        if taken != before || taken == progress.given.load(Ordering::Relaxed) {
            (before, moved) = (taken, Instant::now());
        } else if moved.elapsed() > STUCK {
            let _ = lock(child).kill();
        }
        if is_full(file, free_space, second) {
            progress.full.store(true, Ordering::Relaxed);
        }
    }
}

impl Filing for Kept {
    fn file(&self) -> &Path {
        &self.file
    }

    fn time_left(&self) -> Option<Duration> {
        let free = (self.free_space)(self.file.parent()?).ok()?;
        Some(time_for(free, size(&self.file), self.second))
    }

    fn is_over(&self) -> bool {
        lock(&self.worker)
            .as_ref()
            .is_none_or(JoinHandle::is_finished)
    }

    /// What the user has seen until now is still on its way, so this can take as long as the delay.
    fn stop(&self) -> Recorded {
        let now = place(self.started);
        if let Some(sink) = &mut lock(&self.outlet).sink {
            sink.until.get_or_insert(now);
        }
        let worker = lock(&self.worker).take();
        let recorded = worker.and_then(|worker| worker.join().ok());
        recorded.unwrap_or_else(|| Recorded {
            file: self.file.clone(),
            length: Duration::ZERO,
            bytes: size(&self.file),
            why: Why::Failed("the recorder had a fault".into()),
        })
    }
}
