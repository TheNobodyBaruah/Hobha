//! Records one conversation into a file (REC-01, REC-02, REC-05, REC-06).
//!
//! Everything follows one clock. Every 33 ms the newest picture of the window is written, also if it is the same as
//! before, and the sound is read up to the same moment. While it runs, the file is an MKV, which can be played even if
//! it breaks off. [`Ffmpeg::convert`] makes an MP4 of it afterwards.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hobha_domain::SessionId;

use crate::ffmpeg::{FPS, Ffmpeg, Said, wait};
use crate::fit::{BYTES, Fitter, cover, holding};
use crate::mixer::RATE;
use crate::seen::{Came, Seen};
use crate::tape::Gate;
use crate::window::{CaptureProblem, WindowCapture};
use crate::{Dial, Health, Speakers, Tape, lock};

mod live;

pub use live::{Stream, Target};

/// So much later than the window, its pictures come. The sound waits for them. Measured on the owner's computers, on
/// 2026-12-24 and 2026-12-30.
pub const PICTURE_DELAY: Duration = Duration::from_millis(if cfg!(target_os = "macos") {
    40
} else if cfg!(windows) {
    90
} else {
    0
});

/// How long the first picture may take.
const FIRST: Duration = Duration::from_secs(5);
/// So many covered pictures come first. ffmpeg takes some of them before the encoder of a graphics card is awake, which
/// needs up to a second. Only then the clock starts.
const LEAD: u32 = 15;
/// How long that may take.
const AWAKE: Duration = Duration::from_secs(15);
/// A computer with much other work can be behind when somebody stops the recording. It gets so long to write the rest.
const REST: Duration = Duration::from_secs(5);
/// ffmpeg writes the end of the file. After this, it is ended by force, which costs at most the last seconds.
const FINISH: Duration = Duration::from_secs(20);
/// If ffmpeg takes no picture for so long, it hangs.
const STUCK: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 10 });
/// After the holding screen, it takes a moment until the window can be seen again. So long its picture stays, instead of the
/// dark cover for a blink. If something private is on the screen then, the cover comes after that.
const RETURN: Duration = Duration::from_secs(1);
/// How often the disk is looked at.
const DISK: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 2000 });

/// So much stays free on the disk, whatever happens. A full disk would also stop the database.
const SPARE: u64 = 1_000_000_000;
/// How many bytes one second of a recording has, at 8 Mbit/s with the sound. One that is made together with a stream has the
/// bitrate of the stream.
const SECOND: u64 = 1_020_000;

/// How much space is left where this folder is. Tests pretend.
pub type FreeSpace = Arc<dyn Fn(&Path) -> io::Result<u64> + Send + Sync>;

/// How long a recording could still be, if `written` bytes are there already. Converting it needs its size once more for
/// a moment (REC-05).
#[must_use]
pub fn time_left(free: u64, written: u64) -> Duration {
    time_for(free, written, SECOND)
}

/// The same with `second` bytes in each second.
fn time_for(free: u64, written: u64, second: u64) -> Duration {
    let usable = free.saturating_sub(SPARE).saturating_sub(written);
    Duration::from_secs(usable / (2 * second))
}

/// With less than this, a recording does not begin.
const LEAST: Duration = Duration::from_secs(60);

/// Why there is no recording, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordProblem {
    #[error(transparent)]
    Window(#[from] CaptureProblem),
    #[error("There is not enough space on the disk for a recording.")]
    NoSpace,
    #[error("The recording could not be saved in this folder.")]
    Folder(String),
    #[error("This computer could not make a video.")]
    Video(String),
}

impl RecordProblem {
    /// The technical reason, for whoever helps the user.
    #[must_use]
    pub fn details(&self) -> Option<&str> {
        match self {
            RecordProblem::Window(CaptureProblem::Failed(reason))
            | RecordProblem::Folder(reason)
            | RecordProblem::Video(reason) => Some(reason),
            _ => None,
        }
    }
}

/// Why a recording is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Somebody stopped it.
    Asked,
    /// The disk is nearly full (REC-05).
    DiskFull,
    /// ffmpeg went away or hung, and this is what it said last.
    Failed(String),
}

