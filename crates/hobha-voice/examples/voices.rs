//! Tries the voices by hand, with their real files, and writes what they say as sound files:
//!
//!     cargo run --release -p hobha-voice --example voices -- RUNTIME MODEL FOLDER [TEXT]
//!
//! RUNTIME is the folder with ONNX Runtime, and matters only on Windows. MODEL has the files of the voices, all in one
//! folder. It is not a test, because tests never need a real model.

use std::path::{Path, PathBuf};
use std::time::Instant;
use std::{env, fs, io};

use hobha_domain::{Speed, Voice};
use hobha_voice::{RATE, SpeaksHere};

const SAMPLE: &str = "I see it differently. A city without cars sounds peaceful, but who carries the heavy boxes? Give me one good example, and I will change my mind!";

/// The example of the makers of the model: "How could I know? It's an unanswerable question..."
const EXAMPLE: [i64; 141] = [
    50, 157, 43, 135, 16, 53, 135, 46, 16, 43, 102, 16, 56, 156, 57, 135, 6, 16, 102, 62, 61, 16,
    70, 56, 16, 138, 56, 156, 72, 56, 61, 85, 123, 83, 44, 83, 54, 16, 53, 65, 156, 86, 61, 62,
    131, 83, 56, 4, 16, 54, 156, 43, 102, 53, 16, 156, 72, 61, 53, 102, 112, 16, 70, 56, 16, 138,
    56, 44, 156, 76, 158, 123, 56, 16, 62, 131, 156, 43, 102, 54, 46, 16, 102, 48, 16, 81, 47, 102,
    54, 16, 54, 156, 51, 158, 46, 16, 70, 16, 92, 156, 135, 46, 16, 54, 156, 43, 102, 48, 4, 16,
    81, 47, 102, 16, 50, 156, 72, 64, 83, 56, 62, 16, 156, 51, 158, 64, 83, 56, 16, 44, 157, 102,
    56, 16, 44, 156, 76, 158, 123, 56, 4,
];

fn main() -> io::Result<()> {
    let given: Vec<String> = env::args().skip(1).collect();
    let [runtime, model, folder, text @ ..] = given.as_slice() else {
        println!("three folders: ONNX Runtime, the voices, and one for the sound files");
        return Ok(());
    };
    let folder = PathBuf::from(folder);
    fs::create_dir_all(&folder)?;
    let begun = Instant::now();
    let mut voices = SpeaksHere::open(Path::new(runtime), Path::new(model)).unwrap();
    println!("opened in {:.1} s", begun.elapsed().as_secs_f32());

    if text.is_empty() {
        let example = voices.say(&EXAMPLE, Voice::Heart).unwrap();
        save(&folder.join("example.wav"), &example)?;
    }
    let text = text.first().map_or(SAMPLE, String::as_str);
    for voice in Voice::LOCAL {
        let begun = Instant::now();
        let speech = voices.speak(text, voice, Speed::Usual).unwrap();
        let took = begun.elapsed().as_secs_f32();
        let lasts = speech.sound.len() as f32 / RATE as f32;
        println!(
            "{voice:?}: {lasts:.1} s of speech in {took:.1} s, left out: {:?}",
            speech.unspoken
        );
        let name = format!("{voice:?}.wav").to_lowercase();
        save(&folder.join(name), &speech.sound)?;
    }
    Ok(())
}

/// A WAV file is a short header, and then the numbers one after the other.
fn save(path: &Path, sound: &[f32]) -> io::Result<()> {
    let (rate, bytes) = (RATE as u32, sound.len() as u32 * 2);
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes()); // whole numbers
    file.extend(1_u16.to_le_bytes()); // one channel
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    for one in sound {
        file.extend(((one.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    fs::write(path, file)
}
