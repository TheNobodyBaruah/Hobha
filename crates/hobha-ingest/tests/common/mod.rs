//! Writes small documents, so that no real files are needed.
#![allow(dead_code)] // each test file uses only some of them

use std::io::{Cursor, Write};

use flate2::{Compress, Compression, FlushCompress};
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, StringFormat, dictionary};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

/// A small PDF whose only page unpacks into 2 GB of spaces.
pub fn bomb() -> Vec<u8> {
    // After a "full flush", the same packed part can be repeated as often as one likes.
    let spaces = vec![b' '; 16 << 20];
    let mut part = Vec::with_capacity(1 << 20);
    let mut packer = Compress::new(Compression::best(), false);
    packer
        .compress_vec(&spaces, &mut part, FlushCompress::Full)
        .unwrap();
    let mut packed = vec![0x78, 0xda]; // how such data begins
    for _ in 0..128 {
        packed.extend(&part);
    }
    let mut pdf = pdf(&["Tea."]);
    let page = pdf.get_pages()[&1];
    let content = pdf.get_page_contents(page)[0];
    let packed = Stream::new(dictionary! { "Filter" => "FlateDecode" }, packed);
    pdf.objects.insert(content, packed.into());
    bytes(pdf)
}

/// A PDF with one line of text on each page.
pub fn pdf(pages: &[&str]) -> Document {
    let mut pdf = Document::with_version("1.5");
    let tree = pdf.new_object_id();
    let font = pdf.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let mut kids: Vec<Object> = Vec::new();
    for text in pages {
        let mut operations = Vec::new();
        if !text.is_empty() {
            operations = vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![50.into(), 700.into()]),
                Operation::new("Tj", vec![Object::string_literal(*text)]),
                Operation::new("ET", vec![]),
            ];
        }
        let content = Content { operations }.encode().unwrap();
        let content = pdf.add_object(Stream::new(dictionary! {}, content));
        let page = pdf.add_object(dictionary! {
            "Type" => "Page", "Parent" => tree, "Contents" => content,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        });
        kids.push(page.into());
    }
    let count = i64::try_from(kids.len()).unwrap();
    let pages = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count };
    pdf.objects.insert(tree, pages.into());
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    pdf.trailer.set("Root", catalog);
    pdf
}

/// A PDF as browsers and Word write them: its font says "all letters from here to there are this wide", and
/// each letter is drawn on its own.
pub fn pdf_with_ranges(text: &str) -> Document {
    const LETTERS: &str = "1 begincodespacerange <0000> <FFFF> endcodespacerange \
        2 beginbfrange <0000> <00FF> <0000> <0900> <09FF> <0900> endbfrange";
    let mut file = pdf(&[""]);
    let letters = file.add_object(Stream::new(dictionary! {}, LETTERS.into()));
    let about = file.add_object(dictionary! { "Type" => "FontDescriptor" });
    let widths: Vec<Object> = vec![
        32.into(),
        vec![250.into()].into(),
        33.into(),
        0x9ff.into(),
        500.into(),
    ];
    let wide = file.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "F", "FontDescriptor" => about,
        "DW" => 0, "W" => widths,
    });
    let font = file.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "F", "Encoding" => "Identity-H",
        "DescendantFonts" => vec![wide.into()], "ToUnicode" => letters,
    });
    let mut operations = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F1".into(), 12.into()]),
        Operation::new("Td", vec![50.into(), 700.into()]),
    ];
    for letter in text.encode_utf16() {
        // Where the next one begins, in points: 250 or 500 thousandths of the size.
        let wide = if letter == 32 { 3 } else { 6 };
        let letter = Object::String(letter.to_be_bytes().into(), StringFormat::Hexadecimal);
        operations.push(Operation::new("Tj", vec![letter]));
        operations.push(Operation::new("Td", vec![wide.into(), 0.into()]));
    }
    operations.push(Operation::new("ET", vec![]));
    let content = Content { operations }.encode().unwrap();
    let page = file.get_pages()[&1];
    let old = file.get_page_contents(page)[0];
    let content = Stream::new(dictionary! {}, content);
    file.objects.insert(old, content.into());
    let page = file.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    let fonts = dictionary! { "Font" => dictionary! { "F1" => font } };
    page.set("Resources", fonts);
    file
}

pub fn bytes(mut pdf: Document) -> Vec<u8> {
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    bytes
}

/// A DOCX file whose main part has this between `<w:body>` and `</w:body>`.
pub fn docx(body: &str) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="w" xmlns:mc="mc"><w:body>{body}</w:body></w:document>"#
    );
    zipped("word/document.xml", xml.as_bytes())
}

pub fn zipped(name: &str, content: &[u8]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(name, SimpleFileOptions::default()).unwrap();
    zip.write_all(content).unwrap();
    zip.finish().unwrap().into_inner()
}
