//! Selected text: the `textSelection` input state and the `highlight` condition of the styles
//! that apply to it.
//!
//! A selection is a range between two points in text nodes, as a DOM `Range` is (DOM §5.2), so
//! it can span nodes. A point is a text node and an offset in UTF-8 bytes into that node's
//! literal text, the unit of [`super::Location`]. An offset must fall on a character boundary.
//! The start comes before the end, or is the same point, in the document order of the component
//! that holds both nodes. Absent means nothing is selected.

use super::{Expr, Node, SourceModel, StyleProperty};
use serde::{Deserialize, Serialize};

/// The selected range of text.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextSelection {
    pub start: TextPoint,
    pub end: TextPoint,
}

/// A place between two characters of a text node.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextPoint {
    /// The id of a [`super::Text`] node.
    pub node: String,
    /// UTF-8 bytes into the node's literal text.
    pub offset: usize,
}

/// The part of an element's text a declaration styles instead of the element itself: CSS
/// highlight pseudo-elements (CSS Pseudo-Elements 4 §3) and the placeholder of a field (§4.2).
/// A declaration with this condition never styles the element's own box or text.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Highlight {
    /// The selected text (`::selection`).
    Selection,
    /// The text an empty field shows in place of a value (`::placeholder`).
    Placeholder,
}

impl Highlight {
    /// Whether `property` applies to a highlight (CSS Pseudo-Elements 4 §3.2): the colour, the
    /// background colour, text decoration and its longhands, the text shadow, the emphasis colour
    /// and the fill and stroke of the glyphs.
    pub fn styles(property: StyleProperty) -> bool {
        use StyleProperty as P;
        matches!(
            property,
            P::Color
                | P::Background
                | P::TextDecorationLine
                | P::TextDecorationColor
                | P::TextDecorationStyle
                | P::TextDecorationThickness
                | P::TextShadow
                | P::TextEmphasisColor
                | P::TextFillColor
                | P::TextStrokeColor
                | P::TextStrokeWidth
        )
    }

    /// Whether `property` applies to a placeholder (CSS Pseudo-Elements 4 §4.2 names the
    /// properties of `::first-line`, §2.1) and changes no more than its text.
    pub fn styles_placeholder(property: StyleProperty) -> bool {
        use StyleProperty as P;
        Self::styles(property)
            || matches!(
                property,
                P::Opacity
                    | P::FontFamily
                    | P::FontSize
                    | P::FontStyle
                    | P::FontWeight
                    | P::LetterSpacing
                    | P::WordSpacing
                    | P::LineHeight
                    | P::TextTransform
            )
    }
}

/// The literal text of a text node, or `None` when a part is not a literal.
pub fn literal_text(parts: &[Expr]) -> Option<String> {
    parts
        .iter()
        .map(|part| {
            let Expr::Literal { value } = part else {
                return None;
            };
            match value {
                serde_json::Value::String(text) => Some(text.clone()),
                serde_json::Value::Number(number) => Some(number.to_string()),
                serde_json::Value::Bool(value) => Some(value.to_string()),
                serde_json::Value::Null
                | serde_json::Value::Array(_)
                | serde_json::Value::Object(_) => None,
            }
        })
        .collect()
}

/// The text nodes of a tree in document order, with their literal text.
pub fn text_nodes<'a>(node: &'a Node, out: &mut Vec<(&'a str, Option<String>)>) {
    if let Node::Text(text) = node {
        out.push((text.id.as_str(), literal_text(&text.parts)));
    }
    for child in node.children() {
        text_nodes(child, out);
    }
}

/// What is wrong with the model's selection, as `(pointer, message)` pairs.
pub fn problems(model: &SourceModel) -> Vec<(String, String)> {
    let Some(selection) = &model.text_selection else {
        return Vec::new();
    };
    let mut problems = Vec::new();
    let mut places = Vec::new();
    for (name, point) in [("start", &selection.start), ("end", &selection.end)] {
        let pointer = format!("/textSelection/{name}");
        match place(model, point) {
            Ok(found) => places.push(found),
            Err(message) => problems.push((pointer, message)),
        }
    }
    if let [(component, start, _), (other, end, _)] = places.as_slice() {
        if component != other {
            problems.push((
                "/textSelection".to_owned(),
                "start and end must be in the same component".to_owned(),
            ));
        } else if start > end {
            problems.push((
                "/textSelection".to_owned(),
                "start must not come after end".to_owned(),
            ));
        }
    }
    problems
}

/// The component, the point's place in document order and the node's text length.
fn place(model: &SourceModel, point: &TextPoint) -> Result<(usize, (usize, usize), usize), String> {
    for (index, component) in model.components.iter().enumerate() {
        let mut texts = Vec::new();
        text_nodes(&component.root, &mut texts);
        let Some(at) = texts.iter().position(|(id, _)| *id == point.node) else {
            continue;
        };
        let Some(text) = &texts[at].1 else {
            return Err(format!(
                "text node {:?} has text that is not literal",
                point.node
            ));
        };
        if !text.is_char_boundary(point.offset) {
            return Err(format!(
                "offset {} is not a character boundary of text node {:?}",
                point.offset, point.node
            ));
        }
        return Ok((index, (at, point.offset), text.len()));
    }
    Err(format!("names no text node {:?}", point.node))
}
