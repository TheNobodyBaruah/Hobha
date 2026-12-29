//! Writes the sounds of a shot as files, so that somebody can listen to them:
//!
//!     cargo run --release -p hobha-media --example sounds -- FOLDER
//!
//! With `play` and a volume from 0 to 100 instead of a folder, it plays one scene on this computer, the same way as
//! Hobha does.

use std::path::Path;
use std::time::{Duration, Instant};
use std::{env, fs, io, thread};

use hobha_domain::{Avatar, SessionId};
use hobha_media::{
    Frame, Loudness, Mixer, Of, Player, RATE, Scene, Shooter, Speakers, scene, side_of, user_side,
};
use uuid::Uuid;

fn main() -> io::Result<()> {
    let given = env::args().nth(1).unwrap_or_else(|| "play".into());
    // As at a table with four agents: from the first one, or from the user, to the third one.
    let (from, to) = (side_of(0, 4), side_of(2, 4));
    if given == "play" {
        let player = Player::default();
        let volume = env::args().nth(2).and_then(|volume| volume.parse().ok());
        player.set(Loudness {
            volume: volume.unwrap_or(80),
            muted: false,
            effects: true,
        });
        player.play(Scene {
            session: SessionId(Uuid::nil()),
            shooter: Shooter::Agent(Avatar::Starlet),
            from,
            to,
        });
        thread::sleep(Duration::from_millis(4500));
        return Ok(());
    }
    let folder = Path::new(&given);
    fs::create_dir_all(folder)?;
    for (i, avatar) in Avatar::ALL.into_iter().enumerate() {
        let heard = through_the_mixer(scene(Shooter::Agent(avatar), from, to));
        let name = format!("{:02}-{avatar:?}", i + 1).to_lowercase();
        save(&folder.join(format!("{name}.wav")), &heard)?;
        if i == 0 {
            save(&folder.join("part-jump.wav"), part(&heard, 0.0, 0.9))?;
            save(&folder.join("part-breaks.wav"), part(&heard, 2.4, 4.0))?;
        }
    }
    let heard = through_the_mixer(scene(Shooter::User, user_side(), to));
    save(&folder.join("11-laser-of-the-user.wav"), &heard)
}

/// What the sound device would get at full volume.
fn through_the_mixer(frames: Vec<Frame>) -> Vec<Frame> {
    let (mut mixer, now) = (Mixer::default(), Instant::now());
    let mut heard = vec![[0.0; 2]; frames.len()];
    let ticket = mixer.announce(Of::Scene(SessionId(Uuid::nil())), now);
    mixer.deliver(ticket, frames);
    mixer.fill(&mut heard, now);
    heard
}

fn part(frames: &[Frame], from: f32, to: f32) -> &[Frame] {
    &frames[(from * RATE as f32) as usize..(to * RATE as f32) as usize]
}

/// A WAV file is a short header, and then the numbers one after the other.
fn save(path: &Path, frames: &[Frame]) -> io::Result<()> {
    let (rate, bytes) = (RATE as u32, frames.len() as u32 * 4);
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes()); // whole numbers
    file.extend(2_u16.to_le_bytes()); // left and right
    file.extend(rate.to_le_bytes());
    file.extend((rate * 4).to_le_bytes());
    file.extend(4_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    for one in frames.iter().flatten() {
        file.extend(((one.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    fs::write(path, file)
}
