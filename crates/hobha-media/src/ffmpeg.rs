//! ffmpeg, the program that writes the video (PRD section 4.2). It comes with Hobha, see `scripts/get_ffmpeg.py`.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{fs, io};

use crate::fit::{HEIGHT, WIDTH};
use crate::lock;
use crate::mixer::RATE;

/// Pictures in a second (REC-02).
pub(crate) const FPS: u32 = 30;

/// So many moments of sound has one second of a stream. YouTube wants this one for stereo (LIV-05).
pub(crate) const STREAM_RATE: i64 = 44_100;

/// How long trying an encoder may take. The one of a graphics card has to wake up first.
const TRY: Duration = Duration::from_secs(15);

/// Without any news from ffmpeg for so long, it hangs.
const QUIET: Duration = Duration::from_secs(30);

/// Who can make H.264, the best first. Those of a graphics card leave the processor to the models. The last one is
/// always there. A Mac has only one, and it is good.
const ENCODERS: &[(&str, &str)] = if cfg!(windows) {
    &[
        ("h264_nvenc", "nv12"),
        ("h264_amf", "nv12"),
        ("h264_qsv", "nv12"),
        ("h264_mf", "nv12"),
    ]
} else if cfg!(target_os = "macos") {
    &[("h264_videotoolbox", "nv12")]
} else {
    // Only for tests, because Hobha cannot record on Linux yet.
    &[("libopenh264", "yuv420p")]
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Encoder {
    name: &'static str,
    pixels: &'static str,
}

/// The program, and what is known about it.
pub struct Ffmpeg {
    program: PathBuf,
    /// The encoder that works on this computer. Tried once.
    encoder: Mutex<Option<Encoder>>,
    /// Nothing is converted any more.
    given_up: Arc<AtomicBool>,
}

/// The last things that ffmpeg said, for whoever looks for a fault.
#[derive(Clone, Default)]
pub(crate) struct Said(Arc<Mutex<VecDeque<String>>>);

impl Said {
    /// Reads all the time, because ffmpeg waits if nobody does.
    fn listen(&self, from: impl Read + Send + 'static) -> io::Result<JoinHandle<()>> {
        let said = self.0.clone();
        thread::Builder::new()
            .name("ffmpeg says".into())
            .spawn(move || {
                let mut from = BufReader::new(from);
                let mut line = Vec::new();
                // Not `lines`, which would stop at the first letter that is not UTF-8.
                while from.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
                    let mut said = lock(&said);
                    if said.len() == 8 {
                        said.pop_front();
                    }
                    let text = String::from_utf8_lossy(&line);
                    said.push_back(text.trim_end().chars().take(300).collect());
                    line.clear();
                }
            })
    }

    pub fn text(&self) -> String {
        let said = lock(&self.0);
        said.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Waits for the end, but not for ever.
pub(crate) fn wait(child: &Mutex<Child>, limit: Duration) -> io::Result<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        // Locked only for a moment, so that somebody else can end it.
        if let Some(status) = lock(child).try_wait()? {
            return Ok(status);
        }
        if Instant::now() > deadline {
            let _ = lock(child).kill();
            lock(child).wait()?;
            return Err(io::Error::other("it did not end in time"));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

impl Ffmpeg {
    /// `folder` has the program in its folder `bin`.
    #[must_use]
    pub fn new(folder: &Path) -> Ffmpeg {
        let program = folder.join("bin").join("ffmpeg");
        Ffmpeg {
            program: program.with_extension(std::env::consts::EXE_EXTENSION),
            encoder: Mutex::default(),
            given_up: Arc::default(),
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(["-hide_banner", "-nostats", "-loglevel", "warning"])
            // The sound comes from this computer. A proxy must never get it.
            .env_remove("http_proxy")
            .env_remove("HTTP_PROXY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no black window
        command
    }

    /// The first encoder that really makes something. ffmpeg also lists those of graphics cards that are not there.
    pub(crate) fn encoder(&self) -> Result<Encoder, String> {
        let mut known = lock(&self.encoder);
        if let Some(encoder) = *known {
            return Ok(encoder);
        }
        let mut reasons = String::new();
        for &(name, pixels) in ENCODERS {
            let encoder = Encoder { name, pixels };
            match self.try_out(encoder) {
                Ok(()) => return Ok(*known.insert(encoder)),
                Err(reason) => _ = writeln!(reasons, "{name}: {reason}"),
            }
        }
        Err(reasons)
    }

    fn try_out(&self, encoder: Encoder) -> Result<(), String> {
        let source = format!("color=gray:size={WIDTH}x{HEIGHT}:rate={FPS}");
        let mut command = self.command();
        command
            .args(["-f", "lavfi", "-i", &source, "-frames:v", "5"])
            .args(video(encoder))
            .args(["-f", "null", "-"]);
        self.run(command, TRY)
    }

    /// Runs it to its end. What it said is the reason if it failed.
    fn run(&self, mut command: Command, limit: Duration) -> Result<(), String> {
        let mut child = command.spawn().map_err(|error| self.missing(&error))?;
        let said = Said::default();
        let listener = child.stderr.take().map(|stderr| said.listen(stderr));
        let status = wait(&Mutex::new(child), limit);
        if let Some(Ok(listener)) = listener {
            let _ = listener.join();
        }
        match status {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("{status}\n{}", said.text())),
            Err(error) => Err(format!("{error}\n{}", said.text())),
        }
    }

    fn missing(&self, error: &io::Error) -> String {
        format!("{} could not be started: {error}", self.program.display())
    }

    /// Starts writing `file`. The pictures go into its standard input, and it gets the sound from `sound`.
    pub(crate) fn record(
        &self,
        encoder: Encoder,
        sound: &str,
        file: &Path,
    ) -> Result<(Child, Said), String> {
        let mut command = self.command();
        sources(&mut command, sound);
        command
            .args(video(encoder))
            .args(["-c:a", "aac", "-b:a", "160k"])
            // Written every second, and not only when much has come together. So a crash costs no more than that.
            .args(["-cluster_time_limit", "1000", "-flush_packets", "1"])
            // The file is there already, empty, so that nobody else can take its name.
            .args(["-f", "matroska", "-y"])
            .arg(file)
            .stdin(Stdio::piped());
        self.start(command)
    }

    /// Like `record`, but what it makes comes out of its standard output, as an FLV. `small` is 720 lines instead of 1080.
    pub(crate) fn stream(
        &self,
        encoder: Encoder,
        sound: &str,
        small: bool,
    ) -> Result<(Child, Said), String> {
        let mut command = self.command();
        sources(&mut command, sound);
        command
            .args(steady_video(encoder, small))
            .args(["-c:a", "aac", "-b:a", "128k"])
            .args(["-ar", &STREAM_RATE.to_string()])
            .args(["-f", "flv", "-flvflags", "no_duration_filesize"])
            .args(["-flush_packets", "1", "pipe:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        self.start(command)
    }

    /// Writes an FLV that comes into its standard input into `file`, without encoding it again.
    pub(crate) fn keep(&self, file: &Path) -> Result<(Child, Said), String> {
        let mut command = self.command();
        command
            .args(["-analyzeduration", "500000", "-f", "flv", "-i", "pipe:0"])
            .args(["-map", "0:v", "-map", "0:a", "-c", "copy"])
            .args(["-cluster_time_limit", "1000", "-flush_packets", "1"])
            .args(["-f", "matroska", "-y"])
            .arg(file)
            .stdin(Stdio::piped());
        self.start(command)
    }

    fn start(&self, mut command: Command) -> Result<(Child, Said), String> {
        let mut child = command.spawn().map_err(|error| self.missing(&error))?;
        let said = Said::default();
        if let Some(stderr) = child.stderr.take() {
            let listens = said.listen(stderr);
            if let Err(error) = listens {
                let _ = child.kill();
                return Err(error.to_string());
            }
        }
        Ok((child, said))
    }

    /// Makes an MP4 of a finished or broken-off recording, beside it, and deletes the old file only if the new one is
    /// whole (REC-02). Nothing is encoded again, so it is fast and loses nothing.
    pub fn convert(&self, recording: &Path) -> Result<PathBuf, String> {
        if self.given_up.load(Ordering::Relaxed) {
            return Err("Hobha is closing".into());
        }
        if fs::metadata(recording).map_or(0, |data| data.len()) == 0 {
            return Err("there is nothing in the recording".into());
        }
        let part = recording.with_extension("part");
        let done = self.convert_into(recording, &part);
        let finished = done.and_then(|()| {
            let name = free_name(&recording.with_extension("mp4"));
            fs::rename(&part, &name).map_err(|error| error.to_string())?;
            Ok(name)
        });
        if finished.is_err() {
            let _ = fs::remove_file(&part);
        } else if let Err(error) = fs::remove_file(recording) {
            eprintln!("A recording was converted, but the old file stays: {error}");
        }
        finished
    }

    /// Ends a conversion that runs, and lets no other one begin. The recordings stay as they are.
    pub fn give_up(&self) {
        self.given_up.store(true, Ordering::Relaxed);
    }

    fn convert_into(&self, recording: &Path, part: &Path) -> Result<(), String> {
        let copied = self.length(|command| {
            command
                .arg("-i")
                .arg(recording)
                .args(["-map", "0", "-c", "copy"])
                // Without "+faststart": ffmpeg would write the whole file a second time, and say nothing meanwhile.
                .args(["-f", "mp4", "-y"])
                .arg(part);
        })?;
        // Read it once from the beginning to the end. Both must be equally long.
        let read = self.length(|command| {
            command
                .args(["-xerror", "-i"])
                .arg(part)
                .args(["-map", "0", "-c", "copy", "-f", "null", "-"]);
        })?;
        if copied.is_zero() {
            return Err("there is nothing in the recording".into());
        }
        if copied.abs_diff(read) > Duration::from_millis(500) {
            return Err(format!("{copied:?} went in, but only {read:?} came out"));
        }
        Ok(())
    }

    /// Runs ffmpeg and says how many seconds of video it got through. It may take long, but not say nothing for long.
    fn length(&self, arguments: impl FnOnce(&mut Command)) -> Result<Duration, String> {
        let mut command = self.command();
        command.args(["-progress", "pipe:1", "-stats_period", "0.5"]);
        arguments(&mut command);
        command.stdout(Stdio::piped());
        let mut child = command.spawn().map_err(|error| self.missing(&error))?;
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let said = Said::default();
        let listener = stderr.map(|stderr| said.listen(stderr));

        let child = Arc::new(Mutex::new(child));
        let news = Arc::new(Mutex::new(Instant::now()));
        let (watched, heard) = (child.clone(), news.clone());
        let given_up = self.given_up.clone();
        thread::spawn(move || {
            // Ends with the program, at the latest.
            while matches!(lock(&watched).try_wait(), Ok(None)) {
                if lock(&heard).elapsed() > QUIET || given_up.load(Ordering::Relaxed) {
                    let _ = lock(&watched).kill();
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
        let mut micros = 0_u64;
        for line in BufReader::new(stdout.ok_or("no answer")?).lines() {
            let line = line.map_err(|error| error.to_string())?;
            *lock(&news) = Instant::now();
            if let Some(time) = line.strip_prefix("out_time_us=") {
                micros = time.parse().unwrap_or(micros); // "N/A" at the beginning
            }
        }
        let status = wait(&child, QUIET).map_err(|error| error.to_string())?;
        if let Some(Ok(listener)) = listener {
            let _ = listener.join();
        }
        if status.success() {
            Ok(Duration::from_micros(micros))
        } else {
            Err(format!("{status}\n{}", said.text()))
        }
    }
}

/// The pictures come into the standard input, and the sound from `sound`.
fn sources(command: &mut Command, sound: &str) {
    // Without this, ffmpeg studies the pictures and the sound for seconds before it begins.
    let at_once = ["-probesize", "32", "-analyzeduration", "0"];
    command
        .args(at_once)
        .args(["-f", "rawvideo", "-pixel_format", "bgra"])
        .args(["-video_size", &format!("{WIDTH}x{HEIGHT}")])
        .args(["-framerate", &FPS.to_string(), "-i", "pipe:0"])
        .args(at_once)
        .args(["-f", "f32le", "-ar", &RATE.to_string()])
        .args(["-ch_layout", "stereo", "-i", sound])
        .args(["-map", "0:v", "-map", "1:a"]);
}

/// How many bits one second of the video of a stream has (LIV-05).
pub(crate) const fn stream_rate(small: bool) -> u32 {
    if small { 8_000_000 } else { 14_000_000 }
}

/// How the video of a stream is encoded (LIV-05). The numbers are YouTube's own for H.264 with 30 pictures a second:
/// <https://support.google.com/youtube/answer/2853702?hl=en>. Each picture needs only older ones, although YouTube recommends
/// two "B-frames": with those, the holding screen could not be put between any two groups of pictures.
fn steady_video(encoder: Encoder, small: bool) -> Vec<String> {
    let size = if small { "1280:720:" } else { "" };
    let rate = &stream_rate(small).to_string();
    let pixels = encoder.pixels;
    let scale = format!("scale={size}out_color_matrix=bt709:out_range=tv,format={pixels}");
    // Each encoder has its own words for "always the same bitrate". None of them fills up small pictures: see `Steady`.
    let steady: &[&str] = match encoder.name {
        "h264_nvenc" => &["-rc", "cbr", "-no-scenecut", "1"],
        "h264_amf" => &["-rc", "cbr", "-filler_data", "0"],
        "h264_mf" => &["-rate_control", "cbr"],
        "h264_videotoolbox" => &["-realtime", "1"],
        "libopenh264" => &["-rc_mode", "bitrate"],
        _ => &[], // h264_qsv does it when both rates are the same
    };
    let same = ["-b:v", rate, "-maxrate", rate, "-bufsize", rate];
    let groups = ["-g", "60", "-bf", "0"];
    [
        &["-vf", &scale, "-c:v", encoder.name],
        steady,
        &same,
        &groups,
        &["-bsf:v", &format!("{NO_FILLER},{COLOURS}")],
    ]
    .concat()
    .into_iter()
    .map(String::from)
    .collect()
}

/// Says which colours these are. Without it, red looks dull in some players.
const COLOURS: &str =
    "h264_metadata=colour_primaries=1:transfer_characteristics=1:matrix_coefficients=1";

/// Takes away what an encoder filled up (type 12). AMD's leaves out the mark at its end, and then the step that names the
/// colours throws the whole picture away.
const NO_FILLER: &str = "filter_units=remove_types=12";

/// How a recording alone is encoded.
fn video(encoder: Encoder) -> Vec<String> {
    let pixels = encoder.pixels;
    [
        "-vf",
        &format!("scale=out_color_matrix=bt709:out_range=tv,format={pixels}"),
        "-c:v",
        encoder.name,
        "-b:v",
        "8M",
        "-maxrate",
        "8M",
        "-bufsize",
        "16M",
        "-g",
        "60",
        "-bsf:v",
        COLOURS,
    ]
    .map(String::from)
    .into()
}

/// This name, or with a number if there is such a file already. Nothing is ever overwritten.
pub(crate) fn free_name(wanted: &Path) -> PathBuf {
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let ending = wanted.extension().unwrap_or_default().to_string_lossy();
    let mut name = wanted.to_owned();
    let mut number = 2;
    while name.exists() {
        name.set_file_name(format!("{stem} ({number}).{ending}"));
        number += 1;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A video without a container: its parts, each after the bytes 0, 0, 1.
    fn run(arguments: &[&str]) -> Vec<u8> {
        let folder = std::env::var_os("HOBHA_FFMPEG_DIR").unwrap();
        let output = Command::new(Path::new(&folder).join("bin").join("ffmpeg"))
            .args(["-v", "error"])
            .args(arguments)
            .arg("pipe:1")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        output.stdout
    }

    /// Where each part begins, and its type.
    fn parts(video: &[u8]) -> Vec<(usize, u8)> {
        let starts = video.windows(4).enumerate();
        starts
            .filter(|(_, bytes)| bytes.starts_with(&[0, 0, 1]))
            .map(|(at, bytes)| (at, bytes[3] & 0x1f))
            .collect()
    }

    /// The encoder of AMD fills up small pictures without the mark at the end that the rules of H.264 want. The step that
    /// names the colours then threw the whole picture away: of 240 pictures that stood still, 23 were left.
    #[test]
    #[ignore = "needs HOBHA_FFMPEG_DIR"]
    fn liv_05_filler_of_an_encoder_costs_no_picture() {
        // The last one is there on every computer.
        let (name, pixels) = ENCODERS[ENCODERS.len() - 1];
        let source = format!("color=gray:size=640x360:rate=30,format={pixels}");
        let (ways, out) = (["-f", "lavfi", "-i", &source], ["-f", "h264"]);
        let encoded = run(&[&ways[..], &["-frames:v", "20", "-c:v", name], &out].concat());
        let pictures = |video: &[u8]| {
            let kinds = parts(video).into_iter().map(|(_, kind)| kind);
            kinds.filter(|kind| [1, 5].contains(kind)).count()
        };
        let all = pictures(&encoded);
        assert!(all >= 20, "{all}");

        // The same with such filler after each picture.
        let mut filled = Vec::new();
        let begins = parts(&encoded);
        for (n, (at, kind)) in begins.iter().enumerate() {
            let end = begins.get(n + 1).map_or(encoded.len(), |(next, _)| *next);
            filled.extend(&encoded[*at..end]);
            if [1, 5].contains(kind) {
                filled.extend([0, 0, 1, 12]);
                filled.extend([0xff; 500]);
            }
        }
        let file = std::env::temp_dir().join(format!("hobha filler {}.h264", std::process::id()));
        fs::write(&file, &filled).unwrap();
        let arguments = steady_video(Encoder { name, pixels }, true);
        let chain = arguments.iter().skip_while(|one| *one != "-bsf:v").nth(1);
        let path = file.to_str().unwrap();
        let out = run(&[
            "-f",
            "h264",
            "-i",
            path,
            "-c",
            "copy",
            "-bsf:v",
            chain.unwrap(),
            "-f",
            "h264",
        ]);
        fs::remove_file(&file).unwrap();
        assert_eq!(pictures(&out), all);
        assert!(parts(&out).iter().all(|(_, kind)| *kind != 12));
    }
}
