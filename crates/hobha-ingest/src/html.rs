//! What a reader would see of a page. Nothing of it is ever run or shown as HTML (SEC-06).

use ego_tree::NodeRef;
use scraper::{Html, Node, Selector};

/// What is inside of these is not for readers.
const HIDDEN: [&str; 7] = [
    "script", "style", "head", "template", "noscript", "svg", "iframe",
];
/// These begin on a new line, and so does what follows them.
const LINES: [&str; 30] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "tr",
    "ul",
]; // `table` needs no place here, because its rows have one

pub fn read(html: &str) -> String {
    text_of(*Html::parse_document(html).root_element(), false)
}

/// Around its main part, a website has menus and other things that are on all of its pages.
pub fn read_main(html: &str) -> String {
    let page = Html::parse_document(html);
    let whole = *page.root_element();
    let main = Selector::parse("main, [role=main]").expect("this is right");
    let mut parts = page.select(&main);
    let main = match (parts.next(), parts.next()) {
        (Some(main), None) => text_of(*main, true),
        _ => String::new(),
    };
    [main, text_of(whole, true)]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or_else(|| text_of(whole, false))
}

fn text_of(part: NodeRef<Node>, without_menus: bool) -> String {
    let mut text = Text::default();
    let mut hidden = 0;
    // This goes in and out of each part, one step after another, so the depth of the page does not matter.
    for edge in part.traverse() {
        let (node, opens) = match edge {
            ego_tree::iter::Edge::Open(node) => (node, true),
            ego_tree::iter::Edge::Close(node) => (node, false),
        };
        match node.value() {
            Node::Element(element) => {
                let name = element.name();
                if HIDDEN.contains(&name) || (without_menus && name == "nav") {
                    hidden += if opens { 1 } else { -1 };
                } else if LINES.contains(&name) {
                    text.gap('\n');
                } else if matches!(name, "td" | "th") && !opens {
                    text.gap('\t');
                }
            }
            Node::Text(words) if opens && hidden == 0 => text.add(words),
            _ => {}
        }
    }
    text.written
}

#[derive(Default)]
struct Text {
    written: String,
    /// What comes before the next word.
    gap: Option<char>,
}

impl Text {
    /// A new line is stronger than a tab, and a tab is stronger than a space.
    fn gap(&mut self, new: char) {
        let strength = |gap| match gap {
            Some('\n') => 3,
            Some('\t') => 2,
            Some(_) => 1,
            None => 0,
        };
        if strength(Some(new)) > strength(self.gap) {
            self.gap = Some(new);
        }
    }

    fn add(&mut self, words: &str) {
        for letter in words.chars() {
            if letter.is_whitespace() {
                self.gap(' ');
                continue;
            }
            if let Some(gap) = self.gap.take()
                && !self.written.is_empty()
            {
                self.written.push(gap);
            }
            self.written.push(letter);
        }
    }
}
