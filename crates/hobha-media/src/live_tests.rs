//! Streams with the real ffmpeg, to a pretended YouTube on this computer. Each test looks at what has arrived there.

use std::net::TcpListener;
use std::process::Stdio;

use super::*;
use crate::flv::HEADER;
use crate::recorder::live::DELAY;
use crate::sender::youtube::{Here, KEY, YouTube, address};
use crate::{Link, StreamKey};

/// A window, a recorder and a YouTube that is not the real one.
struct Live {
    trial: Trial,
    youtube: YouTube,
}

fn target(delayed: bool) -> Target {
    Target {
        address: address(),
        key: StreamKey::new(KEY).unwrap(),
        small: true, // the encoder of the tests is slow
        delayed,
    }
}

impl Live {
    fn new() -> Live {
        let mut trial = Trial::with(Pretended::new(GREEN), 2);
        let youtube = YouTube::open();
        trial.recorder.dial = youtube.dial();
        Live { trial, youtube }
    }

    fn start(&self, delayed: bool) -> Stream {
        let stream = self
            .trial
            .recorder
            .go_live(self.trial.session, target(delayed))
            .expect("it begins");
        stream.uncover();
        stream
    }

    /// What arrived over one connection, as a file.
    fn arrived(&self, connection: usize) -> PathBuf {
        fs::create_dir_all(&self.trial.folder).unwrap();
        let mut bytes = HEADER.to_vec();
        for message in &self.youtube.all()[connection].messages {
            // YouTube takes the name of what follows away.
            let body = message.body.strip_prefix(b"\x02\x00\x0d@setDataFrame");
            let body = body.unwrap_or(&message.body);
            let length = (body.len() as u32).to_be_bytes();
            let at = message.at.to_be_bytes();
            bytes.push(message.kind);
            bytes.extend(&length[1..]);
            bytes.extend([at[1], at[2], at[3], at[0], 0, 0, 0]);
            bytes.extend(body);
            bytes.extend((body.len() as u32 + 11).to_be_bytes());
        }
        let file = self.trial.folder.join(format!("arrived {connection}.flv"));
        fs::write(&file, bytes).unwrap();
        file
    }

    fn sound(&self, file: &Path) -> Vec<f32> {
        let rate = RATE.to_string();
        let bytes = self
            .trial
            .decode(file, &["-ac", "1", "-ar", &rate, "-f", "f32le"]);
        let values = bytes.as_chunks::<4>().0.iter();
        values.map(|value| f32::from_le_bytes(*value)).collect()
    }
}

fn waits_for_the_end(stream: &Stream) -> Duration {
    let begun = Instant::now();
    while !stream.is_over() {
        assert!(begun.elapsed() < Duration::from_secs(20), "it never ends");
        thread::sleep(ms(10));
    }
    begun.elapsed()
}

/// One after the other: how long each colour is seen, in seconds.
fn parts(colours: &[[u8; 3]]) -> Vec<(&'static str, f64)> {
    let holding = held();
    let name = |colour: &[u8; 3]| match *colour {
        colour if near(colour, GREEN) => "green",
        colour if near(colour, WHITE) => "white",
        colour if near(colour, RED) => "red",
        colour if near(colour, holding) => "holding",
        colour if near(colour, COVERED) => "cover",
        _ => "between",
    };
    let mut parts: Vec<(&str, f64)> = Vec::new();
    for colour in colours {
        let name = name(colour);
        match parts.last_mut() {
            Some((last, length)) if *last == name => *length += 1.0 / f64::from(FPS),
            _ => parts.push((name, 1.0 / f64::from(FPS))),
        }
    }
    parts
}

