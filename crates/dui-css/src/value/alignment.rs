//! Alignment keywords and the `place-*` shorthands.

use super::flex::flex_wrap;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub fn alignment_keyword(name: &str, value: &str) -> Option<&'static str> {
    match (name, value) {
        (
            "align-items" | "justify-items" | "align-self" | "justify-self",
            "start" | "flex-start",
        ) => Some("start"),
        ("align-items" | "justify-items" | "align-self" | "justify-self", "end" | "flex-end") => {
            Some("end")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "center") => {
            Some("center")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "stretch") => {
            Some("stretch")
        }
        ("align-items" | "justify-items" | "align-self" | "justify-self", "baseline") => {
            Some("baseline")
        }
        ("align-self" | "justify-self", "auto") => Some("auto"),
        // CSS Anchor Positioning 1 §3.3.1: center on the anchor of an anchored box.
        ("align-self" | "justify-self", "anchor-center") => Some("anchorCenter"),
        ("justify-content" | "align-content", "start" | "flex-start") => Some("start"),
        ("justify-content" | "align-content", "end" | "flex-end") => Some("end"),
        ("justify-content" | "align-content", "center") => Some("center"),
        ("justify-content" | "align-content", "stretch") => Some("stretch"),
        ("align-content", "baseline") => Some("baseline"),
        ("justify-content" | "align-content", "space-between") => Some("spaceBetween"),
        ("justify-content" | "align-content", "space-around") => Some("spaceAround"),
        ("justify-content" | "align-content", "space-evenly") => Some("spaceEvenly"),
        _ => None,
    }
}

pub fn flex_keyword(name: &str, literal: Option<&str>, source: &str) -> Option<(Vec<P>, V)> {
    let property = match name {
        "align-items" => P::AlignItems,
        "justify-items" => P::JustifyItems,
        "justify-self" => P::JustifySelf,
        "align-self" => P::AlignSelf,
        "align-content" => P::AlignContent,
        "justify-content" => P::JustifyContent,
        "flex-direction" => P::Direction,
        "flex-wrap" => P::Wrap,
        _ => return None,
    };
    let value = literal.map(str::trim).map(str::to_ascii_lowercase);
    let keyword = match name {
        "flex-direction" => match value.as_deref() {
            Some(v @ ("row" | "column" | "row-reverse" | "column-reverse")) => Some(v),
            _ => None,
        },
        "flex-wrap" => value
            .as_deref()
            .and_then(|v| flex_wrap(&v.split_ascii_whitespace().collect::<Vec<_>>())),
        _ => value.as_deref().and_then(|v| alignment_keyword(name, v)),
    };
    let value = match keyword {
        Some(v) => V::Keyword { value: v.into() },
        None => V::Unresolved {
            text: source.into(),
            reason: "Unsupported flex layout value".into(),
            refinement: None,
        },
    };
    Some((vec![property], value))
}

pub fn unresolved_alignment(raw: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: "Unsupported alignment shorthand value".into(),
        refinement: None,
    }
}

/// Decompose the CSS place-* shorthands. A missing second value repeats the first.
/// Values outside the simple keyword subset stay unresolved on both longhands rather
/// than guessing how multi-keyword baseline or overflow-position grammar splits.
pub fn alignment_shorthand(name: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let (first, second) = match name {
        "place-items" => (P::AlignItems, P::JustifyItems),
        "place-self" => (P::AlignSelf, P::JustifySelf),
        "place-content" => (P::AlignContent, P::JustifyContent),
        _ => return None,
    };
    let first_css = match name {
        "place-items" => "align-items",
        "place-self" => "align-self",
        _ => "align-content",
    };
    let second_css = match name {
        "place-items" => "justify-items",
        "place-self" => "justify-self",
        _ => "justify-content",
    };
    let words: Vec<_> = raw.split_ascii_whitespace().collect();
    let parsed = match words.as_slice() {
        [one] => Some((*one, *one)),
        [first_value, second_value] => Some((*first_value, *second_value)),
        _ => None,
    }
    .filter(|(a, b)| {
        alignment_keyword(first_css, a).is_some() && alignment_keyword(second_css, b).is_some()
    });
    if let Some((a, b)) = parsed {
        return Some(vec![
            (
                first,
                V::Keyword {
                    value: alignment_keyword(first_css, a)?.into(),
                },
            ),
            (
                second,
                V::Keyword {
                    value: alignment_keyword(second_css, b)?.into(),
                },
            ),
        ]);
    }
    let unresolved = unresolved_alignment(raw);
    Some(vec![(first, unresolved.clone()), (second, unresolved)])
}