/// What came out of it. The file can be played in every case, unless ffmpeg wrote nothing at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub file: PathBuf,
    pub length: Duration,
    pub bytes: u64,
    pub why: Why,
}

/// Makes recordings.
pub struct Recorder {
    pub ffmpeg: Arc<Ffmpeg>,
    pub window: Arc<dyn WindowCapture>,
    pub speakers: Arc<dyn Speakers>,
    pub free_space: FreeSpace,
    /// How to reach YouTube.
    pub dial: Arc<dyn Dial>,
}

/// How much is really free, for [`Recorder`].
#[must_use]
pub fn disk() -> FreeSpace {
    Arc::new(|folder| fs4::available_space(folder))
}

/// Records the window of the app. The app uses [`Recorder`]. Tests can pretend, without a window and without ffmpeg.
pub trait RecordWindow: Send + Sync {
    /// Can it work on this system at all?
    fn is_possible(&self) -> bool;

    /// See [`Recorder::start`].
    fn start(
        &self,
        session: SessionId,
        folder: &Path,
        name: &str,
    ) -> Result<Arc<dyn Running>, RecordProblem>;

    /// See [`Recorder::go_live`].
    fn go_live(
        &self,
        session: SessionId,
        target: Target,
    ) -> Result<Arc<dyn Streaming>, RecordProblem>;

    /// See [`Ffmpeg::convert`].
    fn convert(&self, recording: &Path) -> Result<PathBuf, String>;

    /// Hobha is closing. A conversion that runs ends at once and leaves the recording as it was.
    fn give_up(&self);
}

/// What others see of the window, in a video or in a stream. Nothing here ever waits, also while somebody waits for `stop`.
pub trait OnAir: Send + Sync {
    /// Something else than the conversation will be on the screen. When this returns, it cannot get into the video.
    fn cover(&self);

    /// The conversation is on the screen now, and nothing else.
    fn uncover(&self);

    /// Puts the holding screen into the video, and silence (LIV-07). When this returns, nothing that comes from now on gets
    /// into it, whatever `uncover` says. A stream also takes back what was not sent yet. Says how long ago that began, which
    /// is no time at all for a recording alone.
    fn hold(&self) -> Duration;

    /// The holding screen goes. What is said from now on is heard, and the window is seen if it is not covered.
    fn come_back(&self);

    /// Why no new picture comes, if that is so. The recording goes on with the last one.
    fn problem(&self) -> Option<CaptureProblem>;
}

/// A file that is being written.
pub trait Filing: Send + Sync {
    fn file(&self) -> &Path;

    /// How long it can still go on before the disk is too full. Nothing if nobody knows.
    fn time_left(&self) -> Option<Duration>;

    /// It can end by itself, for example if the disk is full. Then `stop` says why, without waiting.
    fn is_over(&self) -> bool;

    /// Ends it, and waits until the file is complete. That takes a moment, so not on a thread that has other work. Only
    /// the first one who calls this is told what came out of it.
    fn stop(&self) -> Recorded;
}

/// A recording that runs.
pub trait Running: OnAir + Filing {}

impl<T: OnAir + Filing> Running for T {}

/// A stream that runs (LIV-01). One encoder makes it and, if the user wants, a file of it (LIV-04).
pub trait Streaming: OnAir {
    /// The holding screen comes, but everything before it is still sent. For the end of a conversation.
    fn rest(&self);

    /// Writes what is seen from now on into a new file `name` in `folder`, as late as it is sent.
    fn record(&self, folder: &Path, name: &str) -> Result<Arc<dyn Filing>, RecordProblem>;

    fn health(&self) -> Health;

    /// Hobha has given up to reach YouTube, and the user wants it to try again.
    fn try_again(&self);

    /// Nothing more is added. What waits is still sent, and then a few seconds of the holding screen. It does not wait for
    /// that: see `is_over`.
    fn end(&self);

    /// Hobha is closing. What waits is taken back, and the stream ends with the holding screen in a moment.
    fn end_at_once(&self);

    fn is_over(&self) -> bool;

    /// Why it ended by itself, for developers. Nothing if somebody wanted it to.
    fn broke(&self) -> Option<String>;
}

