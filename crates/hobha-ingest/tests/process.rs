//! Reading files in a separate process. This program is both sides: started with `READ_DOCUMENT`, it reads
//! one file, and otherwise it runs the checks.

mod common;

use std::env;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::{bomb, bytes, pdf};
use hobha_ingest::{MOST_FILE, READ_DOCUMENT, ReadFile, Reader, Unreadable, answer};
use lopdf::Object;

#[tokio::main]
async fn main() {
    let mut given = env::args().skip(1);
    if given.next().as_deref() == Some(READ_DOCUMENT) {
        answer(given.next().as_deref()).unwrap();
        return;
    }
    let reader = Reader::new(env::current_exe().unwrap());

    let pages = reader.read("tea.pdf", bytes(pdf(&["Tea.", "More."]))).await;
    assert_eq!(pages.unwrap()[1].text, "More.");
    println!("ok: conv_03 a file is read");

    let text = "Tea \"and\" চাহ\n".repeat(200_000);
    let pages = reader.read("long.txt", text.clone().into_bytes()).await;
    assert_eq!(pages.unwrap()[0].text, text.trim());
    println!("ok: conv_03 a long file does not get stuck");

    let refused = reader.read("photo.png", vec![1]).await;
    assert_eq!(refused, Err(Unreadable::UnknownFormat));
    let refused = reader.read("large.txt", vec![b'a'; MOST_FILE + 1]).await;
    assert_eq!(refused, Err(Unreadable::TooLarge));
    println!("ok: conv_03 wrong and large files are refused");

    // A page whose parent is itself. The library goes round in circles until its stack is full, and
    // that ends a whole program.
    let mut circle = pdf(&["Tea."]);
    let page = circle.get_pages()[&1];
    let content = circle.get_object_mut(page).unwrap().as_dict_mut().unwrap();
    content.set("Parent", Object::Reference(page));
    content.remove(b"MediaBox");
    let refused = reader.read("circle.pdf", bytes(circle)).await;
    assert_eq!(refused, Err(Unreadable::Damaged));
    println!("ok: sec a file that crashes its reader does not crash Hobha");

    let bomb = bomb();
    assert!(bomb.len() < 4_000_000, "{}", bomb.len());
    let refused = reader.read("bomb.pdf", bomb).await;
    assert_eq!(refused, Err(Unreadable::Damaged));
    println!("ok: sec a small file cannot fill the computer's memory");

    let deep = "<div>".repeat(200_000).into_bytes();
    let begun = Instant::now();
    let hurried = reader.clone().with_limit(Duration::from_secs(1));
    let refused = hurried.read("deep.html", deep).await;
    assert_eq!(refused, Err(Unreadable::TookTooLong));
    assert!(begun.elapsed() < Duration::from_secs(5));
    println!("ok: sec a file that takes forever is stopped");

    let missing = Reader::new(PathBuf::from("no-such-program"));
    let refused = missing.read("tea.txt", vec![b'a']).await;
    assert_eq!(refused, Err(Unreadable::Damaged));
    println!("ok: conv_03 a reader that cannot start is no crash");
}
