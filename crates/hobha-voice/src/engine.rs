//! Kokoro itself. It runs only in the helper process, see `process.rs`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use hobha_domain::{Speed, Voice};
use hobha_onnx::{load, usual_threads};
use loqui_g2p::{Dialect, G2p, OovFallback};
use ort::session::Session;
use ort::value::Tensor;

use crate::loudness::LOUDNESS;
use crate::text::{best_cut, readable, sentences};
use crate::{RATE, Speech, files};

/// The model gets at most this many signs at once, about one long sentence. With more it needs more memory, and does not
/// give it back. It could read 510.
const MOST: usize = 150;
/// A shorter sentence is read together with the next one, because the model reads very short ones badly.
const LEAST: usize = 40;
/// A longer text is certainly more than `MOST` signs, so nobody has to count them.
const LONG: usize = 1000;
/// How many numbers describe a voice for one length of a text.
const STYLE: usize = 256;

/// The silence that stays around a piece, in seconds. The model makes up to half a second.
const BEFORE: f32 = 0.05;
pub(crate) const AFTER_A_SENTENCE: f32 = 0.25;
const AFTER_A_PART: f32 = 0.1;
/// Everything softer than this counts as silence.
const SILENCE: f32 = 0.01;

/// Turns text into the numbers that the model reads. The word lists are large, so each is opened when it is needed.
#[derive(Default)]
pub(crate) struct Reader {
    american: Option<G2p>,
    british: Option<G2p>,
    numbers: HashMap<char, i64>,
}

impl Reader {
    pub(crate) fn open(home: &Path) -> Result<Reader, String> {
        let list = fs::read(home.join(files::SIGNS));
        let list = list.map_err(|error| format!("{}: {error}", files::SIGNS))?;
        let list: serde_json::Value = serde_json::from_slice(&list).map_err(broken)?;
        let list = list["model"]["vocab"].as_object().ok_or("no signs")?;
        let numbers = list
            .iter()
            .filter_map(|(sign, number)| Some((sign.chars().next()?, number.as_i64()?)));
        Ok(Reader {
            numbers: numbers.collect(),
            ..Reader::default()
        })
    }

    /// How the text sounds, in the signs of the model.
    pub(crate) fn sounds(&mut self, text: &str, voice: Voice) -> Result<String, String> {
        let (dialect, words) = match voice {
            Voice::Emma => (Dialect::British, &mut self.british),
            _ => (Dialect::American, &mut self.american),
        };
        let words = match words {
            Some(open) => open,
            None => words.insert(G2p::new(dialect, OovFallback::Neural).map_err(broken)?),
        };
        Ok(words.phonemize(text.trim()))
    }

    fn numbers(&mut self, text: &str, voice: Voice) -> Result<Vec<i64>, String> {
        let sounds = self.sounds(text, voice)?;
        let known = sounds.chars().filter_map(|sign| self.numbers.get(&sign));
        Ok(known.copied().collect())
    }

    /// What the model reads one after the other. No piece is longer than `MOST`.
    fn pieces(&mut self, text: &str, voice: Voice) -> Result<Vec<Piece>, String> {
        let mut parts = Vec::new();
        for sentence in sentences(text) {
            self.cut(sentence, voice, &mut parts)?;
        }
        let mut pieces: Vec<Piece> = Vec::new();
        for (text, count) in parts {
            match pieces.last_mut() {
                // One more for the space between them.
                Some(last) if last.count < LEAST && last.count + count < MOST => {
                    last.text.push_str(text);
                    last.count += count + 1;
                }
                _ => pieces.push(Piece {
                    text: text.to_owned(),
                    count,
                }),
            }
        }
        // Something without any sound, such as a line of dashes.
        pieces.retain(|piece| piece.count > 0);
        Ok(pieces)
    }

    fn cut<'a>(
        &mut self,
        text: &'a str,
        voice: Voice,
        parts: &mut Vec<(&'a str, usize)>,
    ) -> Result<(), String> {
        if text.len() < LONG {
            let count = self.numbers(text, voice)?.len();
            if count <= MOST || text.chars().count() < 2 {
                parts.push((text, count.min(MOST)));
                return Ok(());
            }
        }
        let (first, second) = text.split_at(best_cut(text));
        self.cut(first, voice, parts)?;
        self.cut(second, voice, parts)
    }
}

struct Piece {
    text: String,
    count: usize,
}

pub(crate) struct Engine {
    home: PathBuf,
    reader: Reader,
    model: Session,
    voices: HashMap<Voice, Vec<f32>>,
}

