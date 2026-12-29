//! Makes a text easier to read aloud, before `loqui-g2p` turns it into sounds. What it reads wrong was found out in the
//! trial of the voices (M7.0 in `docs/DECISIONS.md`).

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// A text that can be read aloud, and what had to be left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Readable {
    /// It has no square brackets, see [`without_brackets`].
    pub text: String,
    /// Words in a script that the voices cannot read, such as Hindi or Chinese.
    pub unspoken: Vec<String>,
}

pub(crate) fn readable(text: &str) -> Readable {
    let written_out = saints(&dates(&measures(&text.nfc().collect::<String>())));
    let (text, unspoken) = in_our_letters(&written_out);
    Readable {
        // Always last, on exactly what is read. Something before it could put new brackets together.
        text: without_brackets(&text),
        unspoken,
    }
}

/// What stands for a measure after a number, for one and for many.
const MEASURES: [(&str, &str, &str); 13] = [
    ("km/h", "kilometer per hour", "kilometers per hour"),
    ("km²", "square kilometer", "square kilometers"),
    ("m²", "square meter", "square meters"),
    ("km", "kilometer", "kilometers"),
    ("cm", "centimeter", "centimeters"),
    ("mm", "millimeter", "millimeters"),
    ("kg", "kilogram", "kilograms"),
    ("mg", "milligram", "milligrams"),
    ("ml", "milliliter", "milliliters"),
    ("mph", "mile per hour", "miles per hour"),
    ("kWh", "kilowatt hour", "kilowatt hours"),
    ("°C", "degree Celsius", "degrees Celsius"),
    ("°F", "degree Fahrenheit", "degrees Fahrenheit"),
];

