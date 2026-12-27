//! Letters, and how they were saved.

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};

use unicode_normalization::UnicodeNormalization;

use crate::Unreadable;

/// How far into a page a browser looks for the name of its encoding.
const LOOK_FOR_CHARSET: usize = 1024;

/// Bytes become letters. Newer files are UTF-8, and older ones often Windows-1252. HTML may say what it is.
pub fn decode(bytes: &[u8], html: bool) -> Result<String, Unreadable> {
    if let Some((encoding, mark)) = Encoding::for_bom(bytes) {
        return Ok(encoding
            .decode_without_bom_handling(&bytes[mark..])
            .0
            .into());
    }
    if bytes.contains(&0) {
        return Err(Unreadable::NotText);
    }
    if let Some(named) = html.then(|| charset(bytes)).flatten() {
        return Ok(named.decode_without_bom_handling(bytes).0.into());
    }
    let (text, wrong) = UTF_8.decode_without_bom_handling(bytes);
    if wrong {
        return Ok(WINDOWS_1252.decode_without_bom_handling(bytes).0.into());
    }
    Ok(text.into())
}

fn charset(bytes: &[u8]) -> Option<&'static Encoding> {
    let start = &bytes[..bytes.len().min(LOOK_FOR_CHARSET)];
    let start = String::from_utf8_lossy(start).to_ascii_lowercase();
    let (_, after) = start.split_once("charset=")?;
    let after = after.trim_start_matches(['"', '\'', ' ']);
    let name = after.split(['"', '\'', ' ', '>', ';', '/']).next()?;
    Encoding::for_label(name.as_bytes())
}

/// "ö" can be saved as one sign or as two, and a PDF may have "ﬁ" as one sign. They look the same, but a search
/// would not find one with the other. So the text of a file and a question both go through here.
#[must_use]
pub fn same_signs(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '\u{fb00}' => plain.push_str("ff"),
            '\u{fb01}' => plain.push_str("fi"),
            '\u{fb02}' => plain.push_str("fl"),
            '\u{fb03}' => plain.push_str("ffi"),
            '\u{fb04}' => plain.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => plain.push_str("st"),
            _ => plain.push(letter),
        }
    }
    plain.nfc().collect()
}

/// Every line ends in the same way, nothing invisible is left, and there is at most one empty line at a
/// time. Postgres refuses one of the invisible signs.
pub fn clean(text: &str) -> String {
    let text = same_signs(text)
        .replace("\r\n", "\n")
        .replace(['\r', '\u{c}'], "\n");
    let mut clean = String::with_capacity(text.len());
    let mut empty = 0;
    for line in text.split('\n') {
        let line: String = line
            .chars()
            .filter(|letter| *letter == '\t' || !letter.is_control())
            .collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            empty += 1;
            continue;
        }
        if !clean.is_empty() {
            clean.push_str(if empty > 0 { "\n\n" } else { "\n" });
        }
        empty = 0;
        clean.push_str(line);
    }
    clean
}