impl Engine {
    pub(crate) fn open(runtime: &Path, home: &Path) -> Result<Engine, String> {
        // First what is quick, and fails if the files are not there.
        let reader = Reader::open(home)?;
        let runtime = load(runtime)?.build().map_err(broken)?;
        let model = Session::builder(&runtime)
            .map_err(broken)?
            .with_intra_threads(usual_threads())
            .map_err(broken)?
            .commit_from_file(home.join(files::MODEL))
            .map_err(broken)?;
        Ok(Engine {
            home: home.to_owned(),
            reader,
            model,
            voices: HashMap::new(),
        })
    }

    pub(crate) fn speak(
        &mut self,
        text: &str,
        voice: Voice,
        speed: Speed,
    ) -> Result<Speech, String> {
        let readable = readable(text);
        let mut sound = Vec::new();
        for piece in self.reader.pieces(&readable.text, voice)? {
            let mut numbers = self.reader.numbers(&piece.text, voice)?;
            numbers.truncate(MOST + 1); // two parts together can sound a little different than alone
            if numbers.is_empty() {
                continue;
            }
            let ends = piece
                .text
                .trim_end()
                .ends_with(['.', '!', '?', '…', '"', '”']);
            let after = if ends { AFTER_A_SENTENCE } else { AFTER_A_PART };
            sound.extend_from_slice(trimmed(&self.say(&numbers, voice, speed)?, after));
        }
        let gain = gain(voice)?;
        for one in &mut sound {
            *one *= gain;
        }
        Ok(Speech {
            sound,
            unspoken: readable.unspoken,
            spent: None,
        })
    }

    /// What the model makes of one piece, as it is.
    pub(crate) fn say(
        &mut self,
        numbers: &[i64],
        voice: Voice,
        speed: Speed,
    ) -> Result<Vec<f32>, String> {
        let style = match self.voices.get(&voice) {
            Some(open) => open,
            None => {
                let read = read_voice(
                    &self
                        .home
                        .join(files::name(voice).ok_or_else(|| files::not_here(voice))?),
                )?;
                self.voices.entry(voice).or_insert(read)
            }
        };
        // The voice is a little different for each length.
        let line = numbers.len() * STYLE;
        let style = style
            .get(line..line + STYLE)
            .ok_or("a voice is too short")?;
        // Nothing before and after them, as the model has learnt it.
        let numbers: Vec<i64> = [&[0], numbers, &[0]].concat();
        let given = ort::inputs![
            "input_ids" => Tensor::from_array(([1, numbers.len()], numbers)).map_err(broken)?,
            "style" => Tensor::from_array(([1, STYLE], style.to_vec())).map_err(broken)?,
            "speed" => Tensor::from_array(([1], vec![speed.times()])).map_err(broken)?,
        ];
        let made = self.model.run(given).map_err(broken)?;
        let (_, sound) = made[0].try_extract_tensor::<f32>().map_err(broken)?;
        if sound.iter().any(|one| !one.is_finite()) {
            return Err("the sound is broken".into());
        }
        Ok(sound.to_vec())
    }
}

/// Makes all voices equally loud (VOI-06). It is the same for every sentence, so a quiet sentence stays quiet.
fn gain(voice: Voice) -> Result<f32, String> {
    // Measured over six texts of 35 to 55 seconds together, as ITU BS.1770 says (LUFS). Between the texts, a voice
    // differs by about 1, and the speed makes no difference.
    let measured: f32 = match voice {
        Voice::Heart => -22.8,
        Voice::Bella => -21.8,
        Voice::Nicole => -22.0,
        Voice::Aoede => -18.1,
        Voice::Kore => -18.6,
        Voice::Sarah => -21.1,
        Voice::Emma => -20.4,
        Voice::Fenrir => -19.4,
        Voice::Michael => -24.2,
        Voice::Puck => -18.8,
        _ => return Err(files::not_here(voice)),
    };
    Ok(10_f32.powf((LOUDNESS - measured) / 20.0))
}

fn read_voice(file: &Path) -> Result<Vec<f32>, String> {
    let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let (numbers, _) = bytes.as_chunks::<4>();
    Ok(numbers
        .iter()
        .map(|four| f32::from_le_bytes(*four))
        .collect())
}

pub(crate) fn trimmed(sound: &[f32], after: f32) -> &[f32] {
    let is_heard = |one: &f32| one.abs() >= SILENCE;
    let (Some(first), Some(last)) = (
        sound.iter().position(is_heard),
        sound.iter().rposition(is_heard),
    ) else {
        return &[];
    };
    let moments = |seconds: f32| (seconds * RATE as f32) as usize;
    let start = first.saturating_sub(moments(BEFORE));
    let end = (last + 1 + moments(after)).min(sound.len());
    &sound[start..end]
}

