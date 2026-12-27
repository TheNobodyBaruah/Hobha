//! The text of a PDF, page by page.

use std::panic::{AssertUnwindSafe, catch_unwind};

use pdf_extract::{Document, PlainTextOutput, output_doc_page};

use crate::{MOST_TEXT, Page, Unreadable};

pub fn read(bytes: &[u8]) -> Result<Vec<Page>, Unreadable> {
    let mut pdf = Document::load_mem(bytes).map_err(|_| Unreadable::Damaged)?;
    // Many files only forbid printing, and open with an empty password.
    if pdf.is_encrypted() && pdf.decrypt("").is_err() {
        return Err(Unreadable::Protected);
    }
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
            text,
        });
    }
    if damaged == numbers.len() {
        return Err(Unreadable::Damaged);
    }
    Ok(pages)
}
