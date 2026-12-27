//! Reading files (CONV-03).

mod common;

use common::{bytes, docx, pdf, pdf_with_ranges, zipped};
use hobha_ingest::{Format, MOST_TEXT, Page, Unreadable, read};
use lopdf::Object;
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};

fn whole(format: Format, bytes: &[u8]) -> String {
    let pages = read(format, bytes).unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].number, None);
    pages[0].text.clone()
}

fn page(number: u32, text: &str) -> Page {
    Page {
        number: Some(number),
        text: text.into(),
    }
}

#[test]
fn conv_03_the_end_of_the_name_says_what_a_file_is() {
    for (name, format) in [
        ("Report.PDF", Format::Pdf),
        ("a.b.docx", Format::Docx),
        ("page.htm", Format::Html),
        ("page.html", Format::Html),
        ("README.md", Format::Markdown),
        ("notes.txt", Format::Text),
    ] {
        assert_eq!(Format::of(name), Ok(format), "{name}");
    }
    for name in ["pdf", "photo.png", "old.doc", "", "pdf.", "x.pdf/evil"] {
        assert_eq!(Format::of(name), Err(Unreadable::UnknownFormat), "{name}");
    }
}

#[test]
fn conv_03_a_pdf_is_read_page_by_page() {
    let file = bytes(pdf(&["The first page.", "", "The third page."]));
    let expected = [page(1, "The first page."), page(3, "The third page.")];
    assert_eq!(read(Format::Pdf, &file).unwrap(), expected);
}

#[test]
fn conv_03_words_in_a_pdf_are_not_torn_apart() {
    let file = bytes(pdf_with_ranges("Die Straße nach Toronto"));
    let expected = [page(1, "Die Straße nach Toronto")];
    assert_eq!(read(Format::Pdf, &file).unwrap(), expected);
}

#[test]
fn conv_03_hindi_and_assamese_signs_go_behind_their_letter() {
    // Some vowels are drawn before the letter that they are spoken after, and a PDF keeps what was drawn.
    for (drawn, meant) in [
        ("\u{93f}कराया", "किराया"),
        ("\u{9bf}দনত থা\u{9c7}ক", "দিনত থাকে"),
        ("\u{93f}स्थर", "स्थिर"),
        ("किराया", "किराया"),
        ("a \u{93f}", "a \u{93f}"),
    ] {
        let file = bytes(pdf_with_ranges(drawn));
        assert_eq!(read(Format::Pdf, &file).unwrap(), [page(1, meant)]);
    }
}

#[test]
fn conv_03_one_damaged_page_does_not_hide_the_others() {
    let mut file = pdf(&["The first page.", "The second page.", "The third page."]);
    let second = file.get_pages()[&2];
    // The library panics without it.
    let parent = file.get_object_mut(second).unwrap().as_dict_mut().unwrap();
    parent.remove(b"MediaBox");
    let expected = [page(1, "The first page."), page(3, "The third page.")];
    assert_eq!(read(Format::Pdf, &bytes(file)).unwrap(), expected);
}

#[test]
fn conv_03_a_scanned_pdf_says_that_it_has_no_text() {
    let file = bytes(pdf(&["", ""]));
    assert_eq!(read(Format::Pdf, &file), Err(Unreadable::NoText));
}

#[test]
fn conv_03_only_a_pdf_that_needs_a_password_is_refused() {
    for (password, expected) in [
        ("", Ok(vec![page(1, "Hello.")])),
        ("secret", Err(Unreadable::Protected)),
    ] {
        let mut file = pdf(&["Hello."]);
        let id = Object::string_literal("0123456789abcdef");
        file.trailer.set("ID", vec![id.clone(), id]);
        let version = EncryptionVersion::V2 {
            document: &file,
            owner_password: "owner",
            user_password: password,
            key_length: 128,
            permissions: Permissions::all(),
        };
        let state = EncryptionState::try_from(version).unwrap();
        file.encrypt(&state).unwrap();
        assert_eq!(read(Format::Pdf, &bytes(file)), expected);
    }
}

#[test]
fn conv_03_a_docx_keeps_its_paragraphs_and_special_letters() {
    let file = docx(
        "<w:p><w:r><w:t>Tea &amp; </w:t></w:r><w:r><w:t>caf&#233;</w:t><w:tab/><w:t>x</w:t></w:r></w:p>\
         <w:p><w:r><w:t>one</w:t><w:br/><w:t>two</w:t></w:r></w:p>",
    );
    assert_eq!(whole(Format::Docx, &file), "Tea & café\tx\none\ntwo");
}

#[test]
fn conv_03_a_docx_has_no_deleted_text_and_nothing_twice() {
    let file = docx(
        "<w:p><w:del><w:r><w:delText>gone</w:delText></w:r></w:del>\
         <w:r><w:instrText>PAGE</w:instrText></w:r>\
         <mc:AlternateContent><mc:Choice><w:r><w:t>box</w:t></w:r></mc:Choice>\
         <mc:Fallback><w:r><w:t>box</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p>",
    );
    assert_eq!(whole(Format::Docx, &file), "box");
}

