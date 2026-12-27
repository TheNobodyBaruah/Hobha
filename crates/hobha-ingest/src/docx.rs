//! A DOCX file is a ZIP file with XML in it.

use std::io::{Cursor, Read};

use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

use crate::text::decode;
use crate::{MOST_TEXT, Unreadable};

/// The XML around the text is often several times as long as the text.
const MOST_XML: usize = 4 * MOST_TEXT;
/// The text, and then the notes below it, if there are any.
const PARTS: [&str; 3] = [
    "word/document.xml",
    "word/footnotes.xml",
    "word/endnotes.xml",
];

pub fn read(bytes: &[u8]) -> Result<String, Unreadable> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Unreadable::Damaged)?;
    let mut text = String::new();
    for (n, name) in PARTS.iter().enumerate() {
        let part = match zip.by_name(name) {
            Ok(part) => part,
            Err(_) if n > 0 => continue,
            Err(_) => return Err(Unreadable::Damaged),
        };
        // What the file says about its own size may be wrong, so this counts what really comes out.
        let mut xml = Vec::new();
        let most = MOST_XML as u64 + 1;
        part.take(most)
            .read_to_end(&mut xml)
            .map_err(|_| Unreadable::Damaged)?;
        if xml.len() > MOST_XML {
            return Err(Unreadable::TooMuchText);
        }
        read_part(&decode(&xml, false)?, &mut text)?;
    }
    Ok(text)
}

fn read_part(xml: &str, text: &mut String) -> Result<(), Unreadable> {
    let mut reader = Reader::from_str(xml);
    let mut in_text = false;
    // Newer Word files hold some things twice, the second time for older programs.
    let mut twice = 0;
    let mut open = 0;
    loop {
        match reader.read_event().map_err(|_| Unreadable::Damaged)? {
            Event::Start(tag) => {
                open += 1;
                match tag.local_name().as_ref() {
                    "t" => in_text = true,
                    "Fallback" => twice += 1,
                    _ => {}
                }
            }
            Event::End(tag) => {
                open -= 1;
                match tag.local_name().as_ref() {
                    "t" => in_text = false,
                    "Fallback" => twice -= 1,
                    "p" if twice == 0 => text.push('\n'),
                    _ => {}
                }
            }
            Event::Empty(tag) if twice == 0 => match tag.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            },
            Event::Text(words) if in_text && twice == 0 => text.push_str(&words),
            // `&amp;` and the like. Only the names that every XML file knows are read, so a file cannot
            // bring in others.
            Event::GeneralRef(name) if in_text && twice == 0 => {
                let number = name.resolve_char_ref().map_err(|_| Unreadable::Damaged)?;
                let known = match &*name {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None,
                };
                text.extend(number.or(known));
            }
            Event::Eof if open == 0 => return Ok(()),
            Event::Eof => return Err(Unreadable::Damaged),
            _ => {}
        }
    }
}