/// Records with ffmpeg. It stops when this is dropped.
pub struct Recording {
    shared: Arc<Shared>,
    file: PathBuf,
    free_space: FreeSpace,
    worker: Mutex<Option<JoinHandle<Recorded>>>,
}

/// Whether the holding screen is on (LIV-07).
#[derive(Clone, Copy)]
enum Hold {
    On,
    /// Since then it is off, if it ever was on.
    Off(Option<Instant>),
}

/// What the threads of one recording have in common.
struct Shared {
    /// So many pictures come before the clock starts.
    lead: u32,
    /// A stream begins with the holding screen, until the window is seen for the first time (LIV-03). A recording begins
    /// with the cover.
    begins_held: bool,
    seen: Arc<Seen>,
    hold: Mutex<Hold>,
    /// Lets the sound into the recording.
    gate: OnceLock<Gate>,
    child: Mutex<Child>,
    said: Said,
    stop: AtomicBool,
    /// The first reason to stop counts.
    why: OnceLock<Why>,
    /// The sound ends where the pictures ended.
    ends: OnceLock<Instant>,
    pictures: AtomicU64,
}

/// Either the pictures or the sound can be further on than the other, and from before the click both have to go.
fn safe_from(pictures: u64, lead: u32, sound: Duration) -> Duration {
    // The next picture may have been chosen already. The one after it asks again, and has to wait for the lock of `hold`.
    time_of(pictures + 1).max(time_of(lead.into()) + sound)
}

impl Shared {
    fn stop(&self, why: Why) {
        let _ = self.why.set(why); // there was a reason before
        self.stop.store(true, Ordering::Relaxed);
    }

