//! Cuts a reply into pieces, while it is still being written. Each piece is shown when its voice begins (VOI-08).

use crate::text::{best_cut, sentence_ends};

/// A shorter piece waits for the next sentence, because the voices read very short ones badly.
const LEAST: usize = 40;
/// A sentence that is longer than this is cut, so that nobody has to wait long for its text or its voice.
const MOST: usize = 300;
/// Code begins and ends with this.
const FENCE: &str = "```";

/// A part of a reply. All pieces of a reply together show exactly the reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub shown: String,
    /// Without code, web addresses and the numbers of sources (VOI-11). Empty if there is nothing to say.
    pub spoken: String,
}

/// Gets the words of a model as they come, and gives back what is complete.
#[derive(Debug, Default)]
pub struct Pieces {
    rest: String,
}

impl Pieces {
    /// Every piece that is complete now. A sentence is complete only when the next word has begun.
    pub fn add(&mut self, words: &str) -> Vec<Piece> {
        self.rest.push_str(words);
        self.cut(false)
    }

    /// Nothing more comes, so this is everything that is left.
    pub fn finish(&mut self) -> Vec<Piece> {
        self.cut(true)
    }

    fn cut(&mut self, is_all: bool) -> Vec<Piece> {
        let mut pieces = Vec::new();
        while let Some((end, is_code)) = next_end(&self.rest, is_all) {
            let rest = self.rest.split_off(end);
            let shown = std::mem::replace(&mut self.rest, rest);
            let spoken = if is_code {
                String::new()
            } else {
                spoken_part(&shown)
            };
            pieces.push(Piece { shown, spoken });
        }
        pieces
    }
}

/// Where the next piece ends, and whether it is code. `None` if more words have to come first.
fn next_end(text: &str, is_all: bool) -> Option<(usize, bool)> {
    if text.is_empty() {
        return None;
    }
    let code = code_begins(text);
    if let Some(begin) = code
        && text[..begin].trim().is_empty()
    {
        let inside = begin + FENCE.len();
        return match text[inside..].find(FENCE) {
            Some(place) => Some((inside + place + FENCE.len(), true)),
            None => is_all.then_some((text.len(), true)),
        };
    }
    let words = &text[..code.unwrap_or(text.len())];
    let ends = sentence_ends(words);
    let is_long_enough = |end: &&usize| words[..**end].trim().chars().count() >= LEAST;
    let end = match ends.iter().find(is_long_enough) {
        Some(end) => *end,
        // Before code, and at the end, also a short one is complete.
        None if code.is_some() || is_all => words.len(),
        None if words.chars().count() > MOST => words.len(),
        None => return None,
    };
    let end = match words.char_indices().nth(MOST) {
        Some((most, _)) if end > most => best_cut(&words[..most]),
        _ => end,
    };
    Some((end, false))
}

/// Code begins with "```" at the beginning of a line.
fn code_begins(text: &str) -> Option<usize> {
    let mut places = text.match_indices(FENCE).map(|(place, _)| place);
    places.find(|place| {
        let line = text[..*place].rsplit('\n').next().unwrap_or_default();
        line.trim().is_empty()
    })
}

fn spoken_part(shown: &str) -> String {
    let mut out = String::new();
    for line in shown.split_inclusive('\n') {
        // The marks of a heading or a quotation.
        let line = line.trim_start().trim_start_matches(['#', '>']);
        without_marks(line, &mut out);
        out.push(' ');
    }
    if !out.contains(char::is_alphanumeric) {
        return String::new();
    }
    out.trim().to_owned()
}

/// Leaves out what nobody would read aloud. Everything else stays as it is, and `readable` looks after it.
fn without_marks(mut rest: &str, out: &mut String) {
    while let Some(sign) = rest.chars().next() {
        if let Some((inside, after)) = between(rest, '`', '`') {
            // A plain word stays, because the sentence would have a hole without it. Real code does not.
            if inside
                .chars()
                .all(|sign| sign.is_alphanumeric() || " -'".contains(sign))
            {
                out.push_str(inside);
            }
            rest = after;
            continue;
        }
        if let Some((inside, after)) = between(rest, '[', ']') {
            if is_source(inside) {
                let words = out.trim_end().len();
                out.truncate(words);
                rest = after;
                continue;
            }
            // Of a link, only its words are read, and not its address.
            if let Some((address, after)) = between(after, '(', ')')
                && !address.contains(char::is_whitespace)
            {
                without_marks(inside, out);
                rest = after;
                continue;
            }
        }
        let in_a_word = out.ends_with(char::is_alphanumeric);
        let is_address = ["http://", "https://", "www."]
            .iter()
            .any(|begin| rest.starts_with(begin));
        if is_address && !in_a_word {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let address =
                rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '”', '*']);
            rest = &rest[address.len()..];
            continue;
        }
        out.push(sign);
        rest = &rest[sign.len_utf8()..];
    }
}

