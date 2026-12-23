//! The `::first-letter` box (CSS Pseudo-Elements 4 §2.3) as an inline element around the
//! first letter of an element's first formatted line.
//!
//! The letter is the first typographic letter unit, with the punctuation right before and
//! right after it (§2.3.1). Leading white space stays outside the box. The search walks the
//! element's content in order, including a `::before` box, through inline and block
//! descendants, and skips boxes that are out of flow or not displayed. It stops without a
//! letter at a replaced or atomic inline box, a line break, a text whose value is not a
//! literal, or a branch or list whose content is not known; there is then no box.

use super::declaration::{StyleSyntax, UnresolvedStyle};
use super::property::StyleProperty;
use super::tree::{Element, Expr, Node, Text};
use super::value::StyleValue;
use unicode_segmentation::UnicodeSegmentation;

enum Search {
    /// Nothing in the walked content yet.
    Continue,
    Wrapped,
    /// Content that has no first letter: a replaced or atomic box, a line break.
    Stop,
    /// Content whose value is not known, which may or may not hold the letter.
    Unknown,
}

const UNKNOWN: &str = "the first letter is in content whose value is not known: a text that \
     is not a literal, or a branch, list or component instance";

/// Wrap the first letter of `host`'s content in `letter`, an element with no children.
/// Returns whether a letter was found. A search that stops at content whose value is not
/// known is recorded on the host as unresolved.
pub(super) fn wrap(host: &mut Element, letter: Element) -> bool {
    let source = letter
        .style
        .first()
        .map(|declaration| declaration.from.clone());
    let mut letter = Some(letter);
    match search(&mut host.children, &mut letter, &|| false) {
        Search::Wrapped => true,
        Search::Continue | Search::Stop => false,
        Search::Unknown => {
            host.unresolved_style.push(UnresolvedStyle {
                css_property: None,
                syntax: source
                    .as_ref()
                    .map_or(StyleSyntax::Stylesheet, |source| source.syntax),
                text: "::first-letter".to_owned(),
                reason: UNKNOWN.to_owned(),
                location: source.map_or_else(|| host.location.clone(), |source| source.location),
            });
            false
        }
    }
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

/// Searches `children` for the letter. `after` says whether inline text follows them on the
/// same line, for a text of punctuation only.
fn search(
    children: &mut Vec<Node>,
    letter: &mut Option<Element>,
    after: &dyn Fn() -> bool,
) -> Search {
    let mut index = 0;
    while index < children.len() {
        let (head, tail) = children.split_at_mut(index + 1);
        let tail: &[Node] = tail;
        let follows = || text_ahead(tail).unwrap_or_else(after);
        let outcome = match &mut head[index] {
            Node::Text(text) => match split(text) {
                Split::Blank => Search::Continue,
                Split::Unknown => Search::Unknown,
                // Chrome 160 makes punctuation alone the letter only when more inline text
                // follows it on the line (`“<b>Hello</b>`), not at the end of the block or
                // before a line break or an atomic box.
                Split::Punctuation(_) if !follows() => Search::Stop,
                Split::Punctuation(parts) | Split::Letter(parts) => {
                    return place(children, index, parts, letter);
                }
            },
            Node::Element(element) => element_search(element, letter, &follows),
            Node::Fragment(fragment) => search(&mut fragment.children, letter, &follows),
            Node::Layer(_)
            | Node::Instance(_)
            | Node::List(_)
            | Node::Branch(_)
            | Node::RenderFunction(_)
            | Node::CreateElement(_)
            | Node::Outlet(_)
            | Node::Invoke(_)
            | Node::Placeholder(_) => Search::Unknown,
        };
        match outcome {
            Search::Continue => index += 1,
            Search::Wrapped | Search::Stop | Search::Unknown => return outcome,
        }
    }
    Search::Continue
}

/// Replaces the text at `index` with its lead, the letter element around the unit, and the
/// rest.
fn place(
    children: &mut Vec<Node>,
    index: usize,
    Parts { lead, unit, rest }: Parts,
    letter: &mut Option<Element>,
) -> Search {
    let (Some(mut letter), Some(Node::Text(template))) = (letter.take(), children.get(index))
    else {
        return Search::Stop;
    };
    let template = template.clone();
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
    Search::Wrapped
}

/// How the search treats an element.
enum Kind {
    /// Not on the first line: not displayed, floated or absolutely positioned.
    Skip,
    /// A box with no letter: replaced, atomic, a line break, or one with its own letter.
    Stop,
    /// Its content continues the search.
    Inside,
}

fn kind(element: &Element) -> Kind {
    let tag = element.tag.to_ascii_lowercase();
    if keyword(element, StyleProperty::Display) == Some("none") {
        return Kind::Skip;
    }
    // A nested block already took the letter with its own rule.
    if element.tag == super::tree::GENERATED_FIRST_LETTER_TAG {
        return Kind::Stop;
    }
    // Out-of-flow boxes are not on the first line.
    if keyword(element, StyleProperty::Float).is_some_and(|side| side != "none")
        || matches!(
            keyword(element, StyleProperty::Position),
            Some("absolute" | "fixed")
        )
    {
        return Kind::Skip;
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
        return Kind::Stop;
    }
    // An atomic inline or a flex, grid or table container starts no first line of ours.
    if keyword(element, StyleProperty::Display).is_some_and(|display| {
        display.starts_with("inline-")
            || matches!(display, "flex" | "grid" | "table" | "ruby" | "math")
    }) {
        return Kind::Stop;
    }
    if element.generated_text.is_some() {
        return Kind::Stop;
    }
    Kind::Inside
}

fn element_search(
    element: &mut Element,
    letter: &mut Option<Element>,
    after: &dyn Fn() -> bool,
) -> Search {
    match kind(element) {
        Kind::Skip => Search::Continue,
        Kind::Stop => Search::Stop,
        Kind::Inside => search(&mut element.children, letter, after),
    }
}

/// Whether inline text comes next on the line in `nodes`: `Some(false)` at a line break, an
/// atomic box, a block or unknown content, `None` when they end first.
fn text_ahead(nodes: &[Node]) -> Option<bool> {
    nodes.iter().find_map(|node| match node {
        Node::Text(text) => match split(text) {
            Split::Blank => None,
            Split::Unknown => Some(false),
            Split::Punctuation(_) | Split::Letter(_) => Some(true),
        },
        Node::Element(element) => match kind(element) {
            Kind::Skip => None,
            Kind::Stop => Some(false),
            // An element with a display of its own here is a block, which ends the line.
            Kind::Inside if keyword(element, StyleProperty::Display).is_some() => Some(false),
            Kind::Inside => text_ahead(&element.children),
        },
        Node::Fragment(fragment) => text_ahead(&fragment.children),
        Node::Layer(_)
        | Node::Instance(_)
        | Node::List(_)
        | Node::Branch(_)
        | Node::RenderFunction(_)
        | Node::CreateElement(_)
        | Node::Outlet(_)
        | Node::Invoke(_)
        | Node::Placeholder(_) => Some(false),
    })
}

/// A text split around its letter: the white space before it, the letter unit and the rest.
struct Parts {
    lead: String,
    unit: String,
    rest: String,
}

enum Split {
    Blank,
    Unknown,
    /// Punctuation and white space only: the unit is the punctuation.
    Punctuation(Parts),
    Letter(Parts),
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
    if at == clusters.len() {
        let end = value.trim_end().len();
        return Split::Punctuation(Parts {
            lead: value[..start].to_owned(),
            unit: value[start..end].to_owned(),
            rest: value[end..].to_owned(),
        });
    }
    at += 1;
    while at < clusters.len() && trailing(first(at)) {
        at += 1;
    }
    let end = clusters.get(at).map_or(value.len(), |(index, _)| *index);
    Split::Letter(Parts {
        lead: value[..start].to_owned(),
        unit: value[start..end].to_owned(),
        rest: value[end..].to_owned(),
    })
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
            Split::Letter(Parts { lead, unit, rest }) => Some((lead, unit, rest)),
            Split::Blank | Split::Unknown | Split::Punctuation(_) => None,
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
        assert!(matches!(split(&text("\"\" ")), Split::Punctuation(_)));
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

    fn host(tag: &str, children: Vec<Node>) -> Element {
        let mut element: Element = serde_json::from_value(serde_json::json!({
            "id": tag,
            "tag": tag,
            "location": { "file": "a.tsx", "line": 1, "column": 1, "start": 0, "end": 0 },
        }))
        .unwrap_or_else(|error| panic!("{error}"));
        element.children = children;
        element
    }

    /// The text of the letter box after wrapping `children` of a block, if any.
    fn letter_of(children: Vec<Node>) -> (Option<String>, usize) {
        let mut block = host("p", children);
        let mut letter = host("p::first-letter", vec![]);
        letter.tag = super::super::GENERATED_FIRST_LETTER_TAG.to_owned();
        let found = wrap(&mut block, letter);
        fn find(nodes: &[Node]) -> Option<String> {
            nodes.iter().find_map(|node| {
                let Node::Element(element) = node else {
                    return None;
                };
                if element.tag != super::super::GENERATED_FIRST_LETTER_TAG {
                    return find(&element.children);
                }
                element.children.iter().find_map(|child| {
                    if let Node::Text(text) = child
                        && let Some(Expr::Literal {
                            value: serde_json::Value::String(value),
                        }) = text.parts.first()
                    {
                        return Some(value.clone());
                    }
                    None
                })
            })
        }
        let unit = find(&block.children);
        assert_eq!(found, unit.is_some());
        (unit, block.unresolved_style.len())
    }

    fn el(tag: &str, children: Vec<Node>) -> Node {
        Node::Element(host(tag, children))
    }

    fn t(value: &str) -> Node {
        Node::Text(text(value))
    }

    #[test]
    fn punctuation_alone_is_the_letter_only_before_more_text_on_the_line() {
        // Chrome 160, `p::first-letter { font-size: 80px }` on 40px text: the line grows
        // (93 px against 46) for `“<b>Hello</b>`, `...<b>w</b>` and `“ <i>x</i>`, and not
        // for `...`, `“<b></b>`, `“<br>x` or `“` before an inline-block.
        assert_eq!(
            letter_of(vec![t("“"), el("b", vec![t("Hello")])]).0,
            Some("“".into())
        );
        assert_eq!(
            letter_of(vec![t("..."), el("b", vec![t("w")])]).0,
            Some("...".into())
        );
        assert_eq!(
            letter_of(vec![t("“ "), el("i", vec![t("x")])]).0,
            Some("“".into())
        );
        assert_eq!(letter_of(vec![t("...")]), (None, 0));
        assert_eq!(letter_of(vec![t("“"), el("b", vec![])]), (None, 0));
        assert_eq!(letter_of(vec![t("“"), el("br", vec![]), t("x")]), (None, 0));
        assert_eq!(
            letter_of(vec![el("b", vec![t("“")]), t("x")]).0,
            Some("“".into())
        );
    }

    #[test]
    fn a_search_stopped_by_unknown_content_is_unresolved_on_the_host() {
        let unknown = Node::Text(Text {
            parts: vec![Expr::Literal {
                value: serde_json::json!(3),
            }],
            ..text("")
        });
        assert_eq!(letter_of(vec![unknown]), (None, 1));
        assert_eq!(letter_of(vec![el("img", vec![]), t("Hello")]), (None, 0));
    }
}
