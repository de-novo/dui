//! HTML directionality (HTML §3.2.6.4 "The dir attribute") and the inline-style evidence
//! for `direction` and `writing-mode`. The HTML user-agent stylesheet turns the
//! directionality of an element with a `dir` attribute, and of every `bdi`, into its
//! `direction` (HTML §15.3.6: `[dir]:dir(ltr), bdi:dir(ltr), input[type=tel i]:dir(ltr)
//! { direction: ltr }` and the same rule for `rtl`). Author declarations outrank that
//! rule, and an element without either inherits its parent's computed `direction`.

use dui_core::source_model as sm;
use serde::Serialize;
use serde_json::Value;
use unicode_bidi::BidiClass;

/// The first strong character of an element's own text for `dir=auto`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) enum StrongText {
    Ltr,
    Rtl,
    /// No strong character: the auto directionality is null.
    Neutral,
    /// The text, or a descendant that could hold text, is not static.
    Unknown,
}

/// An inline `direction` or `writing-mode` declaration of one element.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash, Serialize)]
pub(crate) enum InlineAxis {
    #[default]
    Absent,
    Value {
        keyword: String,
        important: bool,
    },
    Unknown,
}

fn scan(text: &str) -> StrongText {
    for character in text.chars() {
        match unicode_bidi::bidi_class(character) {
            BidiClass::L => return StrongText::Ltr,
            BidiClass::R | BidiClass::AL => return StrongText::Rtl,
            BidiClass::AN
            | BidiClass::B
            | BidiClass::BN
            | BidiClass::CS
            | BidiClass::EN
            | BidiClass::ES
            | BidiClass::ET
            | BidiClass::FSI
            | BidiClass::LRE
            | BidiClass::LRI
            | BidiClass::LRO
            | BidiClass::NSM
            | BidiClass::ON
            | BidiClass::PDF
            | BidiClass::PDI
            | BidiClass::RLE
            | BidiClass::RLI
            | BidiClass::RLO
            | BidiClass::S
            | BidiClass::WS => {}
        }
    }
    StrongText::Neutral
}

fn literal_dir(element: &sm::Element) -> Option<Option<String>> {
    match element.props.get("dir") {
        None => Some(None),
        Some(sm::Expr::Literal {
            value: Value::String(value),
        }) => Some(Some(value.to_ascii_lowercase())),
        Some(sm::Expr::Literal { value: Value::Null }) | Some(sm::Expr::Undefined) => Some(None),
        Some(_) => None,
    }
}

/// HTML "auto directionality": the first character of bidirectional type L, AL or R
/// in the descendant text, skipping `bdi`, `script`, `style` and `textarea` elements
/// and elements whose `dir` attribute is in a valid state (`ltr`, `rtl`, `auto`).
pub(crate) fn first_strong(children: &[sm::Node]) -> StrongText {
    for child in children {
        let found = match child {
            sm::Node::Text(text) => {
                let mut found = StrongText::Neutral;
                for part in &text.parts {
                    let part = match part {
                        sm::Expr::Literal {
                            value: Value::String(text),
                        } => scan(text),
                        sm::Expr::Literal {
                            value: Value::Number(_) | Value::Bool(_) | Value::Null,
                        }
                        | sm::Expr::Undefined => StrongText::Neutral,
                        _ => StrongText::Unknown,
                    };
                    if part != StrongText::Neutral {
                        found = part;
                        break;
                    }
                }
                found
            }
            sm::Node::Element(element) => {
                let tag = element.tag.to_ascii_lowercase();
                match literal_dir(element) {
                    None => StrongText::Unknown,
                    Some(Some(dir)) if matches!(dir.as_str(), "ltr" | "rtl" | "auto") => {
                        StrongText::Neutral
                    }
                    Some(_) if matches!(tag.as_str(), "bdi" | "script" | "style" | "textarea") => {
                        StrongText::Neutral
                    }
                    Some(_) => first_strong(&element.children),
                }
            }
            sm::Node::Fragment(fragment) => first_strong(&fragment.children),
            sm::Node::Layer(layer) => first_strong(&layer.children),
            sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Placeholder(_) => StrongText::Unknown,
        };
        if found != StrongText::Neutral {
            return found;
        }
    }
    StrongText::Neutral
}

