//! The `::first-letter` box (CSS Pseudo-Elements 4 §2.3) as an inline element around the
//! first letter of an element's first formatted line.
//!
//! The letter is the first typographic letter unit, with the punctuation right before and
//! right after it (§2.3.1). Leading white space stays outside the box. The search walks the
//! element's content in order, including a `::before` box, through inline and block
//! descendants, and skips boxes that are out of flow or not displayed. It stops without a
//! letter at a replaced or atomic inline box, a line break, a text whose value is not a
//! literal, or a branch or list whose content is not known; there is then no box.

use super::{Element, Expr, Node, StyleProperty, StyleValue, Text};
use unicode_segmentation::UnicodeSegmentation;

enum Search {
    /// Nothing in the walked content yet.
    Continue,
    Wrapped,
    Stop,
}

/// Wrap the first letter of `host`'s content in `letter`, an element with no children.
/// Returns whether a letter was found.
pub(super) fn wrap(host: &mut Element, letter: Element) -> bool {
    let mut letter = Some(letter);
    matches!(search(&mut host.children, &mut letter), Search::Wrapped)
}

fn keyword(element: &Element, property: StyleProperty) -> Option<&str> {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
        .and_then(|declaration| match &declaration.value {
            StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        })
}

fn search(children: &mut Vec<Node>, letter: &mut Option<Element>) -> Search {
    let mut index = 0;
    while index < children.len() {
        let outcome = match &mut children[index] {
            Node::Text(text) => match split(text) {
                Split::Blank => Search::Continue,
                Split::Unknown => Search::Stop,
                Split::Letter { lead, unit, rest } => {
                    let Some(mut letter) = letter.take() else {
                        return Search::Stop;
                    };
                    let template = text.clone();
                    let piece = |id: String, value: String| {
                        Node::Text(Text {
                            id,
                            parts: vec![Expr::Literal {
                                value: value.into(),
                            }],
                            location: template.location.clone(),
                        })
                    };
                    letter
                        .children
                        .push(piece(format!("{}/text", letter.id), unit));
                    let mut replacement = Vec::new();
                    if !lead.is_empty() {
                        replacement.push(piece(format!("{}::lead", template.id), lead));
                    }
                    replacement.push(Node::Element(letter));
                    if !rest.is_empty() {
                        replacement.push(piece(template.id.clone(), rest));
                    }
                    children.splice(index..=index, replacement);
                    return Search::Wrapped;
                }
            },
            Node::Element(element) => element_search(element, letter),
            Node::Fragment(fragment) => search(&mut fragment.children, letter),
            Node::Layer(_)
            | Node::Instance(_)
            | Node::List(_)
            | Node::Branch(_)
            | Node::RenderFunction(_)
            | Node::CreateElement(_)
            | Node::Outlet(_)
            | Node::Invoke(_)
            | Node::Placeholder(_) => Search::Stop,
        };
        match outcome {
            Search::Continue => index += 1,
            Search::Wrapped | Search::Stop => return outcome,
        }
    }
    Search::Continue
}

fn element_search(element: &mut Element, letter: &mut Option<Element>) -> Search {
    let tag = element.tag.to_ascii_lowercase();
    if keyword(element, StyleProperty::Display) == Some("none") {
        return Search::Continue;
    }
    // A nested block already took the letter with its own rule.
    if element.tag == super::GENERATED_FIRST_LETTER_TAG {
        return Search::Stop;
    }
    // Out-of-flow boxes are not on the first line.
    if keyword(element, StyleProperty::Float).is_some_and(|side| side != "none")
        || matches!(
            keyword(element, StyleProperty::Position),
            Some("absolute" | "fixed")
        )
    {
        return Search::Continue;
    }
    if matches!(
        tag.as_str(),
        "img"
            | "input"
            | "button"
            | "select"
            | "textarea"
            | "svg"
            | "video"
            | "audio"
            | "canvas"
            | "iframe"
            | "object"
            | "embed"
            | "br"
            | "hr"
            | "math"
            | "meter"
            | "progress"
            | "table"
    ) {
        return Search::Stop;
    }
    // An atomic inline or a flex, grid or table container starts no first line of ours.
    if keyword(element, StyleProperty::Display).is_some_and(|display| {
        display.starts_with("inline-")
            || matches!(display, "flex" | "grid" | "table" | "ruby" | "math")
    }) {
        return Search::Stop;
    }
    if element.generated_text.is_some() {
        return Search::Stop;
    }
    search(&mut element.children, letter)
}

enum Split {
    Blank,
    Unknown,
    Letter {
        lead: String,
        unit: String,
        rest: String,
    },
}

fn split(text: &Text) -> Split {
    let mut value = String::new();
    for part in &text.parts {
        match part {
            Expr::Literal {
                value: serde_json::Value::String(piece),
            } => value.push_str(piece),
            _ => return Split::Unknown,
        }
    }
    let start = value.len() - value.trim_start().len();
    if start == value.len() {
        return Split::Blank;
    }
    // CSS Pseudo-Elements 4 §2.3.1: the letter is one typographic letter unit, an
    // extended grapheme cluster (Chrome 160 keeps flags, emoji sequences and Indic
    // conjuncts whole), with the punctuation before it, and white space between that
    // punctuation, and the punctuation after it.
    let clusters: Vec<(usize, &str)> = value[start..]
        .grapheme_indices(true)
        .map(|(at, cluster)| (start + at, cluster))
        .collect();
    let first = |at: usize| clusters[at].1.chars().next().unwrap_or(' ');
    let mut at = 0;
    while at < clusters.len() && (leading(first(at)) || at > 0 && first(at).is_whitespace()) {
        at += 1;
    }
    // Punctuation with no letter after it in this text is not a first letter here.
    if at == clusters.len() {
        return Split::Unknown;
    }
    at += 1;
    while at < clusters.len() && trailing(first(at)) {
        at += 1;
    }
    let end = clusters.get(at).map_or(value.len(), |(index, _)| *index);
    Split::Letter {
        lead: value[..start].to_owned(),
        unit: value[start..end].to_owned(),
        rest: value[end..].to_owned(),
    }
}