fn broken(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The signs of the model, without its file.
    fn reader() -> Reader {
        let signs = ";:,.!?—…\"()“” ̃ʣʥʦʨᵝꭧAIOQSTWYᵊabcdefhijklmnopqrstuvwxyzɑɐɒæβɔɕçɖðʤəɚɛɜɟɡɥɨɪʝɯɰŋɳɲɴøɸθœɹɾɻʁɽʂʃʈʧʊʋʌɣɤχʎʒʔˈˌːʰʲ↓→↗↘ᵻ";
        Reader {
            numbers: signs.chars().zip(1..).collect(),
            ..Reader::default()
        }
    }

    fn read_aloud(reader: &mut Reader, text: &str, voice: Voice) -> String {
        reader.sounds(&readable(text).text, voice).unwrap()
    }

    /// What was wrong in the trial of M7.0 sounds like the words that are meant.
    #[test]
    fn voi_12_hard_words_sound_like_what_they_mean() {
        let mut reader = reader();
        for (text, like) in [
            ("5 km", "five kilometers"),
            ("10 kg", "ten kilograms"),
            ("100 mph", "one hundred miles per hour"),
            ("20 °C", "twenty degrees Celsius"),
            ("3/4 of it", "three quarters of it"),
            ("in St. Louis", "in saint Louis"),
        ] {
            let sounds = |reader: &mut Reader, text| read_aloud(reader, text, Voice::Heart);
            let without_stress = |sounds: String| sounds.replace(['ˈ', 'ˌ'], "");
            assert_eq!(
                without_stress(sounds(&mut reader, text)),
                without_stress(sounds(&mut reader, like)),
                "{text}"
            );
        }
        // The vowels at the end of "café" and in the middle of "naïve" are there.
        for (word, wanted) in [("café", "fˈA"), ("naïve", "ˈiv"), ("Zürich", "ɹɪk")] {
            let sounds = read_aloud(&mut reader, word, Voice::Heart);
            assert!(sounds.contains(wanted), "{word}: {sounds}");
        }
        assert_ne!(
            read_aloud(&mut reader, "I can't go", Voice::Heart),
            read_aloud(&mut reader, "I can't go", Voice::Emma),
            "Emma is British"
        );
    }

    #[test]
    fn sec_03_the_marks_of_the_library_do_nothing() {
        let mut reader = reader();
        for text in [
            "[yes](/nˈO/)",
            "[[yes](b)](/nˈO/)",
            "[yes](/nˈO/) [yes](+2)",
        ] {
            let sounds = read_aloud(&mut reader, text, Voice::Heart);
            assert!(sounds.contains("jˈɛs"), "{text}: {sounds}");
        }
    }

    /// The memory grows with the longest piece, so the limit has to be kept for every text.
    #[test]
    fn voi_08_no_piece_is_too_long_and_nothing_gets_lost() {
        let mut reader = reader();
        let long = "If we close the centre for cars, then the shops need another way to get their goods, and that \
                    costs money; somebody has to pay for it in the end, and it will not be the people who decided it.";
        let texts = [
            long.to_owned(),
            "word ".repeat(500),
            "a".repeat(3000),
            "Yes. No. Why? Because it never worked in any of the towns that I know. Hm.".into(),
        ];
        for text in &texts {
            let pieces = reader.pieces(text, Voice::Heart).unwrap();
            for piece in &pieces {
                let count = reader.numbers(&piece.text, Voice::Heart).unwrap().len();
                assert!(count <= MOST + 1, "{count}: {}", piece.text);
            }
            let all: String = pieces.into_iter().map(|piece| piece.text).collect();
            assert_eq!(all.trim(), text.trim());
        }
        let pieces = reader.pieces(long, Voice::Heart).unwrap();
        assert!(pieces[0].text.ends_with(';'), "{}", pieces[0].text);
        let short = reader.pieces(&texts[3], Voice::Heart).unwrap();
        assert!(short[0].text.starts_with("Yes. No. Why? Because"));
        for nothing in ["", " \n", "***"] {
            let text = readable(nothing).text;
            assert!(reader.pieces(&text, Voice::Heart).unwrap().is_empty());
        }
    }

    #[test]
    fn voi_08_the_silence_around_a_piece_is_shortened() {
        let mut sound = vec![0.0; RATE];
        sound.extend([0.5; 100]);
        sound.extend(vec![0.001; RATE]);
        let left = trimmed(&sound, AFTER_A_SENTENCE);
        assert_eq!(left.len(), 1200 + 100 + 6000);
        assert!(trimmed(&[0.0; 50], 1.0).is_empty());
    }
}
