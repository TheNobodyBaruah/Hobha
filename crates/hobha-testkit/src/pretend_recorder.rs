use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use hobha_domain::SessionId;
use hobha_media::{
    CaptureProblem, Filing, Health, Link, OnAir, RecordProblem, RecordWindow, Recorded, Running,
    Streaming, Target, Why,
};

/// Records and streams nothing, but writes a small file, and notes what it is told.
#[derive(Default)]
pub struct PretendRecorder {
    /// Such as on Linux.
    pub is_impossible: AtomicBool,
    /// Why it does not begin.
    pub refuses: Mutex<Option<RecordProblem>>,
    /// Why no stream begins.
    pub refuses_streams: Mutex<Option<RecordProblem>>,
    /// Why it cannot make an MP4.
    pub cannot_convert: AtomicBool,
    /// Where the last stream went.
    pub target: Mutex<Option<Target>>,
    pub shared: Arc<Shared>,
}

#[derive(Default)]
pub struct Shared {
    /// What happened, in this order: `start`, `uncover`, `cover`, `hold`, `come back`, `stop`, `convert` and `give up`. For a
    /// stream also `go live`, `record`, `rest`, `try again`, `end` and `end at once`.
    pub did: Mutex<Vec<&'static str>>,
    /// It ends by itself, for this reason.
    pub breaks: Mutex<Option<Why>>,
    /// The same for a stream.
    pub stream_breaks: Mutex<Option<String>>,
    /// How long it takes to begin, to stop and to convert.
    pub takes: Mutex<Duration>,
    pub problem: Mutex<Option<CaptureProblem>>,
    /// So much of a stream was not sent yet.
    pub unsent: Mutex<Duration>,
    /// Nothing means that all is well.
    pub link: Mutex<Option<Link>>,
}

impl Shared {
    fn did(&self, what: &'static str) {
        self.did.lock().unwrap().push(what);
    }

    fn wait(&self) {
        let takes = *self.takes.lock().unwrap();
        sleep(takes);
    }
}

impl PretendRecorder {
    /// What happened since the last time.
    #[must_use]
    pub fn did(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.shared.did.lock().unwrap())
    }
}

impl RecordWindow for PretendRecorder {
    fn is_possible(&self) -> bool {
        !self.is_impossible.load(Ordering::Relaxed)
    }

    fn start(
        &self,
        _: SessionId,
        folder: &Path,
        name: &str,
    ) -> Result<Arc<dyn Running>, RecordProblem> {
        self.shared.wait();
        if let Some(problem) = self.refuses.lock().unwrap().clone() {
            return Err(problem);
        }
        self.shared.did("start");
        Ok(Arc::new(PretendRecording {
            file: new_file(folder, name),
            shared: self.shared.clone(),
            stream_is_over: Arc::default(),
        }))
    }

    fn go_live(&self, _: SessionId, target: Target) -> Result<Arc<dyn Streaming>, RecordProblem> {
        self.shared.wait();
        if let Some(problem) = self.refuses_streams.lock().unwrap().clone() {
            return Err(problem);
        }
        *self.target.lock().unwrap() = Some(target);
        self.shared.did("go live");
        Ok(Arc::new(PretendStream {
            shared: self.shared.clone(),
            refuses: self.refuses.lock().unwrap().clone(),
            is_over: Arc::default(),
        }))
    }

    fn convert(&self, recording: &Path) -> Result<PathBuf, String> {
        self.shared.wait();
        self.shared.did("convert");
        if self.cannot_convert.load(Ordering::Relaxed) {
            return Err("a test wanted it".into());
        }
        let video = recording.with_extension("mp4");
        fs::rename(recording, &video).map_err(|error| error.to_string())?;
        Ok(video)
    }

    fn give_up(&self) {
        self.shared.did("give up");
        self.cannot_convert.store(true, Ordering::Relaxed);
    }
}

fn new_file(folder: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(folder).expect("a folder for a test");
    let name = name.replace(['?', '/'], "");
    let mut file = folder.join(format!("{name}.mkv"));
    let mut number = 2;
    while file.exists() || file.with_extension("mp4").exists() {
        file = folder.join(format!("{name} ({number}).mkv"));
        number += 1;
    }
    fs::write(&file, "pictures").expect("a file for a test");
    file
}

struct PretendRecording {
    file: PathBuf,
    shared: Arc<Shared>,
    stream_is_over: Arc<AtomicBool>,
}

impl OnAir for PretendRecording {
    fn cover(&self) {
        self.shared.did("cover");
    }

    fn uncover(&self) {
        self.shared.did("uncover");
    }

    fn hold(&self) -> Duration {
        self.shared.did("hold");
        Duration::ZERO
    }

    fn come_back(&self) {
        self.shared.did("come back");
    }

    fn problem(&self) -> Option<CaptureProblem> {
        self.shared.problem.lock().unwrap().clone()
    }
}

impl Filing for PretendRecording {
    fn file(&self) -> &Path {
        &self.file
    }

    fn time_left(&self) -> Option<Duration> {
        Some(Duration::from_secs(7200))
    }

    fn is_over(&self) -> bool {
        let breaks = self.shared.breaks.lock().unwrap().is_some();
        breaks || self.stream_is_over.load(Ordering::Relaxed)
    }

    fn stop(&self) -> Recorded {
        self.shared.wait();
        self.shared.did("stop");
        let why = self.shared.breaks.lock().unwrap().take();
        Recorded {
            file: self.file.clone(),
            length: Duration::from_secs(60),
            bytes: 8,
            why: why.unwrap_or(Why::Asked),
        }
    }
}

struct PretendStream {
    shared: Arc<Shared>,
    refuses: Option<RecordProblem>,
    is_over: Arc<AtomicBool>,
}

impl OnAir for PretendStream {
    fn cover(&self) {
        self.shared.did("cover");
    }

    fn uncover(&self) {
        self.shared.did("uncover");
    }

    fn hold(&self) -> Duration {
        self.shared.did("hold");
        *self.shared.unsent.lock().unwrap()
    }

    fn come_back(&self) {
        self.shared.did("come back");
    }

    fn problem(&self) -> Option<CaptureProblem> {
        self.shared.problem.lock().unwrap().clone()
    }
}

impl Streaming for PretendStream {
    fn rest(&self) {
        self.shared.did("rest");
    }

    fn record(&self, folder: &Path, name: &str) -> Result<Arc<dyn Filing>, RecordProblem> {
        if let Some(problem) = self.refuses.clone() {
            return Err(problem);
        }
        self.shared.did("record");
        Ok(Arc::new(PretendRecording {
            file: new_file(folder, name),
            shared: self.shared.clone(),
            stream_is_over: self.is_over.clone(),
        }))
    }

    fn health(&self) -> Health {
        let link = self.shared.link.lock().unwrap().clone();
        Health {
            link: link.unwrap_or(Link::Good),
            speed: 14_000,
        }
    }

    fn try_again(&self) {
        self.shared.did("try again");
    }

    fn end(&self) {
        self.shared.did("end");
        self.is_over.store(true, Ordering::Relaxed);
    }

    fn end_at_once(&self) {
        self.shared.did("end at once");
        self.is_over.store(true, Ordering::Relaxed);
    }

    fn is_over(&self) -> bool {
        self.broke().is_some() || self.is_over.load(Ordering::Relaxed)
    }

    fn broke(&self) -> Option<String> {
        self.shared.stream_breaks.lock().unwrap().clone()
    }
}
