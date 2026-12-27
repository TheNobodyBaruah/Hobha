//! Splitting a text into pieces for the search (CTX-01).

use crate::Page;

/// The longest piece, in bytes. The search model reads at most 512 tokens, which are parts of words. This is
/// far below that in every language that was tried.
pub const MOST_IN_PIECE: usize = 1200;
/// How much a piece repeats of the one before, at most. So a thought that goes over the end of a piece is
/// whole in one of them.
pub const OVERLAP: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub page: Option<u32>,
    pub text: String,
}

#[must_use]
pub fn split(pages: &[Page]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for page in pages {
        let mut rest = page.text.trim();
        while !rest.is_empty() {
            let end = end_of_piece(rest);
            pieces.push(Piece {
                page: page.number,
                text: rest[..end].trim_end().to_owned(),
            });
            if end == rest.len() {
                break;
            }
            rest = rest[start_of_next(&rest[..end])..].trim_start();
        }
    }
    pieces
}

/// The best place to stop is after a paragraph, then after a line, a sentence, or a word.
fn end_of_piece(rest: &str) -> usize {
    if rest.len() <= MOST_IN_PIECE {
        return rest.len();
    }
    let most = rest.floor_char_boundary(MOST_IN_PIECE);
    let half = rest.floor_char_boundary(MOST_IN_PIECE / 2);
    let window = &rest[half..most];
    let place = window
        .rfind("\n\n")
        .or_else(|| window.rfind('\n'))
        .map(|place| place + 1)
        .or_else(|| ends_of_sentences(window).last())
        .or_else(|| window.rfind(char::is_whitespace));
    // A place at the very beginning of the window is still half a piece, so every piece goes on.
    place.map_or(most, |place| half + place)
}

/// Where the next piece begins, in the end of this one: with a sentence, or else with a word.
fn start_of_next(piece: &str) -> usize {
    let from = piece.ceil_char_boundary(piece.len() - OVERLAP);
    let window = &piece[from..];
    let last = |place: &usize| *place < window.trim_end().len();
    let place = ends_of_sentences(window)
        .find(last)
        .or_else(|| window.find(char::is_whitespace));
    place.map_or(from, |place| from + place)
}

/// The places right after a full stop and the like, in several scripts.
fn ends_of_sentences(text: &str) -> impl Iterator<Item = usize> {
    text.char_indices().filter_map(|(place, sign)| {
        let after = place + sign.len_utf8();
        let ends = match sign {
            '。' | '！' | '？' | '।' | '॥' | '\n' => true,
            // Not in `3.5` or `hobha.dev`.
            '.' | '!' | '?' | '…' => text[after..].starts_with(char::is_whitespace),
            _ => false,
        };
        ends.then_some(after)
    })
}
