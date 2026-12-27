//! Long texts that have no pages of their own, such as a web page, are read page by page too.

use crate::ToolError;

/// How long such a page is at most, in bytes: about 3,000 tokens.
const PAGE: usize = 12_000;

/// One page of a text, with a line before it that says what this is.
pub fn part(what: &str, text: &str, page: u32) -> Result<String, ToolError> {
    let parts = parts(text, PAGE);
    match (parts.len(), parts.get(page as usize - 1)) {
        (0, _) => Ok(format!("{what}, is empty.")),
        (1, _) => Ok(format!("{what}:\n\n{text}")), // models guess a page also where there is only one
        (all, Some(part)) => Ok(format!("{what}, page {page} of {all}:\n\n{part}")),
        (all, None) => Err(ToolError::Failed(format!(
            "There is no page {page}. It has {all} pages."
        ))),
    }
}

/// Cuts a text after a line if it can, or after a word. No part is longer than `most` bytes.
pub fn parts(text: &str, most: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let mut end = rest.floor_char_boundary(most);
        if end < rest.len() {
            let start = &rest[..end];
            let after = start.rfind('\n').or_else(|| start.rfind(' '));
            end = after.map_or(end, |place| place + 1);
        }
        parts.push(&rest[..end]);
        rest = &rest[end..];
    }
    parts
}

/// Turns `[3]` into `(3)`. In a web page that is a footnote, but here it would name a page of the user's files.
pub fn without_numbers(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(place) = rest.find('[') {
        plain.push_str(&rest[..place]);
        rest = &rest[place + 1..];
        let inside = rest.split_once(']').filter(|(inside, _)| {
            let number = |letter: char| letter.is_ascii_digit() || ",; ".contains(letter);
            inside.contains(|letter: char| letter.is_ascii_digit()) && inside.chars().all(number)
        });
        match inside {
            Some((inside, after)) => {
                plain.push_str(&format!("({inside})"));
                rest = after;
            }
            None => plain.push('['),
        }
    }
    plain + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctx_04_parts_have_everything_and_are_short() {
        for text in [
            "",
            "ä",
            "one two three four\nfive",
            "ääääääääääää",
            "\n\n\n",
        ] {
            for most in [4, 5, 9] {
                let parts = parts(text, most);
                assert_eq!(parts.concat(), text);
                assert!(parts.iter().all(|part| part.len() <= most));
            }
        }
        assert_eq!(parts("one two\nthree", 10), ["one two\n", "three"]);
    }

    #[test]
    fn ctx_05_footnotes_do_not_look_like_sources() {
        for (text, plain) in [
            (
                "Tea is old.[3] Very[1, 2] old.",
                "Tea is old.(3) Very(1, 2) old.",
            ),
            ("[note] [ ] [[4]] [5", "[note] [ ] [(4)] [5"),
            ("", ""),
        ] {
            assert_eq!(without_numbers(text), plain);
        }
    }
}
