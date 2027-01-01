//! Recordings with the real ffmpeg, of a window that does not exist. Each test opens the finished file and looks at what
//! is in it. `HOBHA_FFMPEG_DIR` says where ffmpeg is; `scripts/get_ffmpeg.py` prepares it.

use std::env;
use std::process::Command;
use std::sync::atomic::AtomicI32;
use std::sync::{Condvar, LazyLock, PoisonError};

use super::*;
use crate::window::Watching;
use crate::{Frame, Loudness, Mixer, Of, Picture, Scene, Spoken};

#[path = "live_tests.rs"]
mod live_tests;

const GREEN: [u8; 3] = [0, 200, 0];
const RED: [u8; 3] = [220, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
/// The cover, as red, green and blue.
const COVERED: [u8; 3] = [24, 28, 38];

/// The holding screen where [`Trial::colours`] looks, as red, green and blue. That is between its two lines of text.
fn held() -> [u8; 3] {
    let picture = holding().unwrap();
    let middle = (570 * crate::fit::WIDTH + 990) as usize * 4;
    [picture[middle + 2], picture[middle + 1], picture[middle]]
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// A window with one colour, which gives 60 pictures a second as long as `moves`.
struct Pretended {
    colour: Mutex<[u8; 3]>,
    moves: AtomicBool,
    /// Instead of pictures.
    problem: Option<CaptureProblem>,
}

impl Pretended {
    fn new(colour: [u8; 3]) -> Arc<Pretended> {
        Arc::new(Pretended {
            colour: Mutex::new(colour),
            moves: AtomicBool::new(true),
            problem: None,
        })
    }

    fn turns(&self, colour: [u8; 3]) {
        *lock(&self.colour) = colour;
    }
}

struct Window(Arc<Pretended>);

impl WindowCapture for Window {
    fn watch(&self, seen: Arc<Seen>) -> Result<Watching, CaptureProblem> {
        let window = self.0.clone();
        Watching::start(move |stop| {
            let mut last = None;
            while !stop.load(Ordering::Relaxed) {
                if let Some(problem) = &window.problem {
                    seen.fail(problem.clone());
                }
                let colour = *lock(&window.colour);
                let new = window.moves.load(Ordering::Relaxed) || last != Some(colour);
                if window.problem.is_none() && new {
                    last = Some(colour);
                    let [red, green, blue] = colour;
                    let picture = Picture {
                        width: 640,
                        height: 400,
                        bgra: [blue, green, red, 0].repeat(640 * 400),
                    };
                    seen.show(picture, Instant::now());
                }
                thread::sleep(ms(16));
            }
        })
    }
}

/// Real sounds, but no device.
#[derive(Default)]
struct Mixed(Mutex<Mixer>);

impl Mixed {
    fn beep(&self, session: SessionId) {
        let sound: Vec<Frame> = (0..RATE / 5)
            .map(|n| [(n as f32 * 0.13).sin() * 0.5; 2])
            .collect();
        let now = Instant::now();
        let mut mixer = lock(&self.0);
        let ticket = mixer.announce(Of::Speech(session), now);
        mixer.begin(ticket, sound, now);
    }
}

impl Speakers for Mixed {
    fn play(&self, _: Scene) {}
    fn try_voice(&self, _: Vec<f32>) {}
    fn say(&self, _: Spoken, _: Box<dyn FnOnce() + Send>) {}
    fn silence(&self, _: SessionId) {}
    fn set(&self, _: Loudness) {}
    fn record(&self, session: SessionId, started: Instant, delay: Duration) -> Tape {
        lock(&self.0).record(session, started, delay)
    }
}

/// How many recordings may still begin at the same time. Each of them needs a part of the computer, and these tests measure
/// tenths of a second. So a small computer, like those of GitHub, runs fewer: two with four cores, and eight with twelve.
static FREE: LazyLock<Mutex<usize>> = LazyLock::new(|| Mutex::new(places()));

fn places() -> usize {
    let cores = thread::available_parallelism().map_or(1, |cores| cores.get());
    (cores * 2 / 3).clamp(1, 8)
}

static ONE_IS_OVER: Condvar = Condvar::new();

/// Some of those places. The next test gets them when this one is dropped.
struct Place(usize);

impl Place {
    fn wait(wanted: usize) -> Place {
        let wanted = wanted.min(places());
        let free = ONE_IS_OVER.wait_while(lock(&FREE), |free| *free < wanted);
        *free.unwrap_or_else(PoisonError::into_inner) -= wanted;
        Place(wanted)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        *lock(&FREE) += self.0;
        ONE_IS_OVER.notify_all();
    }
}

struct Trial {
    folder: PathBuf,
    window: Arc<Pretended>,
    sounds: Arc<Mixed>,
    /// In gigabytes.
    free: Arc<AtomicI32>,
    recorder: Recorder,
    session: SessionId,
    _place: Place,
}

fn ffmpeg() -> Arc<Ffmpeg> {
    let folder = env::var_os("HOBHA_FFMPEG_DIR").expect("HOBHA_FFMPEG_DIR is not set");
    Arc::new(Ffmpeg::new(Path::new(&folder)))
}

impl Trial {
    fn new(window: Arc<Pretended>) -> Trial {
        Trial::with(window, 1)
    }

    fn with(window: Arc<Pretended>, places: usize) -> Trial {
        let folder = env::temp_dir().join(format!("hobha-recording-{}", uuid::Uuid::new_v4()));
        let (sounds, free) = (Arc::new(Mixed::default()), Arc::new(AtomicI32::new(100)));
        let pretended = free.clone();
        let recorder = Recorder {
            ffmpeg: ffmpeg(),
            window: Arc::new(Window(window.clone())),
            speakers: sounds.clone(),
            free_space: Arc::new(move |_| {
                Ok(pretended.load(Ordering::Relaxed) as u64 * 1_000_000_000)
            }),
            dial: Arc::new(crate::Encrypted), // only streams use it
        };
        Trial {
            folder,
            window,
            sounds,
            free,
            recorder,
            session: SessionId(uuid::Uuid::new_v4()),
            _place: Place::wait(places),
        }
    }

    fn start(&self) -> Recording {
        let started = self.recorder.start(self.session, &self.folder, "A talk");
        started.expect("it begins")
    }

    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(&self.folder).unwrap();
        let mut names: Vec<_> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn decode(&self, file: &Path, arguments: &[&str]) -> Vec<u8> {
        let folder = env::var_os("HOBHA_FFMPEG_DIR").unwrap();
        let output = Command::new(Path::new(&folder).join("bin").join("ffmpeg"))
            .args(["-v", "error", "-i"])
            .arg(file)
            .args(arguments)
            .arg("pipe:1")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        output.stdout
    }

    /// The colour in the middle of the picture, 30 times in each second. All pictures are looked at as a whole too: none may
    /// have a colour from `never`.
    fn colours(&self, file: &Path, never: Option<[u8; 3]>) -> Vec<[u8; 3]> {
        if never.is_some() {
            self.look(file, &["-fps_mode", "passthrough"], never); // really all, also if two are close together
        }
        // ffmpeg would guess how many there are, and can be wrong.
        self.look(file, &["-r", &FPS.to_string()], None)
    }

    fn look(&self, file: &Path, which: &[&str], never: Option<[u8; 3]>) -> Vec<[u8; 3]> {
        const W: usize = 32;
        const H: usize = 18;
        let small = format!("scale={W}:{H}:flags=neighbor");
        let arguments = ["-vf", &small, "-pix_fmt", "rgb24", "-f", "rawvideo"];
        let bytes = self.decode(file, &[which, &arguments].concat());
        let pictures = bytes.as_chunks::<3>().0.as_chunks::<{ W * H }>().0;
        pictures
            .iter()
            .enumerate()
            .map(|(number, picture)| {
                for pixel in picture {
                    let bad = never.is_some_and(|never| within(30, *pixel, never));
                    assert!(!bad, "{pixel:?} in picture {number}");
                }
                picture[H / 2 * W + W / 2]
            })
            .collect()
    }

    fn sound(&self, file: &Path) -> Vec<f32> {
        let bytes = self.decode(file, &["-ac", "1", "-f", "f32le"]);
        let values = bytes.as_chunks::<4>().0;
        values
            .iter()
            .map(|value| f32::from_le_bytes(*value))
            .collect()
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The same colour, apart from what a video loses. The cover and the holding screen are both dark, with only 24 between them,
/// so none may count as the other.
fn near(one: [u8; 3], other: [u8; 3]) -> bool {
    within(12, one, other)
}

fn within(most: u8, one: [u8; 3], other: [u8; 3]) -> bool {
    one.iter().zip(other).all(|(a, b)| a.abs_diff(b) < most)
}

#[test]
fn liv_07_the_tests_can_tell_the_holding_screen_from_the_cover() {
    let can_be_both = held()
        .iter()
        .zip(COVERED)
        .all(|(a, b)| a.abs_diff(b) < 2 * 12 - 1);
    assert!(!can_be_both, "{:?} and {COVERED:?}", held());
}

fn seconds_of(colours: &[[u8; 3]]) -> f64 {
    colours.len() as f64 / f64::from(FPS)
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_02_a_recording_becomes_an_mp4_with_picture_and_sound_together() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    let begun = Instant::now();
    // Three times, it turns white for a moment and beeps.
    let mut really = Vec::new();
    for _ in 0..3 {
        thread::sleep(ms(900));
        trial.window.turns(WHITE);
        really.push(begun.elapsed().as_secs_f64() + time_of(u64::from(LEAD)).as_secs_f64());
        trial.sounds.beep(trial.session);
        thread::sleep(ms(200));
        trial.window.turns(GREEN);
    }
    thread::sleep(ms(300));
    let recorded = recording.stop();
    let took = begun.elapsed().as_secs_f64();
    assert_eq!(recorded.why, Why::Asked);
    assert!(recorded.bytes > 10_000, "{recorded:?}");
    assert_eq!(recorded.bytes, size(&recorded.file));

    let video = trial.recorder.ffmpeg.convert(&recorded.file).unwrap();
    assert_eq!(trial.files(), ["A talk.mp4"]); // and the MKV is gone
    let colours = trial.colours(&video, None);
    let length = seconds_of(&colours);
    assert!((length - recorded.length.as_secs_f64()).abs() < 0.05);
    // Half a second is covered, before everything runs.
    let lead = time_of(u64::from(LEAD)).as_secs_f64();
    assert!((took + lead - length).abs() < 0.2, "{length} s of {took} s");

    let sound = trial.sound(&video);
    let sounded = sound.len() as f64 / RATE as f64;
    assert!(
        (sounded - length).abs() < 0.06,
        "{sounded} s of sound for {length} s"
    );
    let (flashes, beeps) = flashes_and_beeps(&colours, &sound);
    assert_eq!(
        (flashes.len(), beeps.len()),
        (3, 3),
        "{flashes:?} {beeps:?}"
    );
    println!("really {really:.2?}, pictures {flashes:.2?}, sound {beeps:.2?}");
    for (flash, beep) in flashes.iter().zip(&beeps) {
        // The pictures of this window are not late, but the sound waits for them all the same.
        let apart = beep - PICTURE_DELAY.as_secs_f64() - flash;
        assert!((-may_be_late()..0.08).contains(&apart), "{apart} s apart");
    }
}

/// By how many seconds a picture may come after its sound. GitHub's Mac is too slow for the recorder, which then repeats
/// the old picture: 0.11 s were measured there, while the sound was right. Everywhere else the strict limit counts, and
/// a picture that is too early is wrong on every computer.
fn may_be_late() -> f64 {
    let is_githubs_mac = cfg!(target_os = "macos") && env::var_os("GITHUB_ACTIONS").is_some();
    if is_githubs_mac { 0.2 } else { 0.08 }
}

/// The same for a stream, which is more work: 0.21 s were measured on GitHub's Mac.
fn may_be_late_in_a_stream() -> f64 {
    let late = may_be_late();
    if late > 0.1 { late + 0.15 } else { late }
}

/// The moments at which it turns white, and those at which it beeps, in seconds.
fn flashes_and_beeps(colours: &[[u8; 3]], sound: &[f32]) -> (Vec<f64>, Vec<f64>) {
    let flashes = (1..colours.len())
        .filter(|&n| near(colours[n], WHITE) && !near(colours[n - 1], WHITE))
        .map(|n| n as f64 / f64::from(FPS))
        .collect();
    let (mut beeps, mut quiet) = (Vec::new(), RATE);
    for (n, value) in sound.iter().enumerate() {
        quiet += 1;
        if value.abs() > 0.1 {
            if quiet > RATE / 4 {
                beeps.push(n as f64 / RATE as f64);
            }
            quiet = 0;
        }
    }
    (flashes, beeps)
}

#[cfg(unix)]
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_01_a_picture_is_never_seen_before_its_sound_when_the_computer_is_behind() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    let begun = Instant::now();
    thread::sleep(ms(1000));
    let id = lock(&recording.shared.child).id().to_string();
    let tell = |signal: &str| {
        let told = Command::new("kill").args([signal, &id]).status();
        assert!(told.unwrap().success());
    };
    tell("-STOP");
    thread::sleep(ms(700));
    trial.window.turns(WHITE);
    trial.sounds.beep(trial.session);
    thread::sleep(ms(300));
    tell("-CONT");
    // It is still behind when somebody stops it.
    let took = begun.elapsed() + time_of(u64::from(LEAD));
    let recorded = recording.stop();
    // Nothing is left out, although it was behind. A slow computer needs longer for the pauses above.
    let (length, took) = (recorded.length.as_secs_f64(), took.as_secs_f64());
    assert!((length - took).abs() < 0.2, "{length} s of {took} s");
    let colours = trial.colours(&recorded.file, None);
    let sound = trial.sound(&recorded.file);
    let (flashes, beeps) = flashes_and_beeps(&colours, &sound);
    assert_eq!(
        (flashes.len(), beeps.len()),
        (1, 1),
        "{flashes:?} {beeps:?}"
    );
    let early = beeps[0] - PICTURE_DELAY.as_secs_f64() - flashes[0];
    // It can be late, by the 0.3 s in which nothing moved, but not early.
    let late = 0.32 + may_be_late();
    assert!((-late..0.1).contains(&early), "{early} s too early");
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_06_another_screen_never_gets_into_the_file() {
    let trial = Trial::new(Pretended::new(RED));
    let recording = trial.start(); // the user is still in Settings
    thread::sleep(ms(700));
    trial.window.turns(GREEN);
    recording.uncover();
    thread::sleep(ms(1000));
    for _ in 0..3 {
        recording.cover();
        trial.window.turns(RED); // at once, as the page does it
        thread::sleep(ms(300));
        trial.window.turns(GREEN);
        recording.uncover();
        thread::sleep(ms(700));
    }
    recording.cover();
    trial.window.turns(RED);
    thread::sleep(ms(300));
    let recorded = recording.stop();
    let colours = trial.colours(&recorded.file, Some(RED));
    let green = colours
        .iter()
        .filter(|colour| near(**colour, GREEN))
        .count();
    let covered = colours
        .iter()
        .filter(|colour| near(**colour, COVERED))
        .count();
    assert_eq!(green + covered, colours.len());
    assert!(
        green > 25 && covered > 60,
        "{green} green, {covered} covered"
    );
    assert!(near(colours[0], COVERED) && near(colours[colours.len() - 1], COVERED));
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_01_a_still_page_and_a_late_fault_keep_the_last_picture() {
    let window = Pretended::new(GREEN);
    let trial = Trial::new(window.clone());
    let recording = trial.start();
    recording.uncover();
    thread::sleep(ms(100));
    window.moves.store(false, Ordering::Relaxed);
    thread::sleep(ms(1500));
    let recorded = recording.stop();
    let colours = trial.colours(&recorded.file, None);
    assert!(near(colours[colours.len() - 1], GREEN));
    assert!(seconds_of(&colours) > 1.4);
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_02_if_ffmpeg_dies_the_recording_ends_and_the_file_can_be_saved() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    thread::sleep(ms(5000));
    lock(&recording.shared.child).kill().unwrap();
    let deadline = Instant::now() + ms(5000);
    while !recording.is_over() {
        assert!(Instant::now() < deadline, "nobody noticed it");
        thread::sleep(ms(10));
    }
    let recorded = recording.stop();
    assert!(matches!(recorded.why, Why::Failed(_)), "{recorded:?}");
    let video = trial.recorder.ffmpeg.convert(&recorded.file).unwrap();
    let saved = seconds_of(&trial.colours(&video, None));
    assert!(saved > 3.0, "only {saved} s of 5");
}

#[cfg(unix)]
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_02_if_ffmpeg_hangs_the_recording_ends() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    thread::sleep(ms(500));
    let id = lock(&recording.shared.child).id().to_string();
    let stopped = Command::new("kill").args(["-STOP", &id]).status();
    assert!(stopped.unwrap().success());
    let deadline = Instant::now() + ms(8000);
    while !recording.is_over() {
        assert!(Instant::now() < deadline, "nobody noticed it");
        thread::sleep(ms(10));
    }
    let Why::Failed(reason) = recording.stop().why else {
        panic!("it failed");
    };
    assert!(reason.contains("hung"), "{reason}");
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_02_a_broken_off_file_is_saved_and_an_empty_one_is_kept() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    thread::sleep(ms(4000));
    let recorded = recording.stop();
    // As if the computer had been switched off.
    let bytes = fs::read(&recorded.file).unwrap();
    fs::write(&recorded.file, &bytes[..bytes.len() * 7 / 10]).unwrap();
    let video = trial.recorder.ffmpeg.convert(&recorded.file).unwrap();
    assert!(seconds_of(&trial.colours(&video, None)) > 0.5);
    assert_eq!(trial.files(), ["A talk.mp4"]);

    for nothing in [&b""[..], b"this is no video"] {
        let broken = trial.folder.join("broken.mkv");
        fs::write(&broken, nothing).unwrap();
        trial.recorder.ffmpeg.convert(&broken).unwrap_err();
        assert_eq!(trial.files(), ["A talk.mp4", "broken.mkv"]);
    }
}

/// Hobha is being closed. What was recorded must still be there at the next start.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_02_a_conversion_that_is_given_up_leaves_the_recording_as_it_was() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    thread::sleep(ms(300));
    let recorded = recording.stop();
    trial.recorder.ffmpeg.give_up();
    assert!(trial.recorder.ffmpeg.convert(&recorded.file).is_err());
    let left: Vec<_> = fs::read_dir(&trial.folder).unwrap().flatten().collect();
    assert_eq!(left.len(), 1);
    assert_eq!(size(&recorded.file), recorded.bytes);
}

/// The page can go to another screen while somebody waits for the end of the file.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_06_covering_never_waits_for_the_end() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = Arc::new(trial.start());
    let ending = {
        let recording = recording.clone();
        thread::spawn(move || recording.stop())
    };
    let mut longest = Duration::ZERO;
    while !ending.is_finished() {
        let asked = Instant::now();
        recording.cover();
        let _ = recording.is_over();
        longest = longest.max(asked.elapsed());
        thread::sleep(ms(1));
    }
    assert_eq!(ending.join().unwrap().why, Why::Asked);
    assert!(longest < ms(50), "{longest:?}");
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_05_it_stops_before_the_disk_is_full() {
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    thread::sleep(ms(800));
    assert!(!recording.is_over());
    trial.free.store(1, Ordering::Relaxed);
    let deadline = Instant::now() + ms(5000);
    while !recording.is_over() {
        assert!(Instant::now() < deadline, "it goes on");
        thread::sleep(ms(10));
    }
    let recorded = recording.stop();
    assert_eq!(recorded.why, Why::DiskFull);
    assert!(!trial.colours(&recorded.file, None).is_empty()); // the file is whole

    let refused = trial
        .recorder
        .start(trial.session, &trial.folder, "Another");
    assert_eq!(refused.err(), Some(RecordProblem::NoSpace));
    assert_eq!(trial.files(), ["A talk.mkv"]);
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_04_without_permission_or_ffmpeg_nothing_is_left_behind() {
    let forbidden = Arc::new(Pretended {
        problem: Some(CaptureProblem::NoPermission),
        colour: Mutex::new(GREEN),
        moves: AtomicBool::new(true),
    });
    let mut trial = Trial::new(forbidden);
    let start = |trial: &Trial| {
        let started = trial.recorder.start(trial.session, &trial.folder, "A talk");
        started.err().expect("it cannot begin")
    };
    assert_eq!(start(&trial), CaptureProblem::NoPermission.into());
    assert!(trial.files().is_empty());

    trial.recorder.window = Arc::new(Window(Pretended::new(GREEN)));
    trial.recorder.ffmpeg = Arc::new(Ffmpeg::new(Path::new("/nowhere")));
    let problem = start(&trial);
    assert!(matches!(problem, RecordProblem::Video(_)), "{problem:?}");
    assert!(problem.details().unwrap().contains("nowhere"));
    assert!(trial.files().is_empty());
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_01_an_encoder_that_does_not_work_is_never_chosen() {
    let ffmpeg = ffmpeg();
    let chosen = ffmpeg.encoder().unwrap();
    assert_eq!(ffmpeg.encoder().unwrap(), chosen);
    println!("{chosen:?}");
}

#[test]
fn sec_02_the_sound_is_only_for_who_knows_the_address() {
    let (door, address) = SoundDoor::open().unwrap();
    let place = address.strip_prefix("http://").unwrap();
    let (server, path) = place.split_once('/').unwrap();
    let ask = |path: &str| {
        let mut stream = TcpStream::connect(server).unwrap();
        // In one piece. If something still comes after the door has closed, the system says "reset" instead of "the end".
        let request = format!("GET /{path} HTTP/1.1\r\nHost: {server}\r\n\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let accepted = loop {
            match door.listener.accept() {
                Ok((accepted, _)) => break accepted,
                Err(_) => thread::sleep(ms(2)),
            }
        };
        let let_in = door.greet(accepted).unwrap().is_some();
        let mut answer = String::new();
        io::Read::read_to_string(&mut stream, &mut answer).unwrap();
        (let_in, answer.is_empty())
    };
    assert_eq!(ask("wrong"), (false, true));
    assert_eq!(ask(""), (false, true));
    assert_eq!(ask(path), (true, false));
}

/// The marks for LIV-07: the picture is there within 0.1 seconds after the click, and the sound is gone within 0.1.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_the_holding_screen_replaces_picture_and_sound_at_once() {
    let held = held();
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    let begun = Instant::now();
    let lead = time_of(u64::from(LEAD)).as_secs_f64();
    let at = || begun.elapsed().as_secs_f64() + lead;
    let beeps_for = |tenths: u32| {
        for _ in 0..tenths {
            trial.sounds.beep(trial.session);
            thread::sleep(ms(100));
        }
    };
    beeps_for(10);
    let clicked = at();
    recording.hold();
    trial.window.turns(RED); // what nobody may see
    beeps_for(5);
    // The page says that the conversation is on the screen, but the holding screen counts.
    recording.uncover();
    beeps_for(7);
    // Before it comes back, the page has hidden the words and says so.
    recording.cover();
    trial.window.turns(WHITE);
    recording.uncover();
    thread::sleep(ms(300));
    let back = at();
    recording.come_back();
    recording.come_back();
    beeps_for(10);
    let recorded = recording.stop();
    let colours = trial.colours(&recorded.file, Some(RED));
    let moment = |n: usize| n as f64 / f64::from(FPS);
    let of = |colour| {
        let mut those = (0..colours.len()).filter(|&n| near(colours[n], colour));
        (
            moment(those.next().unwrap()),
            moment(those.next_back().unwrap()),
        )
    };
    let ((from, to), (white, _)) = (of(held), of(WHITE));
    println!(
        "clicked {clicked:.2}, held from {from:.2} to {to:.2}, back {back:.2}, white {white:.2}"
    );
    // After a stall of the computer, the pictures that are missing are made up for with what counts now. So it can be too
    // early in the video, which hides more, but never too late.
    assert!(from - clicked < 0.1 + may_be_late());
    assert!((white - to) < 0.05, "nothing else is between them");
    assert!((-0.08..0.6 + may_be_late()).contains(&(white - back)));

    let sound = trial.sound(&recorded.file);
    let loud = |from: f64, to: f64| {
        let place = |seconds: f64| ((seconds * RATE as f64) as usize).min(sound.len());
        let part = &sound[place(from)..place(to)];
        part.iter().fold(0.0_f32, |most, one| most.max(one.abs()))
    };
    assert!(loud(clicked - 0.4, clicked - 0.1) > 0.1);
    assert!(
        loud(clicked + 0.1, back) < 0.001,
        "{}",
        loud(clicked + 0.1, back)
    );
    assert!(loud(back + 0.2, back + 0.6) > 0.1);
}

/// If nobody speaks, the holding screen goes at once, and the page opens the video only after that. So the voice is back before
/// the picture. The dark cover is not seen in between.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_on_the_way_back_the_picture_follows_the_sound_without_a_dark_moment() {
    let held = held();
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    thread::sleep(ms(700));
    recording.hold();
    recording.cover();
    trial.window.turns(WHITE);
    thread::sleep(ms(500));
    recording.come_back();
    trial.sounds.beep(trial.session);
    thread::sleep(ms(50)); // the page draws, and asks
    recording.uncover();
    thread::sleep(ms(1000));
    let recorded = recording.stop();
    let colours = trial.colours(&recorded.file, Some(RED));
    let first = colours.iter().position(|colour| near(*colour, held));
    let first = first.unwrap();
    let white = colours.iter().position(|colour| near(*colour, WHITE));
    let white = white.unwrap();
    assert!(
        colours[first..white]
            .iter()
            .all(|colour| near(*colour, held)),
        "something else is between them"
    );
    let sound = trial.sound(&recorded.file);
    let heard = sound.iter().position(|value| value.abs() > 0.05).unwrap();
    let later = white as f64 / f64::from(FPS) - heard as f64 / RATE as f64;
    println!("the picture is back {later:.2} s after the sound");
    assert!((0.3..0.55 + may_be_late()).contains(&later), "{later}");
}

/// If the user looks at something private when the holding screen goes, the cover takes its place.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_after_the_holding_screen_comes_the_cover_if_the_window_may_not_be_seen() {
    let held = held(); // before the recording, because it takes a while
    let trial = Trial::new(Pretended::new(GREEN));
    let recording = trial.start();
    recording.uncover();
    thread::sleep(ms(700));
    recording.cover();
    trial.window.turns(RED);
    thread::sleep(ms(200));
    recording.hold();
    thread::sleep(ms(300));
    recording.come_back();
    thread::sleep(ms(1400));
    let recorded = recording.stop();
    let colours = trial.colours(&recorded.file, Some(RED));
    assert!(colours.iter().any(|colour| near(*colour, held)));
    assert!(near(*colours.last().unwrap(), COVERED));
}