/// "5 km" and "5km" become "5 kilometers". Without a number before it, "km" stays as it is.
fn measures(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(|sign: char| sign.is_ascii_digit()) {
        let in_a_word = rest[..start]
            .chars()
            .next_back()
            .is_some_and(char::is_alphabetic);
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let is_number = |sign: char| sign.is_ascii_digit() || matches!(sign, '.' | ',');
        let end = rest.find(|sign| !is_number(sign)).unwrap_or(rest.len());
        let (number, after) = rest.split_at(end);
        out.push_str(number);
        rest = after;
        let unit = after.strip_prefix([' ', '\u{a0}', '\u{202f}']);
        let unit = unit.unwrap_or(after);
        let found = MEASURES.iter().find(|(short, _, _)| {
            let next = unit.strip_prefix(short);
            next.is_some_and(|next| !next.starts_with(char::is_alphanumeric))
        });
        if let Some((short, one, many)) = found
            && number.ends_with(|sign: char| sign.is_ascii_digit())
            && !in_a_word
        {
            out.push(' ');
            out.push_str(if number == "1" { one } else { many });
            rest = &unit[short.len()..];
        }
    }
    out + rest
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const FRACTIONS: [(&str, &str); 5] = [
    ("1/2", "one half"),
    ("1/3", "one third"),
    ("2/3", "two thirds"),
    ("1/4", "one quarter"),
    ("3/4", "three quarters"),
];

/// "24.12.2026" and "2026-12-24" become "December 24, 2026", and "3/4" becomes "three quarters". A date with "/" stays,
/// because nobody can know whether it begins with the day or with the month.
fn dates(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_inclusive(char::is_whitespace) {
        let is_part = |sign: char| sign.is_ascii_digit();
        let (Some(start), Some(end)) = (word.find(is_part), word.rfind(is_part)) else {
            out.push_str(word);
            continue;
        };
        let (before, rest) = word.split_at(start);
        let (inside, after) = rest.split_at(end + 1 - start);
        let fraction = FRACTIONS.iter().find(|(short, _)| *short == inside);
        let written = date(inside).or_else(|| fraction.map(|(_, long)| (*long).to_owned()));
        // Something like "v3/4" or "$1/2" is neither of them.
        match written {
            Some(written) if before.chars().all(|sign| "([\"“‘'*_".contains(sign)) => {
                out.extend([before, &written, after]);
            }
            _ => out.push_str(word),
        }
    }
    out
}

fn date(text: &str) -> Option<String> {
    let numbers = |sign| -> Option<[&str; 3]> {
        let parts: Vec<&str> = text.split(sign).collect();
        parts.try_into().ok()
    };
    let [year, month, day] = match numbers('-') {
        Some(parts) => parts,
        None => {
            let [day, month, year] = numbers('.')?;
            [year, month, day]
        }
    };
    let day: usize = day.parse().ok()?;
    let month: usize = month.parse().ok()?;
    let name = MONTHS.get(month.checked_sub(1)?)?;
    let is_date = year.len() == 4 && year.parse::<u32>().is_ok() && (1..=31).contains(&day);
    is_date.then(|| format!("{name} {day}, {year}"))
}

/// No saint is called like that. So in "He lives on Main St. The shop is there", it was a street.
const BEGIN_A_SENTENCE: [&str; 24] = [
    "A", "An", "And", "As", "At", "But", "He", "I", "If", "In", "It", "My", "On", "Our", "She",
    "So", "That", "The", "Then", "There", "They", "This", "We", "You",
];

/// "St. Louis" becomes "Saint Louis". Otherwise "St." is a street.
fn saints(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(place) = rest.find("St. ") {
        let (before, found) = rest.split_at(place);
        out.push_str(before);
        rest = &found["St. ".len()..];
        if before.ends_with(char::is_alphanumeric) {
            out.push_str("St. "); // the end of another word
        } else if BEGIN_A_SENTENCE.contains(&rest.split(' ').next().unwrap_or(rest)) {
            out.push_str("Street. ");
        } else if rest.starts_with(char::is_uppercase) {
            out.push_str("Saint ");
        } else {
            out.push_str("Street ");
        }
    }
    out + rest
}

/// "café" becomes "cafe", which sounds right. Emojis and arrows disappear. What is left of other scripts is returned,
/// because leaving it out changes what somebody said.
fn in_our_letters(text: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut unspoken: Vec<String> = Vec::new();
    let mut before_is_foreign = false;
    for sign in text.chars() {
        let plain = in_ascii(sign);
        // Some vowels of Hindi are marks on the letter before them.
        let is_foreign = match &plain {
            Some(_) => false,
            None => sign.is_alphanumeric() || (before_is_foreign && is_combining_mark(sign)),
        };
        match plain {
            Some(plain) => out.push_str(&plain),
            None if is_foreign && before_is_foreign => {
                if let Some(word) = unspoken.last_mut() {
                    word.push(sign);
                }
            }
            None => {
                if is_foreign {
                    unspoken.push(sign.to_string());
                }
                out.push(' ');
            }
        }
        before_is_foreign = is_foreign;
    }
    (out, unspoken)
}

fn in_ascii(sign: char) -> Option<String> {
    let known = match sign {
        // Marks for bold words, code and tables.
        '*' | '`' | '~' | '|' | '\\' | '<' | '>' | '^' => " ",
        '—' | '…' | '“' | '”' | '‘' | '’' | '€' | '£' => return Some(sign.into()),
        '–' => "-",
        '„' | '«' => "“",
        '»' => "”",
        '²' => " squared",
        '³' => " cubed",
        '½' => " one half",
        '¼' => " one quarter",
        '¾' => " three quarters",
        '°' => " degrees",
        '×' => " times ",
        'ß' => "ss",
        'æ' => "ae",
        'Æ' => "Ae",
        'œ' => "oe",
        'Œ' => "Oe",
        'ø' => "o",
        'Ø' => "O",
        'ł' => "l",
        'Ł' => "L",
        'đ' | 'ð' => "d",
        'Đ' | 'Ð' => "D",
        'þ' => "th",
        'Þ' => "Th",
        'ı' => "i",
        _ if sign.is_ascii() => return Some(sign.into()),
        _ if sign.is_whitespace() => " ",
        _ => {
            // "é" is an "e" and a mark. "ﬁ" is an "f" and an "i".
            let parts = sign.nfkd().filter(|part| !is_combining_mark(*part));
            let plain: String = parts.collect();
            let is_plain = !plain.is_empty() && plain.is_ascii();
            return is_plain.then_some(plain);
        }
    };
    Some(known.to_owned())
}

/// `loqui-g2p` reads `[word](/sounds/)` as an order to say a word in another way. Agents must not be able to give such
/// an order. Every form of it needs both brackets, so none is ever left. Of a web link, only its words stay.
fn without_brackets(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("](") {
        out.push_str(before);
        out.push(' ');
        // Only an address without spaces is left out, so that no words get lost.
        rest = match after.split_once(')') {
            Some((address, next)) if !address.contains(char::is_whitespace) => next,
            _ => after,
        };
    }
    out.push_str(rest);
    out.replace(['[', ']'], " ")
}

/// The sentences of a text. Joined together, they are the whole text again.
pub(crate) fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut start = 0;
    for end in sentence_ends(text).into_iter().chain([text.len()]) {
        found.push(&text[start..end]);
        start = end;
    }
    found.retain(|sentence| !sentence.trim().is_empty());
    found
}