/// Whether an input of type `kind` takes auto directionality from its value: the text,
/// search, tel, url, email, password, hidden and button types, and an invalid type, which is
/// the text state. Compared ASCII case-insensitively without trimming.
fn input_type_reads_value(kind: &str) -> bool {
    const OTHER: [&str; 12] = [
        "checkbox",
        "radio",
        "number",
        "range",
        "color",
        "date",
        "time",
        "month",
        "week",
        "datetime-local",
        "file",
        "image",
    ];
    !OTHER.iter().any(|other| kind.eq_ignore_ascii_case(other))
}

/// The strong text evidence an element needs for its own auto directionality, or
/// `None` when its directionality never reads its text.
pub(crate) fn auto_text_evidence(element: &sm::Element) -> Option<StrongText> {
    let tag = element.tag.to_ascii_lowercase();
    let auto = match literal_dir(element) {
        None => return Some(StrongText::Unknown),
        Some(Some(dir)) => {
            dir == "auto" || (tag == "bdi" && !matches!(dir.as_str(), "ltr" | "rtl"))
        }
        Some(None) => tag == "bdi",
    };
    if !auto {
        return None;
    }
    // HTML §3.2.6.4: an input whose type is text-like or a button reads its value; any other
    // input is ltr. Chrome agrees for every type, measured with a Hebrew value.
    if tag == "input" {
        let value = match element.props.get("value") {
            None => StrongText::Neutral,
            Some(sm::Expr::Literal {
                value: Value::String(value),
            }) => scan(value),
            Some(_) => StrongText::Unknown,
        };
        return Some(match element.props.get("type") {
            None | Some(sm::Expr::Literal { value: Value::Null }) | Some(sm::Expr::Undefined) => {
                value
            }
            Some(sm::Expr::Literal {
                value: Value::String(kind),
            }) if input_type_reads_value(kind) => value,
            Some(sm::Expr::Literal { .. }) => StrongText::Neutral,
            // An unknown type matters only when the value could make it rtl.
            Some(_) => match value {
                StrongText::Ltr | StrongText::Neutral => StrongText::Neutral,
                StrongText::Rtl | StrongText::Unknown => StrongText::Unknown,
            },
        });
    }
    Some(first_strong(&element.children))
}

fn declaration_keyword(text: &str) -> Option<(String, bool)> {
    let (_, value) = text.split_once(':')?;
    let value = value.trim().trim_end_matches(';').trim();
    let (value, important) = match value
        .get(value.len().saturating_sub(10)..)
        .filter(|suffix| suffix.eq_ignore_ascii_case("!important"))
    {
        Some(_) => (value[..value.len() - 10].trim_end(), true),
        None => (value, false),
    };
    value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        .then(|| (value.to_ascii_lowercase(), important))
}

/// The element's own inline `direction` or `writing-mode` declaration. An open style
/// expression that names neither property is absent: the ordinary cascade keeps that
/// leniency for synthetic wrappers (see the strict container proof for the other one).
/// CSS Cascade 5 §6.1: among the declarations of one style attribute a later one wins
/// unless the earlier one is important and it is not. An unreadable one could be either.
fn later(found: &mut InlineAxis, next: InlineAxis) {
    let earlier_important = matches!(
        found,
        InlineAxis::Value {
            important: true,
            ..
        }
    );
    let next_important = matches!(
        next,
        InlineAxis::Value {
            important: true,
            ..
        }
    );
    match next {
        InlineAxis::Absent => {}
        InlineAxis::Unknown => *found = InlineAxis::Unknown,
        InlineAxis::Value { .. } if next_important || !earlier_important => *found = next,
        InlineAxis::Value { .. } => {}
    }
}

