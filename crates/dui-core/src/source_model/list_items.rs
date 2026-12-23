//! The markers of a text system's own lists (`listMarkerFormat`), written into the tree that
//! layout and renderers draw.
//!
//! AppKit and UIKit write a marker as text at the start of its paragraph and give the
//! paragraph the indents and tab stops of its list level, in place of its own
//! (`NSTextListElement`, measured on macOS 26 with TextKit 2). So does this: an item gets an
//! inline element with the marker and a tab, tab stops, and a hanging first line.
//!
//! The model has no list object around the items. Items whose paragraphs follow each other
//! are one list, and an item with another format than the one before starts a list inside
//! it, until a format of an outer list comes back.

use super::declaration::{StyleSource, StyleSyntax};
use super::length::LengthUnit;
use super::property::StyleProperty as P;
use super::tree::{Element, Expr, Node, StyleDeclaration, Text};
use super::value::StyleValue;
use std::collections::BTreeMap;

/// How far each list level moves the text, where the marker starts in that room, and the
/// interval of the stops that follow.
const LEVEL: f64 = 36.0;
const MARKER: f64 = 11.0;
const INTERVAL: f64 = 28.0;
/// Enough stops for a marker as wide as a page.
const STOPS: usize = 24;

/// A list whose next item is not known to be the last.
struct Open {
    format: String,
    number: i64,
    marker: String,
}

/// The text of a quoted format, or `None` when the element has no marker of its own.
fn format_of(style: &[StyleDeclaration]) -> Option<&str> {
    let declared = style.iter().rev().find(|declaration| {
        declaration.property == P::ListMarkerFormat && declaration.when.is_none()
    })?;
    match &declared.value {
        StyleValue::Keyword { value } => value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"')),
        _ => None,
    }
}

fn keyword(element: &Element, property: P) -> Option<&str> {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property && declaration.when.is_none())
        .and_then(|declaration| match &declaration.value {
            StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        })
}