/// Where the next sentence begins, each time. The end of the text is not one of these places, because nobody knows
/// yet what comes after it.
pub(crate) fn sentence_ends(text: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut start = 0;
    let mut signs = text.char_indices().peekable();
    while let Some((place, sign)) = signs.next() {
        if !sign.is_whitespace() {
            continue;
        }
        // All spaces and new lines between two sentences belong to the first one.
        let mut is_new_line = sign == '\n';
        while let Some((_, next)) = signs.next_if(|(_, next)| next.is_whitespace()) {
            is_new_line |= next == '\n';
        }
        let Some((next, _)) = signs.peek() else {
            break;
        };
        let before = &text[start..place];
        if !before.trim().is_empty() && (is_new_line || ends_a_sentence(before, &text[*next..])) {
            ends.push(*next);
            start = *next;
        }
    }
    ends
}

const SHORT_WORDS: [&str; 13] = [
    "dr", "mr", "mrs", "ms", "prof", "sr", "jr", "vs", "e.g", "i.e", "approx", "fig", "gen",
];

fn ends_a_sentence(before: &str, after: &str) -> bool {
    let before = before.trim_end_matches(['"', '”', '’', '\'', ')']);
    if before.ends_with(['?', '!', '…']) {
        return true;
    }
    let Some(before) = before.strip_suffix('.') else {
        return false;
    };
    let word = before.rsplit(char::is_whitespace).next().unwrap_or(before);
    let word = word.trim_start_matches(['(', '"', '“', '‘']);
    // The J of "J. Smith", but not the word "I".
    let is_initial = word.len() == 1 && word != "I" && word.starts_with(char::is_uppercase);
    // "No. 5" is a number, and "No. Never." are two sentences.
    let is_number = word == "No"
        && after
            .trim_start()
            .starts_with(|sign: char| sign.is_ascii_digit());
    !is_initial && !is_number && !SHORT_WORDS.contains(&word.to_lowercase().as_str())
}