/// The `direction` or `writing-mode` a `style` attribute's text declares, read with the
/// ordinary inline declaration parser (used for document facts such as mount ancestors).
pub(crate) fn style_attribute_axis(text: &str, css_property: &str) -> InlineAxis {
    let mut found = InlineAxis::Absent;
    for piece in dui_css::split_declarations(text) {
        let Some((name, _)) = piece.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        if name == css_property
            || (css_property == "writing-mode" && name == "-webkit-writing-mode")
        {
            later(
                &mut found,
                match declaration_keyword(piece) {
                    Some((keyword, important)) => InlineAxis::Value { keyword, important },
                    None => InlineAxis::Unknown,
                },
            );
        }
    }
    found
}

pub(crate) fn inline_axis(element: &sm::Element, css_property: &str) -> InlineAxis {
    let mut found = InlineAxis::Absent;
    let parse = |text: &str| match declaration_keyword(text) {
        Some((keyword, important)) => InlineAxis::Value { keyword, important },
        None => InlineAxis::Unknown,
    };
    let names = |name: &str| {
        let name = name.trim().to_ascii_lowercase();
        name == css_property || (css_property == "writing-mode" && name == "-webkit-writing-mode")
    };
    for style in element
        .style
        .iter()
        .filter(|style| style.from.syntax == sm::StyleSyntax::Inline)
    {
        if style
            .from
            .text
            .split_once(':')
            .is_some_and(|(name, _)| names(name))
        {
            later(&mut found, parse(&style.from.text));
        }
    }
    for style in element
        .unmodeled_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline && names(&style.css_property))
    {
        later(&mut found, parse(&style.text));
    }
    for style in element.unresolved_style.iter().filter(|style| {
        // An unmodeled inline property is also listed in `unmodeled_style` with its
        // text; only an unreadable declaration leaves the keyword unknown.
        style.syntax == sm::StyleSyntax::Inline && !style.reason.starts_with("unmodeled property")
    }) {
        if style
            .text
            .split_once(':')
            .is_some_and(|(name, _)| names(name))
        {
            found = InlineAxis::Unknown;
        }
    }
    let camel = if css_property == "direction" {
        "direction"
    } else {
        "writingMode"
    };
    let object_value = |values: &dyn Fn(&str) -> Option<Option<String>>| values(camel);
    if let Some(expr) = element.props.get("style") {
        let value = match expr {
            sm::Expr::Literal {
                value: Value::Object(values),
            } => object_value(&|key| {
                values
                    .get(key)
                    .map(|value| value.as_str().map(str::to_owned))
            }),
            sm::Expr::Object { properties } => object_value(&|key| {
                properties.get(key).map(|value| match value {
                    sm::Expr::Literal {
                        value: Value::String(text),
                    } => Some(text.clone()),
                    _ => None,
                })
            }),
            _ => None,
        };
        match value {
            None => {}
            Some(Some(text)) => found = parse(&format!("{css_property}: {text}")),
            Some(None) => found = InlineAxis::Unknown,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_strong_character_decides_auto_directionality() {
        assert_eq!(scan("123 שלום abc"), StrongText::Rtl);
        assert_eq!(scan("  abc שלום"), StrongText::Ltr);
        assert_eq!(scan("مرحبا"), StrongText::Rtl);
        assert_eq!(scan("123 - !"), StrongText::Neutral);
    }

    #[test]
    fn inline_keywords_keep_their_importance() {
        assert_eq!(
            declaration_keyword("direction: RTL !important;"),
            Some(("rtl".into(), true))
        );
        assert_eq!(
            declaration_keyword("writing-mode:vertical-rl"),
            Some(("vertical-rl".into(), false))
        );
        assert_eq!(declaration_keyword("direction: var(--d)"), None);
    }
}