    fn stops(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Says from where on nothing from before this moment is in the video any more, neither in the pictures nor in the
    /// sound. It is counted from the beginning of the video.
    fn hold(&self) -> Duration {
        let mut hold = lock(&self.hold);
        *hold = Hold::On;
        let pictures = self.pictures.load(Ordering::Relaxed);
        let sound = self.gate.get().map(Gate::close).unwrap_or_default();
        safe_from(pictures, self.lead, sound)
    }

    fn come_back(&self) {
        let mut hold = lock(&self.hold);
        if let Hold::On = *hold {
            let now = Instant::now();
            *hold = Hold::Off(Some(now));
            if let Some(gate) = self.gate.get() {
                gate.open(now);
            }
        }
    }
}

impl Recorder {
    /// Begins to record what is heard and seen of `session`, in a new file `name` in `folder`. It takes up to a few seconds
    /// until the first picture is there, so not on a thread that has other work. It begins covered (LIV-06).
    pub fn start(
        &self,
        session: SessionId,
        folder: &Path,
        name: &str,
    ) -> Result<Recording, RecordProblem> {
        let no_folder = |error: io::Error| RecordProblem::Folder(error.to_string());
        fs::create_dir_all(folder).map_err(no_folder)?;
        let free = (self.free_space)(folder).map_err(no_folder)?;
        if time_left(free, 0) < LEAST {
            return Err(RecordProblem::NoSpace);
        }
        let encoder = self.ffmpeg.encoder().map_err(RecordProblem::Video)?;
        let holding = holding().map_err(RecordProblem::Video)?;

        let seen = Arc::new(Seen::default());
        let watching = self.window.watch(seen.clone())?;
        wait_for_first(&seen)?;

        let (door, sound) = SoundDoor::open().map_err(|e| RecordProblem::Video(e.to_string()))?;
        let file = new_file(folder, name).map_err(no_folder)?;
        let (mut child, said) = self
            .ffmpeg
            .record(encoder, &sound, &file)
            .map_err(|reason| {
                let _ = fs::remove_file(&file); // it is still empty
                RecordProblem::Video(reason)
            })?;
        let sources = Sources {
            pipe: child.stdin.take(),
            door,
            speakers: self.speakers.clone(),
            session,
            disk: Some((file.clone(), self.free_space.clone())),
            holding,
        };
        let shared = Arc::new(Shared {
            lead: LEAD,
            begins_held: false,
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
        let (begins, begun) = channel();
        let worker = {
            let (shared, file) = (shared.clone(), file.clone());
            thread::Builder::new()
                .name("recording".into())
                .spawn(move || {
                    let _watching = watching;
                    let (length, why) = film(&shared, sources, &begins);
                    Recorded {
                        length,
                        bytes: size(&file),
                        file,
                        why,
                    }
                })
        };
        let recording = Recording {
            shared,
            file,
            free_space: self.free_space.clone(),
            worker: Mutex::new(worker.ok()),
        };
        if begun.recv_timeout(AWAKE).is_ok() {
            return Ok(recording);
        }
        // Nothing of the conversation is in the file yet.
        let _ = lock(&recording.shared.child).kill();
        let file = recording.file.clone();
        let reason = match recording.stop().why {
            Why::Failed(reason) => reason,
            _ => "the encoder did not begin".into(),
        };
        let _ = fs::remove_file(file);
        Err(RecordProblem::Video(reason))
    }
}

impl RecordWindow for Recorder {
    fn is_possible(&self) -> bool {
        cfg!(any(windows, target_os = "macos"))
    }

    fn start(
        &self,
        session: SessionId,
        folder: &Path,
        name: &str,
    ) -> Result<Arc<dyn Running>, RecordProblem> {
        Ok(Arc::new(Recorder::start(self, session, folder, name)?))
    }

    fn go_live(
        &self,
        session: SessionId,
        target: Target,
    ) -> Result<Arc<dyn Streaming>, RecordProblem> {
        Ok(Arc::new(Recorder::go_live(self, session, target)?))
    }

    fn convert(&self, recording: &Path) -> Result<PathBuf, String> {
        self.ffmpeg.convert(recording)
    }

    fn give_up(&self) {
        self.ffmpeg.give_up();
    }
}

impl OnAir for Recording {
    fn cover(&self) {
        self.shared.seen.cover();
    }

    fn uncover(&self) {
        self.shared.seen.uncover(Instant::now());
    }

    fn hold(&self) -> Duration {
        self.shared.hold();
        Duration::ZERO
    }

    fn come_back(&self) {
        self.shared.come_back();
    }

    fn problem(&self) -> Option<CaptureProblem> {
        self.shared.seen.problem()
    }
}

impl Filing for Recording {
    fn file(&self) -> &Path {
        &self.file
    }

    fn time_left(&self) -> Option<Duration> {
        let free = (self.free_space)(self.file.parent()?).ok()?;
        Some(time_left(free, size(&self.file)))
    }

    fn is_over(&self) -> bool {
        lock(&self.worker)
            .as_ref()
            .is_none_or(JoinHandle::is_finished)
    }

    fn stop(&self) -> Recorded {
        self.shared.stop(Why::Asked);
        // Taken out first, so that nobody else waits for the lock while this waits for the thread.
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

impl Drop for Recording {
    fn drop(&mut self) {
        self.shared.stop(Why::Asked);
    }
}

/// The first picture also proves that Hobha is allowed to take them.
fn wait_for_first(seen: &Seen) -> Result<(), RecordProblem> {
    let deadline = Instant::now() + FIRST;
    while seen.count() == 0 {
        match seen.problem() {
            Some(problem @ (CaptureProblem::NoPermission | CaptureProblem::Unsupported)) => {
                return Err(problem.into());
            }
            problem if Instant::now() > deadline => {
                let none = || CaptureProblem::Failed("no picture came".into());
                return Err(problem.unwrap_or_else(none).into());
            }
            _ => thread::sleep(Duration::from_millis(5)),
        }
    }
    Ok(())
}

/// An empty file whose name is free, also for the MP4 that comes of it.
fn new_file(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let name = file_name(name);
    let mut number = 1;
    loop {
        let numbered = match number {
            1 => name.clone(),
            _ => format!("{name} ({number})"),
        };
        let file = folder.join(format!("{numbered}.mkv"));
        let video = folder.join(format!("{numbered}.mp4"));
        if !video.exists() {
            match File::create_new(&file) {
                Ok(_) => return Ok(file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        number += 1;
    }
}

/// A name that every system accepts. The topic of a conversation can have any letters.
fn file_name(name: &str) -> String {
    let allowed = |c: char| !c.is_control() && !r#"<>:"/\|?*"#.contains(c);
    let name: String = name
        .chars()
        .map(|c| if allowed(c) { c } else { ' ' })
        .collect();
    let words = name.split_whitespace().collect::<Vec<_>>().join(" ");
    // Letters can have up to four bytes, and a name at most 255 on most systems.
    let short: String = words.chars().take(60).collect();
    let short = short.trim_matches([' ', '.']);
    if short.is_empty() {
        "Recording".into()
    } else {
        short.into()
    }
}

fn size(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |data| data.len())
}

/// Where everything of a recording comes from and goes to.
struct Sources {
    pipe: Option<ChildStdin>,
    door: SoundDoor,
    speakers: Arc<dyn Speakers>,
    session: SessionId,
    /// The file that fills the disk, if there is one.
    disk: Option<(PathBuf, FreeSpace)>,
    /// The holding screen, ready to be shown at once.
    holding: Vec<u8>,
}

/// Gives ffmpeg pictures and sound, until somebody stops it or ffmpeg goes away. Tells `begins` when it really records, and
/// where its clock has the zero. Says how long the video is, and why it ended.
fn film(shared: &Arc<Shared>, sources: Sources, begins: &Sender<Instant>) -> (Duration, Why) {
    let Sources {
        pipe,
        door,
        speakers,
        session,
        disk,
        holding,
    } = sources;
    let (give_tape, tape) = channel();
    let sound = {
        let shared = shared.clone();
        thread::spawn(move || write_sound(&shared, door, &tape))
    };
    let guard = {
        let shared = shared.clone();
        thread::spawn(move || watch_over(&shared, disk.as_ref()))
    };
    let mut started = Instant::now();
    if let Some(mut pipe) = pipe {
        let mut frame = vec![0; BYTES];
        if shared.begins_held {
            frame.copy_from_slice(&holding);
        } else {
            cover(&mut frame);
        }
        if (0..shared.lead).all(|_| write_picture(shared, &mut pipe, &frame)) {
            // From now on, both follow the clock. The pictures before it have silence.
            let now = Instant::now();
            started = now - time_of(u64::from(shared.lead));
            let tape = speakers.record(session, now, PICTURE_DELAY);
            let _ = shared.gate.set(tape.gate());
            let _ = give_tape.send(tape);
            let _ = begins.send(started);
            write_pictures(shared, pipe, frame, &holding, started);
        }
    }
    let length = time_of(shared.pictures.load(Ordering::Relaxed));
    let _ = shared.ends.set(started + length);
    drop(give_tape);
    let _ = guard.join();

    // Both inputs are closed now, or will be in a moment, so ffmpeg finishes the file.
    let ended = wait(&shared.child, FINISH);
    let _ = sound.join();
    let why = match (shared.why.get(), ended) {
        (Some(why @ (Why::DiskFull | Why::Failed(_))), _) => why.clone(),
        (_, Ok(status)) if status.success() => Why::Asked,
        (_, Ok(status)) => Why::Failed(format!("{status}\n{}", shared.said.text())),
        (_, Err(error)) => Why::Failed(format!("{error}\n{}", shared.said.text())),
    };
    (length, why)
}

/// When this picture is seen in the video.
fn time_of(picture: u64) -> Duration {
    Duration::from_micros(picture * 1_000_000 / u64::from(FPS))
}

/// Says no if ffmpeg does not want it any more, and then stops the recording.
fn write_picture(shared: &Shared, pipe: &mut ChildStdin, frame: &[u8]) -> bool {
    if pipe.write_all(frame).is_ok() {
        shared.pictures.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    // It says why a little later than it closes the pipe.
    let _ = wait(&shared.child, Duration::from_secs(2));
    thread::sleep(Duration::from_millis(50));
    shared.stop(Why::Failed(shared.said.text()));
    false
}

/// What is in the picture that is written now.
enum Shows {
    Cover,
    Holding,
    Window(Came),
}

/// `frame` is what the video began with.
fn write_pictures(
    shared: &Shared,
    mut pipe: ChildStdin,
    mut frame: Vec<u8>,
    holding: &[u8],
    started: Instant,
) {
    let mut fitter = Fitter::default();
    let mut shows = if shared.begins_held {
        Shows::Holding
    } else {
        Shows::Cover
    };
    // A picture that is too new for the moment that is written now.
    let mut next: Option<Came> = None;
    let mut stopped = None;
    loop {
        let due = started + time_of(shared.pictures.load(Ordering::Relaxed));
        if shared.stops() {
            let stopped = *stopped.get_or_insert_with(Instant::now);
            if due >= stopped || stopped.elapsed() > REST {
                return;
            }
        }
        // If it is late, it writes without waiting until it has caught up. So the file never gets shorter than the time.
        thread::sleep(due.saturating_duration_since(Instant::now()));
        // First whether it is held, and then what can be seen. The other way round, an old picture could slip through.
        let hold = *lock(&shared.hold);
        let visible = match hold {
            Hold::On => None,
            Hold::Off(_) => shared.seen.visible(Instant::now()),
        };
        let returns = match hold {
            Hold::Off(Some(since)) => since.elapsed() < RETURN,
            _ => shared.begins_held, // the window was not seen yet
        };
        if visible.is_none() {
            let holds = matches!(hold, Hold::On) || (returns && matches!(shows, Shows::Holding));
            match (&shows, holds) {
                (Shows::Holding, true) | (Shows::Cover, false) => {}
                (_, true) => {
                    frame.copy_from_slice(holding);
                    shows = Shows::Holding;
                }
                (_, false) => {
                    cover(&mut frame);
                    shows = Shows::Cover;
                }
            }
            next = None;
        } else if next.is_none() {
            next = visible;
        }
        // While it is behind, it repeats the old picture. Otherwise the new one would be seen before it is heard. Only the
        // very last picture shows what is there by then, or what was on the screen at the end would be missing.
        let until = due + time_of(1);
        let is_last = stopped.is_some_and(|stopped| until >= stopped);
        if let Some(new) = next.take_if(|new| is_last || new.at <= until) {
            let is_same =
                matches!(&shows, Shows::Window(old) if Arc::ptr_eq(&old.picture, &new.picture));
            if !is_same && let Err(reason) = fitter.fit(&new.picture, &mut frame) {
                eprintln!("A picture could not be recorded: {reason}");
                cover(&mut frame);
            }
            shows = Shows::Window(new);
        }
        if !write_picture(shared, &mut pipe, &frame) {
            return;
        }
    }
}

/// Stops the recording before the disk is full, and ends ffmpeg if it hangs.
fn watch_over(shared: &Shared, disk: Option<&(PathBuf, FreeSpace)>) {
    let (mut looked, mut moved) = (Instant::now(), Instant::now());
    let mut pictures = 0;
    while !shared.stops() {
        thread::sleep(Duration::from_millis(20));
        let now = shared.pictures.load(Ordering::Relaxed);
        if now != pictures {
            (pictures, moved) = (now, Instant::now());
        } else if moved.elapsed() > STUCK {
            shared.stop(Why::Failed(format!("ffmpeg hung\n{}", shared.said.text())));
            let _ = lock(&shared.child).kill(); // and so nobody waits for its pipe any more
        }
        if looked.elapsed() >= DISK {
            looked = Instant::now();
            if disk.is_some_and(|(file, free_space)| is_full(file, free_space, SECOND)) {
                shared.stop(Why::DiskFull);
            }
        }
    }
}

/// If nobody knows how much is free, that is no reason to stop.
fn is_full(file: &Path, free_space: &FreeSpace, second: u64) -> bool {
    let free = free_space(file.parent().unwrap_or(file));
    free.is_ok_and(|free| time_for(free, size(file), second).is_zero())
}

/// Where ffmpeg fetches the sound. Another program on this computer cannot take it, because it does not know the secret
/// part of the address.
struct SoundDoor {
    listener: TcpListener,
    path: String,
}

impl SoundDoor {
    fn open() -> io::Result<(SoundDoor, String)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let mut secret = [0; 16];
        getrandom::fill(&mut secret).map_err(io::Error::other)?;
        let path = format!("/{:032x}", u128::from_le_bytes(secret));
        let address = format!("http://{}{path}", listener.local_addr()?);
        Ok((SoundDoor { listener, path }, address))
    }

    /// Waits for ffmpeg. Nothing if the recording is over before.
    fn wait(&self, shared: &Shared) -> Option<TcpStream> {
        while shared.ends.get().is_none() {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Ok(Some(stream)) = self.greet(stream) {
                        return Some(stream);
                    }
                }
                Err(_) => thread::sleep(Duration::from_millis(2)),
            }
        }
        None
    }

    fn greet(&self, stream: TcpStream) -> io::Result<Option<TcpStream>> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut lines = BufReader::new(io::Read::take(&stream, 8192)).lines();
        let first = lines.next().transpose()?.unwrap_or_default();
        if first.split(' ').nth(1) != Some(&self.path) {
            return Ok(None);
        }
        for line in lines {
            if line?.is_empty() {
                break;
            }
        }
        (&stream).write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: audio/x-raw\r\nConnection: close\r\n\r\n",
        )?;
        Ok(Some(stream))
    }
}

fn write_sound(shared: &Shared, door: SoundDoor, tape: &Receiver<Tape>) {
    let Some(mut stream) = door.wait(shared) else {
        return;
    };
    drop(door);
    // ffmpeg takes no more pictures if it has no sound for them.
    let silence = vec![0; shared.lead as usize * RATE / FPS as usize * size_of::<[f32; 2]>()];
    if stream.write_all(&silence).is_err() {
        return;
    }
    let Ok(mut tape) = tape.recv() else {
        return;
    };
    let mut frames = vec![[0.0; 2]; RATE / 10];
    let mut bytes = Vec::new();
    loop {
        // Read before the sound, so that nothing is left out when it ends just now.
        let ends = shared.ends.get().copied();
        let count = tape.read(&mut frames, ends.unwrap_or_else(Instant::now));
        bytes.clear();
        for value in frames[..count].iter().flatten() {
            bytes.extend(value.to_le_bytes());
        }
        // If ffmpeg is gone, whoever writes the pictures notices it too.
        if stream.write_all(&bytes).is_err() || (ends.is_some() && count < frames.len()) {
            return;
        }
        if count < frames.len() {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod with_ffmpeg;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffmpeg::free_name;

    #[test]
    fn rec_02_a_topic_becomes_a_name_that_every_system_accepts() {
        assert_eq!(file_name("14.05 Cars: yes/no?"), "14.05 Cars yes no");
        assert_eq!(file_name("  ..  "), "Recording");
        assert_eq!(file_name("a\nb\0c"), "a b c");
        assert_eq!(file_name(&"ö".repeat(300)).chars().count(), 60);
        assert_eq!(file_name("The end..."), "The end");
    }

    #[test]
    fn liv_07_a_cut_counts_from_the_later_one_of_picture_and_sound() {
        let seconds = Duration::from_secs;
        assert_eq!(safe_from(149, 30, seconds(1)), seconds(5));
        assert_eq!(safe_from(149, 30, seconds(5)), seconds(6));
    }

    #[test]
    fn rec_05_the_space_for_converting_and_a_spare_part_are_left_free() {
        let gb = 1_000_000_000;
        assert_eq!(time_left(0, 0), Duration::ZERO);
        assert_eq!(time_left(gb, 0), Duration::ZERO);
        // Two hours fit into about 16 GB: once as MKV, once more as MP4, and 1 GB that nobody touches.
        let hours = time_left(16 * gb, 0).as_secs_f64() / 3600.0;
        assert!((2.0..2.1).contains(&hours), "{hours}");
        assert_eq!(time_left(5 * gb, 4 * gb), Duration::ZERO);
    }

    #[test]
    fn rec_02_a_recording_never_takes_the_name_of_another() {
        let folder = std::env::temp_dir().join(format!("hobha-names-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&folder).unwrap();
        let made = |file: io::Result<PathBuf>| {
            file.unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(made(new_file(&folder, "Cars")), "Cars.mkv");
        assert_eq!(made(new_file(&folder, "Cars")), "Cars (2).mkv");
        fs::write(folder.join("Cars (3).mp4"), "an old one").unwrap();
        assert_eq!(made(new_file(&folder, "Cars")), "Cars (4).mkv");
        assert_eq!(
            free_name(&folder.join("Cars (3).mp4")),
            folder.join("Cars (3) (2).mp4")
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
