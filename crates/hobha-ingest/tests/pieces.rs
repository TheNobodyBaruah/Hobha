//! Splitting text into pieces (CTX-01).

use hobha_ingest::{MOST_IN_PIECE, OVERLAP, Page, split};

fn one_page(text: &str) -> Vec<Page> {
    vec![Page {
        number: None,
        text: text.into(),
    }]
}

#[test]
fn ctx_01_a_short_text_is_one_piece() {
    let pieces = split(&one_page("Tea is good."));
    assert_eq!(pieces.len(), 1);
    assert_eq!((pieces[0].page, &*pieces[0].text), (None, "Tea is good."));
}

/// Whatever the text is, nothing is lost and nothing is too long for the model.
#[test]
fn ctx_01_every_part_of_the_text_is_in_a_piece() {
    for sentence in [
        "The kettle sings when the water boils. ",
        "চাহ খাই ভাল লাগে। ",
        "水开了，茶很好喝。",
        "Tee\n\n",
        "abcdefghijklmnopqrstuvwxyz",
        "🍵",
    ] {
        // With numbers, so that every place in the text can be found again.
        let text: String = (1000..1400).map(|n| format!("{n}{sentence}")).collect();
        let text = text.trim();
        let pieces = split(&one_page(text));
        assert!(pieces.len() > 1);
        let mut covered = 0_usize;
        for piece in &pieces {
            assert!(piece.text.len() <= MOST_IN_PIECE, "{sentence}");
            let start = text.find(&piece.text).expect("a part of the text");
            assert!(
                covered <= start + OVERLAP + 8,
                "not too much twice: {sentence}"
            );
            assert!(
                text.get(covered..start).unwrap_or("").trim().is_empty(),
                "{sentence}"
            );
            assert!(start + piece.text.len() > covered, "every piece goes on");
            covered = start + piece.text.len();
        }
        assert_eq!(covered, text.len(), "{sentence}");
    }
}

#[test]
fn ctx_01_pieces_end_where_a_sentence_ends_and_overlap() {
    let text = (0..200).map(|n| format!("This is sentence number {n}. "));
    let pieces = split(&one_page(text.collect::<String>().trim()));
    for two in pieces.windows(2) {
        assert!(two[0].text.ends_with('.'));
        assert!(two[1].text.starts_with("This"));
        let again = two[1].text.split_inclusive('.').next().unwrap();
        assert!(
            two[0].text.contains(again),
            "the last sentences are said again"
        );
    }
}

/// So that an agent can name the page (CTX-05).
#[test]
fn ctx_05_a_piece_never_goes_over_two_pages() {
    let page = |number, text: &str| Page {
        number: Some(number),
        text: text.into(),
    };
    let pieces = split(&[page(1, "One."), page(4, &"Four. ".repeat(500))]);
    assert_eq!((pieces[0].page, &*pieces[0].text), (Some(1), "One."));
    assert!(pieces[1..].iter().all(|piece| piece.page == Some(4)));
    assert!(pieces.len() > 2);
}