/// What stands between these two signs at the beginning of a line, and what comes after them.
fn between(text: &str, open: char, close: char) -> Option<(&str, &str)> {
    let inside = text.strip_prefix(open)?;
    let (inside, after) = inside.split_once(close)?;
    (!inside.is_empty() && !inside.contains('\n')).then_some((inside, after))
}

/// Such as the 3 of "[3]", or "3, 4" (CTX-05).
fn is_source(inside: &str) -> bool {
    inside.contains(|sign: char| sign.is_ascii_digit())
        && inside
            .chars()
            .all(|sign| sign.is_ascii_digit() || " ,;-–".contains(sign))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(words: &[&str]) -> Vec<Piece> {
        let mut pieces = Pieces::default();
        let mut all: Vec<Piece> = words.iter().flat_map(|word| pieces.add(word)).collect();
        all.extend(pieces.finish());
        all
    }

    fn shown(pieces: &[Piece]) -> Vec<&str> {
        pieces.iter().map(|piece| piece.shown.as_str()).collect()
    }

    fn spoken(text: &str) -> String {
        let pieces = cut(&[text]);
        let spoken: Vec<&str> = pieces.iter().map(|piece| piece.spoken.as_str()).collect();
        spoken.join("|")
    }

    const LONG: &str = "I think that tea is better than coffee for most people. ";
    const NEXT: &str = "It keeps you awake, and it does not make you nervous. ";

    /// Whatever a model writes and however its words come, nothing is lost, doubled or changed.
    #[test]
    fn voi_08_all_pieces_together_are_exactly_the_reply() {
        let texts = [
            format!("{LONG}{NEXT}Yes."),
            "Hi.".into(),
            " \n\n ".into(),
            String::new(),
            format!("  {LONG}\n\n\n{NEXT}  \n"),
            format!("{LONG}\n```rust\nlet a = 1. ;\n\nfn b() {{}}\n```\nAnd so on. "),
            "```\nnever closed. At all. ".into(),
            "```one line``` and more ``` of it".into(),
            "word ".repeat(400),
            "é".repeat(2000),
            "你好。नमस्ते! 😀 “Really?” he asked.\r\nNo. 5 is J. Doe... [a](b) `x. y` [3].".into(),
        ];
        for text in &texts {
            let whole = cut(&[text]);
            assert_eq!(shown(&whole).concat(), *text);
            let letters: Vec<String> = text.chars().map(String::from).collect();
            let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
            let one_by_one = cut(&letters);
            assert_eq!(shown(&one_by_one).concat(), *text);
            let too_long = |piece: &Piece| piece.shown.trim().chars().count() > MOST + 1;
            assert!(!one_by_one.iter().any(too_long), "{one_by_one:?}");
        }
    }

    /// The voice begins long before the model has finished.
    #[test]
    fn voi_08_a_sentence_is_there_as_soon_as_the_next_one_begins() {
        let mut pieces = Pieces::default();
        assert!(pieces.add(LONG).is_empty(), "\"Dr. \" could go on");
        let first = pieces.add("It");
        assert_eq!(shown(&first), [LONG]);
        assert!(pieces.add(&NEXT[2..]).is_empty());
        assert_eq!(shown(&pieces.finish()), [NEXT]);
        assert!(pieces.finish().is_empty());
    }

    #[test]
    fn voi_08_short_sentences_are_spoken_with_the_next_one() {
        let text = format!("Yes. No. {LONG}{NEXT}");
        let first = format!("Yes. No. {LONG}");
        assert_eq!(shown(&cut(&[&text])), [first.as_str(), NEXT]);
        assert_eq!(shown(&cut(&["Yes. ", "Of course."])), ["Yes. Of course."]);
    }

    #[test]
    fn voi_11_code_is_shown_and_not_spoken() {
        let code = "```python\nprint('Hello. You there.')\n```";
        let text = format!("Look:\n{code}\nThat is all.");
        let pieces = cut(&[&text]);
        assert_eq!(shown(&pieces), ["Look:\n", code, "\nThat is all."]);
        assert_eq!(spoken(&text), "Look:||That is all.");
        assert_eq!(spoken("The `cargo` command."), "The cargo command.");
        assert_eq!(spoken("Use `a.b(c)` here."), "Use  here.");
    }

    #[test]
    fn voi_11_addresses_and_numbers_of_sources_are_not_spoken() {
        for (text, wanted) in [
            ("It is so [3]. True [1, 2][4]!", "It is so. True!"),
            ("See [the page](https://a.example/b?c=d).", "See the page."),
            ("See https://a.example/b, or www.b.example.", "See , or ."),
            ("## A title", "A title"),
            ("[Tom] said so", "[Tom] said so"),
            ("[3]", ""),
            ("https://a.example", ""),
            ("---", ""),
            // A sign of the voices in an address was once taken for a word that they cannot read.
            ("[yes](/nˈO/)", "yes"),
        ] {
            assert_eq!(spoken(text), wanted, "{text}");
        }
    }
}