/// Unicode punctuation of the classes CSS Pseudo-Elements 4 §2.3.1 names: open, close,
/// initial, final and other punctuation (Ps, Pe, Pi, Pf, Po). Dashes (Pd) and connectors
/// (Pc) are not included. The non-ASCII set covers the common quotation marks, brackets
/// and stops.
fn punctuation(c: char) -> bool {
    matches!(
        c,
        '!' | '"'
            | '#'
            | '%'
            | '&'
            | '\''
            | '('
            | ')'
            | '*'
            | ','
            | '.'
            | '/'
            | ':'
            | ';'
            | '?'
            | '@'
            | '['
            | '\\'
            | ']'
            | '{'
            | '}'
            | '¡'
            | '§'
            | '«'
            | '¶'
            | '·'
            | '»'
            | '¿'
            | '‘'
            | '’'
            | '‚'
            | '‛'
            | '“'
            | '”'
            | '„'
            | '‟'
            | '‹'
            | '›'
            | '…'
            | '、'
            | '。'
            | '〈'
            | '〉'
            | '《'
            | '》'
            | '「'
            | '」'
            | '『'
            | '』'
            | '【'
            | '】'
            | '（'
            | '）'
            | '！'
            | '？'
            | '，'
            | '．'
            | '：'
            | '；'
    )
}

/// Punctuation that may stand before the letter: every class CSS Pseudo-Elements 4
/// §2.3.1 names, plus dashes, connectors and the common other punctuation Chrome 160
/// takes (`- H`, `—H`, `_a`, `•H`, `†a`).
fn leading(c: char) -> bool {
    punctuation(c) || dash(c) || connector(c) || other_punctuation(c)
}

/// Punctuation that may follow the letter: not an opening bracket or a dash (Chrome 160
/// takes `A)`, `A”`, `A»` and `A_`, but not `A(`, `A-` or `A—`).
fn trailing(c: char) -> bool {
    (punctuation(c) || connector(c) || other_punctuation(c)) && !open(c)
}

/// Open punctuation (Ps).
fn open(c: char) -> bool {
    matches!(
        c,
        '(' | '[' | '{' | '‚' | '„' | '〈' | '《' | '「' | '『' | '【' | '（' | '［' | '｛'
    )
}

/// Dash punctuation (Pd).
fn dash(c: char) -> bool {
    matches!(
        c,
        '-' | '‐' | '‑' | '‒' | '–' | '—' | '―' | '〜' | '゠' | '－'
    )
}

/// Connector punctuation (Pc).
fn connector(c: char) -> bool {
    matches!(c, '_' | '‿' | '⁀' | '⁔' | '＿')
}

/// Other punctuation (Po) outside the ASCII and quotation set of [`punctuation`].
fn other_punctuation(c: char) -> bool {
    matches!(
        c,
        '•' | '‣'
            | '†'
            | '‡'
            | '‰'
            | '‱'
            | '′'
            | '″'
            | '‴'
            | '※'
            | '‼'
            | '⁇'
            | '⁈'
            | '⁉'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Text {
        Text {
            id: "t".into(),
            parts: vec![Expr::Literal {
                value: value.into(),
            }],
            location: super::super::Location {
                file: "a.tsx".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 0,
            },
        }
    }

    fn parts(value: &str) -> Option<(String, String, String)> {
        match split(&text(value)) {
            Split::Letter { lead, unit, rest } => Some((lead, unit, rest)),
            Split::Blank | Split::Unknown => None,
        }
    }

    #[test]
    fn the_letter_takes_the_punctuation_around_it_but_not_leading_space() {
        assert_eq!(parts("Hello"), Some(("".into(), "H".into(), "ello".into())));
        assert_eq!(
            parts("  \"(Hello)\" world"),
            Some(("  ".into(), "\"(H".into(), "ello)\" world".into()))
        );
        assert_eq!(
            parts("H. world"),
            Some(("".into(), "H.".into(), " world".into()))
        );
        assert_eq!(
            parts("e\u{0301}tude"),
            Some(("".into(), "e\u{0301}".into(), "tude".into()))
        );
        assert!(matches!(split(&text("   ")), Split::Blank));
        assert!(matches!(split(&text("\"\" ")), Split::Unknown));
    }

    #[test]
    fn the_letter_is_a_grapheme_cluster_with_chrome_punctuation() {
        // Chrome 160 enlarges each of these units whole.
        let unit = |value: &str| parts(value).map(|(_, unit, _)| unit);
        for (value, expected) in [
            ("🇰🇷 Korea", "🇰🇷"),
            ("👍🏽 ok", "👍🏽"),
            ("👨\u{200d}👩\u{200d}👧 ok", "👨\u{200d}👩\u{200d}👧"),
            ("किताब", "कि"),
            ("“\u{0300}A", "“\u{0300}A"),
            ("« Bonjour", "« B"),
            ("«\u{a0}Bonjour", "«\u{a0}B"),
            ("“ Hello", "“ H"),
            ("- Hello", "- H"),
            ("—Hello", "—H"),
            ("•Hello", "•H"),
            ("†abc", "†a"),
            ("_abc", "_a"),
            ("A(b) c", "A"),
            ("A) c", "A)"),
            ("A_ c", "A_"),
            ("A- c", "A"),
        ] {
            assert_eq!(unit(value).as_deref(), Some(expected), "{value}");
        }
    }
}
