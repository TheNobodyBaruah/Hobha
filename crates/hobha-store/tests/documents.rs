//! What only the real database can show about documents.

mod common;

use std::time::Instant;

use common::*;
use hobha_store::*;
use uuid::Uuid;

fn document(name: &str, pieces: impl Iterator<Item = String>) -> NewDocument {
    NewDocument {
        id: Uuid::new_v4(),
        title: name.into(),
        source: name.into(),
        sha256: name.into(),
        text: String::new(),
        pieces: pieces.map(|text| NewPiece { page: None, text }).collect(),
    }
}

/// In a whole question, most words are in every piece. The rare one has to decide.
#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn ctx_02_rare_words_count_more() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let pieces = (0..200).map(|n| match n {
            137 => "Pets sleep in the garden.".to_owned(),
            _ => format!("Where is the way to the {n}th house, and is it the one in the street?"),
        });
        let guide = document("guide", pieces);
        store.add_document(&guide).await.unwrap();
        let question = "Where in the house is the place for pets?";
        let found = store.find_by_words(&[guide.id], question, 3).await.unwrap();
        let best = &store.pieces(&found).await.unwrap()[0];
        assert_eq!(best.text, "Pets sleep in the garden.");
        store.close().await;
    })
    .await;
}

/// Someone removes a file while a conversation with it is saved. Either the conversation has its file, or
/// it is refused; it never loses one without a word.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn conv_03_a_conversation_never_loses_a_file_silently() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        for n in 0..30 {
            let file = document(&format!("{n}"), ["Text.".to_owned()].into_iter());
            store.add_document(&file).await.unwrap();
            let mut new = draft(2);
            new.documents = vec![file.id];
            let (created, dropped) =
                tokio::join!(store.create(&new), store.drop_unused_documents());
            dropped.unwrap();
            let is_here = store.document(file.id, "m").await.is_ok();
            assert_eq!(created.is_ok(), is_here, "{created:?}");
        }
        store.close().await;
    })
    .await;
}

/// About 10 MB of text (PRD section 13, Phase 5). It prints how long each search takes.
#[tokio::test]
#[ignore = "needs HOBHA_DATABASE_URL, see compose.yaml"]
async fn ctx_02_ten_megabytes_are_searched_quickly() {
    with_database(async |url| {
        let store = PgStore::open(&url).await.unwrap();
        let filler = "the tea in the garden is warm and somebody asks about it again ".repeat(17);
        let pieces = (0..9000).map(|n| format!("Piece number{n}. {filler}"));
        let large = document("large", pieces);
        store.add_document(&large).await.unwrap();
        loop {
            let unread = store.unread_pieces("small", 255).await.unwrap();
            if unread.is_empty() {
                break;
            }
            let read = unread.iter().zip(1_u8..=255).map(|(unread, n)| Meaning {
                piece: unread.piece,
                numbers: (0..384_u16)
                    .map(|m| f32::from(m % u16::from(n) + 1))
                    .collect(),
            });
            let read: Vec<Meaning> = read.collect();
            store.save_meanings("small", &read).await.unwrap();
        }
        let begun = Instant::now();
        let words = "Is the tea in the garden of number777 warm?";
        let found = store.find_by_words(&[large.id], words, 20).await.unwrap();
        println!("by words: {:?}", begun.elapsed());
        let best = &store.pieces(&found).await.unwrap()[0];
        assert!(best.text.contains("number777."), "{}", best.text);
        let begun = Instant::now();
        let question = [1.0; 384];
        let near = store
            .find_by_meaning(&[large.id], "small", &question, 20)
            .await;
        assert_eq!(near.unwrap().len(), 20);
        println!("by meaning: {:?}", begun.elapsed());
        store.close().await;
    })
    .await;
}
