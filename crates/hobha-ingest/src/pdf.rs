//! The text of a PDF, page by page.

use std::panic::{AssertUnwindSafe, catch_unwind};

use pdf_extract::{Document, Object, PlainTextOutput, output_doc_page};

use crate::{MOST_TEXT, Page, Unreadable};

pub fn read(bytes: &[u8]) -> Result<Vec<Page>, Unreadable> {
    let mut pdf = Document::load_mem(bytes).map_err(|_| Unreadable::Damaged)?;
    // Many files only forbid printing, and open with an empty password.
    if pdf.is_encrypted() && pdf.decrypt("").is_err() {
        return Err(Unreadable::Protected);
    }
    write_out_widths(&mut pdf);
    let numbers: Vec<u32> = pdf.get_pages().into_keys().collect();
    let mut pages = Vec::new();
    let mut damaged = 0;
    let mut length = 0;
    for number in &numbers {
        // The library panics when something is missing in a page. `catch_unwind` stops the panic here, so
        // that the other pages are still read. `AssertUnwindSafe` is our promise that nothing half changed is
        // used afterwards: the file is only read, and the unfinished text is thrown away.
        let text = catch_unwind(AssertUnwindSafe(|| {
            let mut text = String::new();
            output_doc_page(&pdf, &mut PlainTextOutput::new(&mut text), *number)
                .map(|()| text)
                .ok()
        }));
        let Ok(Some(text)) = text else {
            damaged += 1;
            continue;
        };
        length += text.len();
        if length > 2 * MOST_TEXT {
            return Err(Unreadable::TooMuchText);
        }
        pages.push(Page {
            number: Some(*number),
            text: signs_behind_letters(&text),
        });
    }
    if damaged == numbers.len() {
        return Err(Unreadable::Damaged);
    }
    Ok(pages)
}

/// A font can say "letters 258 to 263 are 479 wide". `pdf-extract` 0.12.1 misreads this, takes the letters for
/// very narrow ones, and then sees a gap after each: "Str aße". It reads a plain list of widths correctly, so
/// this turns the one into the other.
fn write_out_widths(pdf: &mut Document) {
    let mut fonts = Vec::new();
    for (id, object) in &pdf.objects {
        let Ok(font) = object.as_dict() else { continue };
        let kind = font.get(b"Subtype").and_then(Object::as_name);
        if !kind.is_ok_and(|kind| kind.starts_with(b"CIDFontType")) {
            continue;
        }
        if let Ok(widths) = font.get_deref(b"W", pdf).and_then(Object::as_array) {
            fonts.push((*id, without_ranges(widths)));
        }
    }
    for (id, widths) in fonts {
        if let Ok(font) = pdf.get_object_mut(id).and_then(Object::as_dict_mut) {
            font.set("W", widths);
        }
    }
}

/// `[258 263 479]` becomes `[258 [479 479 479 479 479 479]]`.
fn without_ranges(mut widths: &[Object]) -> Vec<Object> {
    let mut all = Vec::new();
    loop {
        match widths {
            [first, list @ Object::Array(_), rest @ ..] => {
                all.extend([first.clone(), list.clone()]);
                widths = rest;
            }
            [
                Object::Integer(first),
                Object::Integer(last),
                width,
                rest @ ..,
            ] => {
                // No font has more than 65536 letters, whatever a broken file says.
                let letters = last.saturating_sub(*first).saturating_add(1);
                let letters = usize::try_from(letters.clamp(0, 65536)).unwrap_or(0);
                all.extend([(*first).into(), vec![width.clone(); letters].into()]);
                widths = rest;
            }
            // The end, or something that has no meaning here.
            rest => {
                all.extend_from_slice(rest);
                return all;
            }
        }
    }
}

/// A few Hindi and Assamese vowels are drawn before the letter that they are spoken after. Text has them
/// behind it, but a PDF often keeps what was drawn. If there is no letter before such a sign, it belongs to
/// the next one. In the middle of a word this cannot always be known, and then nothing changes.
fn signs_behind_letters(text: &str) -> String {
    let mut fixed = String::with_capacity(text.len());
    let mut before = ' ';
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let next_is_letter = letters.peek().is_some_and(|next| is_consonant(*next));
        if !is_drawn_before(letter) || is_consonant(before) || !next_is_letter {
            fixed.push(letter);
            before = letter;
            continue;
        }
        // The next letter can be several that are joined, as in "स्थि".
        while let Some(joined) = letters.next_if(|next| is_consonant(*next)) {
            fixed.push(joined);
            let Some(joiner) = letters.next_if(|next| matches!(next, '\u{94d}' | '\u{9cd}')) else {
                break;
            };
            fixed.push(joiner);
        }
        fixed.push(letter);
        before = letter;
    }
    fixed
}

fn is_drawn_before(letter: char) -> bool {
    matches!(letter, '\u{93f}' | '\u{9bf}' | '\u{9c7}' | '\u{9c8}')
}

/// Also the dot below a letter, which belongs to it.
fn is_consonant(letter: char) -> bool {
    matches!(letter, '\u{915}'..='\u{939}' | '\u{93c}' | '\u{958}'..='\u{95f}'
        | '\u{995}'..='\u{9b9}' | '\u{9bc}' | '\u{9ce}' | '\u{9dc}'..='\u{9df}' | '\u{9f0}' | '\u{9f1}')
}