fn names(parts: &[(&'static str, f64)]) -> Vec<&'static str> {
    parts.iter().map(|(name, _)| *name).collect()
}

fn is_loud(sound: &[f32]) -> bool {
    sound.iter().any(|value| value.abs() > 0.1)
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_03_a_stream_begins_and_ends_with_the_holding_screen_and_its_file_shows_the_same() {
    let live = Live::new();
    let stream = live.start(true);
    let begun = Instant::now();
    let file = stream.record(&live.trial.folder, "A talk").unwrap();
    thread::sleep(ms(1500));
    live.trial.window.turns(WHITE);
    live.trial.sounds.beep(live.trial.session);
    thread::sleep(ms(200));
    live.trial.window.turns(GREEN);
    thread::sleep(ms(1300));
    assert_eq!(stream.health().link, Link::Good);
    assert!(stream.health().speed > 0);
    let took = begun.elapsed().as_secs_f64();
    stream.end();
    let recorded = file.stop();
    let ending = waits_for_the_end(&stream);
    assert!(stream.broke().is_none(), "{:?}", stream.broke());
    // What waited is still sent, and then a second of the holding screen.
    assert!((ms(300)..ms(3000)).contains(&ending), "{ending:?}");

    let arrived = live.arrived(0);
    let colours = live.trial.colours(&arrived, None);
    let seen = parts(&colours);
    assert_eq!(
        names(&seen),
        ["holding", "green", "white", "green", "holding"],
        "{seen:?}"
    );
    assert!(seen[0].1 > DELAY as f64 / 1000.0 - 0.5, "{seen:?}");
    assert!((0.8..1.3).contains(&seen[4].1), "{seen:?}");
    let talk: f64 = seen[1..4].iter().map(|(_, length)| length).sum();
    assert!((took - 0.8..took + 0.2).contains(&talk), "{seen:?} {took}");
    let sound = live.sound(&arrived);
    let (flashes, beeps) = flashes_and_beeps(&colours, &sound);
    assert_eq!(
        (flashes.len(), beeps.len()),
        (1, 1),
        "{flashes:?} {beeps:?}"
    );
    // The first sound begins a little after the first picture.
    let all = &live.youtube.all()[0].messages;
    let first = all.iter().find(|one| one.kind == 8 && one.body[1] == 1);
    let begins = f64::from(first.unwrap().at) / 1000.0;
    let apart = begins + beeps[0] - PICTURE_DELAY.as_secs_f64() - flashes[0];
    assert!(
        (-may_be_late_in_a_stream()..0.1).contains(&apart),
        "{apart} s apart"
    );
    assert_eq!(
        live.youtube.all()[0].commands.last().unwrap(),
        "deleteStream"
    );
    // Almost nothing moved, but as much arrived as YouTube expects, and no picture is missing (LIV-05).
    let pictures = all.iter().filter(|one| one.kind == 9 && one.body[1] == 1);
    let (places, sizes): (Vec<u32>, Vec<usize>) =
        pictures.map(|one| (one.at, one.body.len())).unzip();
    let bits = sizes[1..].iter().sum::<usize>() as f64 * 8.0;
    let rate = bits / f64::from(places.last().unwrap() - places[0]) / 1000.0;
    assert!((7.9..8.5).contains(&rate), "{rate} Mbit/s");
    let gaps = places.windows(2).map(|two| two[1] - two[0]);
    assert!(gaps.max().unwrap() < 50, "{places:?}");
    // The file needs no filler.
    let size = fs::metadata(&recorded.file).unwrap().len() as f64;
    assert!(size * 8.0 / recorded.length.as_secs_f64() < 2e6, "{size}");

    assert_eq!(recorded.why, Why::Asked);
    let video = live.trial.recorder.ffmpeg.convert(&recorded.file).unwrap();
    let colours = live.trial.colours(&video, None);
    let kept = parts(&colours);
    assert_eq!(
        names(&kept),
        ["holding", "green", "white", "green"],
        "{kept:?}"
    );
    assert!((1.9..3.0).contains(&kept[0].1), "{kept:?}");
    let length = recorded.length.as_secs_f64();
    assert!(
        (seconds_of(&colours) - length).abs() < 0.1,
        "{length} {kept:?}"
    );
    let (flashes, beeps) = flashes_and_beeps(&colours, &live.sound(&video));
    assert_eq!((flashes.len(), beeps.len()), (1, 1));
}

/// The reason for the whole delay.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_the_holding_screen_takes_back_what_was_just_seen_and_heard() {
    for delayed in [true, false] {
        let live = Live::new();
        let stream = live.start(delayed);
        let file = stream.record(&live.trial.folder, "A talk").unwrap();
        thread::sleep(ms(2500));
        // With the delay, a whole sentence. Without it, only what is said at the moment of the click.
        live.trial.window.turns(RED);
        live.trial.sounds.beep(live.trial.session);
        thread::sleep(ms(if delayed { 1100 } else { 100 }));
        let ago = stream.hold();
        let most = if delayed { DELAY as u64 } else { 1000 };
        assert!((ms(most - 100)..ms(most + 100)).contains(&ago), "{ago:?}");
        // Somebody goes on speaking, and the user hears it. By now, what is sent comes from the encoder again.
        thread::sleep(ms(2300));
        live.trial.sounds.beep(live.trial.session);
        thread::sleep(ms(400));
        live.trial.window.turns(GREEN);
        thread::sleep(ms(300));
        stream.cover();
        stream.uncover();
        stream.come_back();
        thread::sleep(ms(1500));
        stream.end();
        let recorded = file.stop();
        waits_for_the_end(&stream);
        for file in [live.arrived(0), recorded.file] {
            let seen = parts(&live.trial.colours(&file, Some(RED)));
            assert!(!is_loud(&live.sound(&file)), "{delayed} {file:?}");
            let names = names(&seen);
            let wanted = ["holding", "green", "holding", "green"];
            assert!(names.starts_with(&wanted), "{delayed} {seen:?}");
            // The stream goes on all the time, and nothing is missing at the end.
            assert!(seen[2].1 > 0.9 && seen[3].1 > 0.9, "{seen:?}");
        }
    }
}

/// What was due already, but still waits for the network, was not seen by anybody either.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_the_holding_screen_takes_back_what_the_network_has_not_sent() {
    let live = Live::new();
    let stream = live.start(false);
    thread::sleep(ms(1500));
    live.youtube.gone.store(true, Ordering::Relaxed);
    thread::sleep(ms(500));
    live.trial.window.turns(RED);
    thread::sleep(ms(300));
    live.trial.window.turns(GREEN);
    // It leaves the queue of the delay, and there is no connection.
    thread::sleep(ms(1700));
    let ago = stream.hold();
    assert!(ago > ms(1900), "{ago:?}");
    live.youtube.gone.store(false, Ordering::Relaxed);
    thread::sleep(ms(1500));
    stream.end();
    waits_for_the_end(&stream);
    let connections = live.youtube.all().len();
    assert!(connections > 1);
    let seen = parts(
        &live
            .trial
            .colours(&live.arrived(connections - 1), Some(RED)),
    );
    assert_eq!(names(&seen), ["holding"], "{seen:?}");
}

/// The last words of a conversation belong to the stream (Q5).
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_07_after_the_conversation_the_holding_screen_takes_nothing_back() {
    let live = Live::new();
    let stream = live.start(true);
    let first = stream.record(&live.trial.folder, "A talk").unwrap();
    thread::sleep(ms(2000));
    live.trial.window.turns(WHITE);
    live.trial.sounds.beep(live.trial.session);
    thread::sleep(ms(500));
    let rests = Instant::now();
    stream.rest();
    live.trial.window.turns(RED);
    let between = rests.elapsed().as_secs_f64();
    let recorded = first.stop();
    assert!(!stream.is_over(), "the stream goes on without its file");
    thread::sleep(ms(500));
    // And a new file can begin.
    let second = stream.record(&live.trial.folder, "A talk").unwrap();
    thread::sleep(ms(3000));
    assert_eq!(second.stop().why, Why::Asked);
    stream.end();
    waits_for_the_end(&stream);
    let seen = parts(&live.trial.colours(&live.arrived(0), Some(RED)));
    assert_eq!(
        names(&seen),
        ["holding", "green", "white", "holding"],
        "{seen:?}"
    );
    assert!(seen[2].1 > 0.35 && seen[3].1 > 5.0, "{seen:?}");
    assert!(is_loud(&live.sound(&live.arrived(0))));
    let kept = parts(&live.trial.colours(&recorded.file, Some(RED)));
    // It ends at the click, which a slow computer can make a little later.
    assert!(
        names(&kept).starts_with(&["holding", "green", "white"]),
        "{kept:?}"
    );
    assert!(
        kept.get(3)
            .is_none_or(|(_, length)| *length < 0.25 + between),
        "{kept:?}, {between} s between"
    );
    assert_eq!(
        live.trial.files(),
        ["A talk (2).mkv", "A talk.mkv", "arrived 0.flv"]
    );
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_08_a_drop_of_the_network_does_not_touch_the_file() {
    let live = Live::new();
    let stream = live.start(false);
    let file = stream.record(&live.trial.folder, "A talk").unwrap();
    thread::sleep(ms(1500));
    live.youtube.gone.store(true, Ordering::Relaxed);
    thread::sleep(ms(700));
    assert!(matches!(stream.health().link, Link::Again(_)));
    live.youtube.gone.store(false, Ordering::Relaxed);
    thread::sleep(ms(2500));
    assert_eq!(stream.health().link, Link::Good);
    let recorded = file.stop();
    stream.end();
    waits_for_the_end(&stream);
    let (last, colours) = {
        let last = live.youtube.all().len() - 1;
        (last, live.trial.colours(&live.arrived(last), None))
    };
    assert!(last > 0);
    // It can be shown from its first picture on.
    assert!(near(colours[0], GREEN), "{:?}", parts(&colours));
    let length = seconds_of(&live.trial.colours(&recorded.file, None));
    assert!((length - recorded.length.as_secs_f64()).abs() < 0.1);
    assert!(length > 4.0, "{length}");
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn rec_05_a_full_disk_ends_the_file_and_not_the_stream() {
    let live = Live::new();
    let stream = live.start(false);
    let file = stream.record(&live.trial.folder, "A talk").unwrap();
    thread::sleep(ms(1500));
    live.trial.free.store(1, Ordering::Relaxed);
    thread::sleep(ms(1500));
    assert!(file.is_over() && !stream.is_over());
    assert_eq!(file.stop().why, Why::DiskFull);
    let none = stream.record(&live.trial.folder, "More");
    assert!(matches!(none, Err(RecordProblem::NoSpace)));
    let before = live.youtube.all()[0].messages.len();
    thread::sleep(ms(500));
    assert!(live.youtube.all()[0].messages.len() > before);
}

#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_03_when_hobha_closes_the_stream_ends_at_once_and_shows_nothing_more() {
    let live = Live::new();
    let stream = live.start(true);
    thread::sleep(ms(3500));
    live.trial.window.turns(RED);
    thread::sleep(ms(300));
    let begun = Instant::now();
    stream.end_at_once();
    waits_for_the_end(&stream);
    // Without waiting for the encoder, or for the longer holding screen of a usual end.
    assert!(begun.elapsed() < ms(950), "{:?}", begun.elapsed());
    let seen = parts(&live.trial.colours(&live.arrived(0), Some(RED)));
    assert_eq!(seen.last().unwrap().0, "holding", "{seen:?}");
    assert_eq!(
        live.youtube.all()[0].commands.last().unwrap(),
        "deleteStream"
    );
    // A file that nobody would ever write is not begun.
    assert!(stream.record(&live.trial.folder, "Late").is_err());
    assert_eq!(live.trial.files(), ["arrived 0.flv"]);
}

/// Every program on this computer can read what another one was started with.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn sec_01_no_program_is_started_with_the_key() {
    let live = Live::new();
    let stream = live.start(false);
    let _file = stream.record(&live.trial.folder, "A talk").unwrap();
    let mut found = 0;
    for program in fs::read_dir("/proc").unwrap().flatten() {
        for what in ["cmdline", "environ"] {
            let said = fs::read(program.path().join(what)).unwrap_or_default();
            let said = String::from_utf8_lossy(&said);
            assert!(!said.contains(KEY), "{said}");
            found += usize::from(said.contains("flvflags"));
        }
    }
    assert!(found > 0, "the encoder was not looked at");
}

/// Our own pretended YouTube could have the same mistakes as our sender. ffmpeg was written by others.
#[test]
#[ignore = "needs HOBHA_FFMPEG_DIR"]
fn liv_01_another_program_understands_the_stream() {
    let mut live = Live::new();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let here = free.local_addr().unwrap();
    drop(free);
    fs::create_dir_all(&live.trial.folder).unwrap();
    let file = live.trial.folder.join("taken.mkv");
    let folder = env::var_os("HOBHA_FFMPEG_DIR").unwrap();
    let mut other = Command::new(Path::new(&folder).join("bin").join("ffmpeg"))
        .args(["-v", "error", "-listen", "1", "-i"])
        .arg(format!("rtmp://{here}/live2/the-key-of-another-test"))
        .args(["-c", "copy"])
        .arg(&file)
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    live.trial.recorder.dial = Arc::new(Here(here));
    let target = Target {
        key: StreamKey::new("the-key-of-another-test").unwrap(),
        ..target(false)
    };
    let (recorder, session) = (&live.trial.recorder, live.trial.session);
    let stream = recorder.go_live(session, target).expect("it begins");
    stream.uncover();
    thread::sleep(ms(3000));
    assert_eq!(stream.health().link, Link::Good);
    stream.end();
    waits_for_the_end(&stream);
    let ended = wait_for(&mut other);
    let seen = parts(&live.trial.colours(&file, None));
    assert_eq!(
        names(&seen),
        ["holding", "green", "holding"],
        "{seen:?} {ended}"
    );
}

fn wait_for(other: &mut Child) -> String {
    for _ in 0..500 {
        if let Some(status) = other.try_wait().unwrap() {
            return status.to_string();
        }
        thread::sleep(ms(10));
    }
    other.kill().unwrap();
    "it did not end by itself".into()
}