/// A small file can unpack into an endless one. The size that it claims is not asked.
#[test]
fn sec_a_docx_that_unpacks_into_too_much_is_refused() {
    let content = vec![b' '; 4 * MOST_TEXT + 10];
    let file = zipped("word/document.xml", &content);
    assert!(file.len() < content.len() / 500);
    assert_eq!(read(Format::Docx, &file), Err(Unreadable::TooMuchText));
}

#[test]
fn conv_03_html_becomes_what_a_reader_sees() {
    let file = "<!doctype html><head><title>T</title><style>p{}</style></head><body>\
        <script>steal()</script><h1>Tea</h1><p>Green   <b>and</b>\n black &lt;b&gt;</p>\
        <ul><li>one</li><li>two</li></ul><table><tr><td>a</td><td>b</td></tr></table>\
        <template>hidden</template></body>";
    assert_eq!(
        whole(Format::Html, file.as_bytes()),
        "Tea\nGreen and black <b>\none\ntwo\na\tb"
    );
}

/// A small model has no room for the menus of a website.
#[test]
fn conv_03_only_the_main_part_of_a_web_page_is_read() {
    for (page, expected) in [
        (
            "Menu<main><nav>Contents</nav><h1>Tea</h1>Old.</main>Donate",
            "Tea\nOld.",
        ),
        ("Menu<div role=main>Tea</div>Donate", "Tea"),
        ("<nav>Menu</nav><header>Tea</header>Old.", "Tea\nOld."),
        // Nobody knows which one is meant, or there is nothing in it.
        ("Tea<main>Old</main><main>New</main>", "Tea\nOld\nNew"),
        ("Tea<main><script>show()</script></main>", "Tea"),
        ("<nav>Tea</nav>", "Tea"),
    ] {
        assert_eq!(whole(Format::WebPage, page.as_bytes()), expected, "{page}");
    }
    // CTX-01: nothing of the user's own file is left out.
    let file = b"<nav>Contents</nav><main>Tea</main><footer>Note 1</footer>";
    assert_eq!(whole(Format::Html, file), "Contents\nTea\nNote 1");
}

#[test]
fn conv_03_html_with_many_levels_is_read() {
    let file = "<div>".repeat(1000) + "deep";
    assert_eq!(whole(Format::Html, file.as_bytes()), "deep");
}

#[test]
fn conv_03_text_may_be_written_in_older_ways() {
    let sixteen: Vec<u8> = "\u{feff}Tee für dich"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(whole(Format::Text, &sixteen), "Tee für dich");
    assert_eq!(whole(Format::Text, b"Tee f\xfcr dich"), "Tee für dich");
    assert_eq!(whole(Format::Markdown, "\u{feff}# চাহ".as_bytes()), "# চাহ");
    let page = b"<meta charset=\"iso-8859-2\"><p>\xb1</p>";
    assert_eq!(whole(Format::Html, page), "ą");
}

#[test]
fn conv_03_line_ends_and_invisible_signs_are_made_the_same() {
    let text = "a \r\nb\rc\u{1b}\u{c}d\n\n\n\n\ne\n";
    assert_eq!(whole(Format::Text, text.as_bytes()), "a\nb\nc\nd\n\ne");
}

#[test]
fn conv_03_the_same_letter_is_always_the_same_sign() {
    for (saved, meant) in [
        ("o\u{308}ffnen", "öffnen"),
        (
            "\u{fb01}nden, Sto\u{fb00}, A\u{fb04}e",
            "finden, Stoff, Affle",
        ),
        ("ত\u{9c7}\u{9be}লা", "ত\u{9cb}লা"),
        ("40 m²", "40 m²"),
    ] {
        assert_eq!(whole(Format::Text, saved.as_bytes()), meant);
    }
}

#[test]
fn conv_03_wrong_files_have_a_clear_answer() {
    for (format, bytes, expected) in [
        (Format::Pdf, &b"not a pdf"[..], Unreadable::Damaged),
        (Format::Docx, b"not a zip", Unreadable::Damaged),
        (Format::Docx, &zipped("other.xml", b""), Unreadable::Damaged),
        (Format::Docx, &docx("<w:p><w:t>a"), Unreadable::Damaged),
        (Format::Docx, &docx("<w:p/>"), Unreadable::NoText),
        (Format::Text, b" \n ", Unreadable::NoText),
        (Format::Text, b"\x7fELF\x00\x00\x01", Unreadable::NotText),
        (Format::Html, b"<p></p>", Unreadable::NoText),
    ] {
        assert_eq!(
            read(format, bytes),
            Err(expected),
            "{format:?} {expected:?}"
        );
    }
    let long = vec![b'a'; MOST_TEXT + 1];
    assert_eq!(read(Format::Text, &long), Err(Unreadable::TooMuchText));
}
