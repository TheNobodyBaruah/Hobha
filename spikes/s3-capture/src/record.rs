//! Sends pictures and generated sound to ffmpeg, both timed by one clock.

use std::f32::consts::TAU;
use std::io::Write;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::capture::{Picture, Shared};

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const FPS: u64 = 30;
const SAMPLE_RATE: u64 = 48_000;

/// Copies a picture into a 1920 x 1080 one, stretched to fit, so ffmpeg always gets one size.
fn fit(picture: &Picture, out: &mut [u8]) {
    if (picture.width, picture.height) == (WIDTH, HEIGHT) {
        out.copy_from_slice(&picture.bgra);
        return;
    }
    for (y, row) in out.chunks_exact_mut(WIDTH * 4).enumerate() {
        let from = y * picture.height / HEIGHT * picture.width * 4;
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let at = from + x * picture.width / WIDTH * 4;
            pixel.copy_from_slice(&picture.bgra[at..at + 4]);
        }
    }
}

/// A quiet hum, with a loud beep for 60 ms at each whole second of the computer's clock.
fn sound(sample: u64, clock_at_start_ms: f64) -> i16 {
    let t = sample as f64 / SAMPLE_RATE as f64;
    let into_second = (clock_at_start_ms / 1000.0 + t).fract();
    let (pitch, volume) = if into_second < 0.06 {
        (1000.0, 0.5)
    } else {
        (220.0, 0.02)
    };
    let phase = (t * pitch).fract() as f32;
    ((phase * TAU).sin() * volume * i16::MAX as f32) as i16
}

/// Records until `shared.stop`, or until ffmpeg goes away. `kill_after` ends ffmpeg by force.
pub fn record(
    shared: &Arc<Shared>,
    ffmpeg: &Path,
    encoder: &str,
    out: &Path,
    kill_after: Option<Duration>,
) -> Value {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let sound_address = format!("tcp://{}", listener.local_addr().unwrap());
    let log = std::fs::File::create(out.join("ffmpeg.log")).unwrap();
    let size = format!("{WIDTH}x{HEIGHT}");
    let mut command = Command::new(ffmpeg);
    command
        .args([
            "-hide_banner",
            "-nostats",
            "-loglevel",
            "info",
            "-benchmark",
            "-y",
        ])
        // Start at once: we state the formats, so ffmpeg need not study the input first.
        .args(["-probesize", "32", "-analyzeduration", "0"])
        .args(["-f", "rawvideo", "-pixel_format", "bgra"])
        .args(["-video_size", &size, "-framerate", "30", "-i", "pipe:0"])
        .args(["-probesize", "32", "-analyzeduration", "0"])
        .args(["-f", "s16le", "-ar", "48000", "-ch_layout", "stereo"])
        .args(["-i", &sound_address, "-map", "0:v", "-map", "1:a"])
        .args([
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=nv12",
        ])
        .args([
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
        ])
        .args([
            "-c:v", encoder, "-b:v", "8M", "-maxrate", "8M", "-bufsize", "16M", "-g", "60",
        ])
        .args(["-c:a", "aac", "-b:a", "160k"])
        .arg(out.join("recording.mkv"))
        .stdin(Stdio::piped())
        .stdout(log.try_clone().unwrap())
        .stderr(log);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let mut child: Child = command.spawn().expect("start ffmpeg");

    let start = Instant::now();
    let clock_at_start_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1e3;

    let for_sound = shared.clone();
    let sound_thread = thread::spawn(move || {
        // Not a plain `accept`, which would wait for ever if ffmpeg failed to start.
        listener.set_nonblocking(true).unwrap();
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if for_sound.stop.load(Ordering::Relaxed) => return 0,
                Err(_) => thread::sleep(Duration::from_millis(2)),
            }
        };
        stream.set_nonblocking(false).unwrap();
        crate::trace("ffmpeg connected for sound");
        let mut sent = 0;
        while !for_sound.stop.load(Ordering::Relaxed) {
            let due = start.elapsed().as_micros() as u64 * SAMPLE_RATE / 1_000_000;
            let bytes: Vec<u8> = (sent..due)
                .flat_map(|n| {
                    let [a, b] = sound(n, clock_at_start_ms).to_le_bytes();
                    [a, b, a, b] // left and right
                })
                .collect();
            sent = due;
            if stream.write_all(&bytes).is_err() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        sent
    });

    let mut pipe = child.stdin.take().unwrap();
    let mut frame = vec![0; WIDTH * HEIGHT * 4];
    let (mut written, mut repeated, mut late, mut last_number) = (0, 0, 0, 0);
    let mut stopped_because = "asked to stop";
    while !shared.stop.load(Ordering::Relaxed) {
        let due = Duration::from_micros(written * 1_000_000 / FPS);
        match due.checked_sub(start.elapsed()) {
            Some(wait) => thread::sleep(wait),
            None if start.elapsed() > due + Duration::from_millis(33) => late += 1,
            None => {}
        }
        if kill_after.is_some_and(|after| start.elapsed() > after) {
            let _ = child.kill();
        }
        let (number, picture) = shared.latest.get();
        if number == last_number {
            repeated += 1;
        } else if let Some(picture) = picture {
            fit(&picture, &mut frame);
        }
        last_number = number;
        if pipe.write_all(&frame).is_err() {
            stopped_because = "ffmpeg went away";
            shared.stop.store(true, Ordering::Relaxed);
            break;
        }
        written += 1;
    }
    crate::trace(&format!("{written} frames written, {late} late"));
    drop(pipe); // tells ffmpeg the video is complete
    let seconds = start.elapsed().as_secs_f64();
    let samples = sound_thread.join().unwrap();
    crate::trace("sound finished, waiting for ffmpeg");
    let ffmpeg_ok = child.wait().map(|status| status.success()).unwrap_or(false);
    json!({
        "clock_at_start_ms": clock_at_start_ms, "seconds": seconds, "stopped_because": stopped_because,
        "ffmpeg_ok": ffmpeg_ok, "frames": written, "repeated": repeated, "late": late,
        "captured": last_number, "sound_seconds": samples as f64 / SAMPLE_RATE as f64,
    })
}