fn roman(number: i64) -> String {
    const PARTS: [(i64, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut rest = number;
    let mut text = String::new();
    for (value, letters) in PARTS {
        while rest >= value {
            text.push_str(letters);
            rest -= value;
        }
    }
    text
}

/// The letter of an item. AppKit starts again at `a` after `z`.
fn letter(number: i64) -> String {
    let place = u8::try_from((number - 1).rem_euclid(26)).unwrap_or(0);
    char::from(b'a' + place).to_string()
}

/// One counter of a format as `NSTextList.marker(forItemNumber:)` writes it.
fn counter(name: &str, number: i64) -> Option<String> {
    let upper = |text: String| text.to_uppercase();
    Some(match name {
        "decimal" => number.to_string(),
        "octal" => format!("{number:o}"),
        "lower-hexadecimal" => format!("{number:x}"),
        "upper-hexadecimal" => format!("{number:X}"),
        "lower-alpha" | "lower-latin" => letter(number),
        "upper-alpha" | "upper-latin" => upper(letter(number)),
        "lower-roman" => roman(number),
        "upper-roman" => upper(roman(number)),
        "disc" => "\u{2022}".to_owned(),
        "circle" => "\u{25e6}".to_owned(),
        "square" => "\u{25aa}".to_owned(),
        "hyphen" => "\u{2043}".to_owned(),
        "box" => "\u{25ab}".to_owned(),
        "check" => "\u{2713}".to_owned(),
        "diamond" => "\u{25c6}".to_owned(),
        _ => return None,
    })
}

/// The marker of an item. A name that is not a counter stays as it is written.
fn marker(format: &str, number: i64, enclosing: &str) -> String {
    let mut text = String::new();
    let mut rest = format;
    while let Some((before, after)) = rest.split_once('{') {
        text.push_str(before);
        let Some((name, following)) = after.split_once('}') else {
            text.push('{');
            rest = after;
            continue;
        };
        match counter(name, number) {
            Some(written) => text.push_str(&written),
            None if name == "enclosing" => text.push_str(enclosing),
            None => {
                text.push('{');
                text.push_str(name);
                text.push('}');
            }
        }
        rest = following;
    }
    text.push_str(rest);
    text
}

/// Counts an item and returns its marker and its level, 1 for an outer list.
fn count(open: &mut Vec<Open>, format: &str) -> (String, usize) {
    match open.iter().rposition(|list| list.format == format) {
        Some(level) => open.truncate(level + 1),
        None => open.push(Open {
            format: format.to_owned(),
            number: 0,
            marker: String::new(),
        }),
    }
    let level = open.len();
    let enclosing = level
        .checked_sub(2)
        .and_then(|outer| open.get(outer))
        .map(|list| list.marker.clone())
        .unwrap_or_default();
    if let Some(list) = open.last_mut() {
        list.number += 1;
        list.marker = marker(format, list.number, &enclosing);
        return (list.marker.clone(), level);
    }
    (String::new(), level)
}

/// Whether the content of an element is one paragraph and not a list of paragraphs.
fn one_paragraph(element: &Element) -> bool {
    element.children.iter().all(|child| match child {
        Node::Element(child) => {
            keyword(child, P::Display).is_some_and(|display| display.starts_with("inline"))
                || (keyword(child, P::Display).is_none()
                    && matches!(
                        child.tag.as_str(),
                        "span" | "a" | "b" | "i" | "em" | "strong" | "code" | "br" | "img"
                    ))
        }
        Node::Text(_)
        | Node::Placeholder(_)
        | Node::Fragment(_)
        | Node::Layer(_)
        | Node::Instance(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_) => true,
    })
}

/// The paragraphs of an element whose only content is a text with line breaks.
fn paragraphs(element: &Element) -> Option<Vec<Node>> {
    let [Node::Text(text)] = element.children.as_slice() else {
        return None;
    };
    let [Expr::Literal { value }] = text.parts.as_slice() else {
        return None;
    };
    let value = value.as_str()?.trim_end_matches('\n');
    let kept = keyword(element, P::WhiteSpace)
        .is_some_and(|value| value.starts_with("pre") || value == "break-spaces");
    if !kept || !value.contains('\n') {
        return None;
    }
    let lines = value.split('\n').enumerate();
    Some(
        lines
            .map(|(index, line)| {
                let id = format!("{}::paragraph-{index}", element.id);
                let line = written(&id, line.to_owned(), element);
                Node::Element(plain(id, "div", vec![line], element))
            })
            .collect(),
    )
}

fn written(owner: &str, value: String, near: &Element) -> Node {
    Node::Text(Text {
        id: format!("{owner}/text"),
        parts: vec![Expr::Literal {
            value: value.into(),
        }],
        location: near.location.clone(),
    })
}

fn plain(id: String, tag: &str, children: Vec<Node>, near: &Element) -> Element {
    Element {
        prop_sources: Vec::new(),
        id,
        tag: tag.to_owned(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props: BTreeMap::new(),
        class_evidence: None,
        style: Vec::new(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        control: None,
        symbol: None,
        particles: None,
        children,
        shadow_root: None,
        location: near.location.clone(),
    }
}

fn declare(element: &mut Element, property: P, value: StyleValue) {
    let from = StyleSource {
        syntax: StyleSyntax::UserAgent,
        text: "listMarkerFormat".to_owned(),
        location: element.location.clone(),
    };
    element
        .style
        .retain(|declaration| declaration.property != property);
    element.style.push(StyleDeclaration {
        property,
        value,
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    });
}

/// The stops after the marker, counted from where the text of the level starts.
fn stops(level: f64) -> String {
    let text = LEVEL * level;
    let first = (text / INTERVAL).floor() + 1.0;
    let later = (0..STOPS).map(|index| (first + index as f64) * INTERVAL - text);
    std::iter::once(0.0)
        .chain(later)
        .map(|stop| format!("start {stop}px"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn write(item: &mut Element, open: &mut Vec<Open>, format: &str) {
    let (marker, level) = count(open, format);
    let level = level as f64;
    let dp = |value| StyleValue::Length {
        value,
        unit: LengthUnit::Dp,
    };
    declare(item, P::PaddingStart, dp(LEVEL * level));
    declare(item, P::TextIndent, dp(MARKER - LEVEL));
    let stops = StyleValue::Keyword {
        value: stops(level),
    };
    declare(item, P::TabStops, stops);
    let id = format!("{}::list-marker", item.id);
    let text = written(&id, format!("{marker}\t"), item);
    let mut element = plain(id, "span", vec![text], item);
    let kept = StyleValue::Keyword {
        value: "pre".to_owned(),
    };
    declare(&mut element, P::WhiteSpace, kept);
    item.children.insert(0, Node::Element(element));
}

/// Writes the markers in and under a node. `format` is what the node inherits.
fn attach(node: &mut Node, format: Option<&str>, open: &mut Vec<Open>) {
    let Node::Element(element) = node else {
        for child in node.children_mut() {
            attach(child, format, open);
        }
        return;
    };
    let own = element
        .style
        .iter()
        .any(|declaration| declaration.property == P::ListMarkerFormat);
    let format = if own {
        format_of(&element.style).map(str::to_owned)
    } else {
        format.map(str::to_owned)
    };
    if format.is_none() {
        // A paragraph without a marker ends the lists before it.
        open.clear();
    }
    if let Some(format) = format.as_deref()
        && !element.children.is_empty()
    {
        if let Some(paragraphs) = paragraphs(element) {
            element.children = paragraphs;
        } else if one_paragraph(element) {
            write(element, open, format);
            return;
        }
    }
    for child in &mut element.children {
        attach(child, format.as_deref(), open);
    }
}

impl Node {
    /// Whether a text system's list marker belongs to this node or a descendant.
    pub fn has_list_markers(&self) -> bool {
        matches!(self, Self::Element(element) if format_of(&element.style).is_some())
            || self.children().into_iter().any(Self::has_list_markers)
    }

    /// Writes the marker of every item of a text system's lists into its paragraph. Layout
    /// and renderers draw this tree; source readers keep the original.
    pub fn attach_list_markers(&mut self) {
        attach(self, None, &mut Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_what_appkit_writes() {
        let of = |format: &str, number| marker(format, number, "2.");
        assert_eq!(of("{decimal}.", 1), "1.");
        assert_eq!(of("({lower-alpha})", 27), "(a)");
        assert_eq!(of("{upper-roman}", 27), "XXVII");
        assert_eq!(of("{octal}", 27), "33");
        assert_eq!(of("{lower-hexadecimal}", 27), "1b");
        assert_eq!(of("{enclosing}{lower-alpha})", 2), "2.b)");
        assert_eq!(of("{disc}", 3), "\u{2022}");
        assert_eq!(of("{klingon} {", 3), "{klingon} {");
    }

    #[test]
    fn a_format_of_an_outer_list_continues_its_numbers() {
        let mut open = Vec::new();
        let outer = "{decimal}.";
        let inner = "{enclosing}{lower-alpha})";
        let items = [outer, outer, inner, inner, outer].map(|format| count(&mut open, format));
        let expected = [("1.", 1), ("2.", 1), ("2.a)", 2), ("2.b)", 2), ("3.", 1)];
        assert_eq!(
            items,
            expected.map(|(text, level)| (text.to_owned(), level))
        );
    }

    #[test]
    fn the_stops_of_a_level_start_at_its_text() {
        assert!(stops(1.0).starts_with("start 0px, start 20px, start 48px"));
        assert!(stops(2.0).starts_with("start 0px, start 12px, start 40px"));
    }
}