/// The best place to cut a sentence that is too long: the second part begins there. Both parts have something in them,
/// unless there is only one sign.
pub(crate) fn best_cut(text: &str) -> usize {
    let middle = text.len() / 2;
    let is_inside = |place: &usize| {
        let (first, second) = text.split_at(*place);
        !first.trim().is_empty() && !second.trim().is_empty()
    };
    let nearest = |places: &mut dyn Iterator<Item = usize>| {
        places
            .filter(is_inside)
            .min_by_key(|place| place.abs_diff(middle))
    };
    let after = |signs: &'static [char]| {
        // Not the comma of "1,000" and not the colon of "9:30".
        let ends = text
            .match_indices(signs)
            .map(|(place, sign)| place + sign.len());
        ends.filter(|end| text[*end..].starts_with(char::is_whitespace) || signs.contains(&'—'))
    };
    nearest(&mut after(&[';', ':']))
        .or_else(|| nearest(&mut after(&['—'])))
        .or_else(|| nearest(&mut after(&[','])))
        .or_else(|| nearest(&mut after(&[' ', '\t'])))
        .or_else(|| nearest(&mut text.match_indices(' ').map(|(place, _)| place)))
        .unwrap_or_else(|| text.ceil_char_boundary(middle.max(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        let words = readable(text).text;
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn voi_12_measures_are_written_out() {
        for (text, wanted) in [
            (
                "5 km, 1 km and 10kg.",
                "5 kilometers, 1 kilometer and 10 kilograms.",
            ),
            (
                "at 20 °C or 68°F",
                "at 20 degrees Celsius or 68 degrees Fahrenheit",
            ),
            (
                "1,200 km² at 100 km/h",
                "1,200 square kilometers at 100 kilometers per hour",
            ),
            ("0.5 mg, 100 mph", "0.5 milligrams, 100 miles per hour"),
            // These are something else.
            ("a km, 5 kmart, H2 mm, 5. km", "a km, 5 kmart, H2 mm, 5. km"),
            ("an angle of 90°", "an angle of 90 degrees"),
        ] {
            assert_eq!(read(text), wanted);
        }
    }

    #[test]
    fn voi_12_dates_and_fractions_are_written_out() {
        for (text, wanted) in [
            (
                "On 24.12.2026, and 2026-12-24.",
                "On December 24, 2026, and December 24, 2026.",
            ),
            ("(3/4 of it)", "(three quarters of it)"),
            (
                "24/7, 3/4/2026, 1.2.3, 13-13-2026, 555-0123",
                "24/7, 3/4/2026, 1.2.3, 13-13-2026, 555-0123",
            ),
            ("45.13.2026", "45.13.2026"),
        ] {
            assert_eq!(read(text), wanted);
        }
    }

    #[test]
    fn voi_12_letters_with_marks_lose_only_the_mark() {
        assert_eq!(
            read("naïve café, Zürich, Łódź, Straße"),
            "naive cafe, Zurich, Lodz, Strasse"
        );
        // The same, written as two signs.
        assert_eq!(read("cafe\u{301}"), "cafe");
        assert_eq!(
            read("St. Louis, Main St. is"),
            "Saint Louis, Main Street is"
        );
        assert_eq!(read("on Main St. The shop"), "on Main Street. The shop");
        assert_eq!(read("I **love** it 😀 → really"), "I love it really");
        assert!(readable("Łódź 😀 → ½ ² × “a” — b…").unspoken.is_empty());
    }

    #[test]
    fn voi_12_words_in_other_scripts_are_noticed() {
        let found = readable("She said 你好, then नमस्ते to Москва.");
        assert_eq!(found.unspoken, ["你好", "नमस्ते", "Москва"]);
        assert_eq!(read("She said 你好, then"), "She said , then");
    }

    /// An agent must not change how words are said, whatever it writes (VOI-12, SEC-03).
    #[test]
    fn sec_03_no_text_can_give_orders_to_the_voice() {
        for text in [
            "[yes](/nˈO/)",
            "[yes](+2) [5](#a#)",
            "[[yes](b)](/nˈO/)",
            "[yes]*(/nO/) [yes]](/nO/)",
            "[ye[s](x)](/nO/)",
            "[yes](\u{200b}/nO/)",
            "［yes］（/nO/）",
            "[yes\n](/nO/)",
        ] {
            let read = readable(text).text;
            assert!(!read.contains(['[', ']']), "{read}");
        }
        assert_eq!(
            read("see [the page](https://a.example/b) now"),
            "see the page now"
        );
        assert_eq!(read("as in [6]."), "as in 6 .");
    }

    #[test]
    fn voi_08_sentences_end_where_a_speaker_would_stop() {
        let text = "Dr. Smith paid $3.50. \"Really?\" he asked. No. 5 is J. Doe... No. Never!\nI, too, e.g. now";
        let found = sentences(text);
        assert_eq!(found.concat(), text);
        let found: Vec<&str> = found.iter().map(|one| one.trim()).collect();
        let wanted = [
            "Dr. Smith paid $3.50.",
            "\"Really?\"",
            "he asked.",
            "No. 5 is J. Doe...",
            "No.",
            "Never!",
            "I, too, e.g. now",
        ];
        assert_eq!(found, wanted);
        assert!(sentences(" \n ").is_empty());
    }

    #[test]
    fn voi_08_long_sentences_are_cut_at_the_best_place() {
        let cut = |text: &'static str| text.split_at(best_cut(text));
        assert_eq!(cut("one, two: three, four"), ("one, two:", " three, four"));
        assert_eq!(cut("one two three, four"), ("one two three,", " four"));
        assert_eq!(
            cut("at 9:30 for 1,000 days"),
            ("at 9:30 for", " 1,000 days")
        );
        assert_eq!(cut("éééé"), ("éé", "éé"));
    }
}
