//! Width features of a container query and the bounds they set.

use crate::cascade::length::IntoLength;
use dui_core::source_model as m;

fn container_length(raw: &str) -> Option<m::Length> {
    crate::value::length(raw).into_length()
}

pub(super) type ContainerWidthBound = (m::Length, bool);

/// Merge one lower or upper width bound when both bounds use the same unit. Mixed units
/// cannot be ordered before the cascade knows the root font size and viewport, so the
/// caller keeps the structured Boolean leaves instead of inventing one tighter bound.
pub(super) fn merge_width_bound(
    existing: &mut Option<ContainerWidthBound>,
    next: m::Length,
    exclusive: bool,
    lower: bool,
) -> bool {
    let Some((current, current_exclusive)) = existing else {
        *existing = Some((next, exclusive));
        return true;
    };
    if current.unit != next.unit {
        return false;
    }
    let tighter = if lower {
        next.value > current.value
    } else {
        next.value < current.value
    };
    if tighter {
        *existing = Some((next, exclusive));
    } else if next.value == current.value {
        *current_exclusive |= exclusive;
    }
    true
}

/// Apply one `width <op> length` or `length <op> width` comparison, where `length_left`
/// records which side of the operator the length token was on. Returns false for an
/// operator outside the CSS range-syntax comparison set.
fn container_range_bound(
    min_width: &mut Option<ContainerWidthBound>,
    max_width: &mut Option<ContainerWidthBound>,
    op: &str,
    length: m::Length,
    length_left: bool,
) -> bool {
    // Flip the operator direction when the length is the left operand.
    let op = if length_left {
        match op {
            "<" => ">",
            ">" => "<",
            "<=" => ">=",
            ">=" => "<=",
            _ => return false,
        }
    } else {
        op
    };
    match op {
        ">=" => merge_width_bound(min_width, length, false, true),
        ">" => merge_width_bound(min_width, length, true, true),
        "<=" => merge_width_bound(max_width, length, false, false),
        "<" => merge_width_bound(max_width, length, true, false),
        "=" => {
            merge_width_bound(min_width, length.clone(), false, true)
                && merge_width_bound(max_width, length, false, false)
        }
        _ => false,
    }
}

/// Parse one parenthesized size feature of a container query. Width and inline-size share
/// the width measurement in a horizontal writing mode; the distinction stays recorded on
/// the condition because the logical feature requires that proof.
pub(super) fn container_size_feature(
    inner: &str,
    min_width: &mut Option<ContainerWidthBound>,
    max_width: &mut Option<ContainerWidthBound>,
    inline_size: &mut bool,
) -> bool {
    let lower = inner.trim().to_ascii_lowercase();
    let width_feature = |name: &str| matches!(name, "width" | "min-width" | "max-width");
    let inline_feature =
        |name: &str| matches!(name, "inline-size" | "min-inline-size" | "max-inline-size");
    if matches!(lower.as_str(), "width" | "inline-size") {
        if lower == "inline-size" {
            *inline_size = true;
        }
        return merge_width_bound(
            min_width,
            m::Length {
                value: 0.0,
                unit: m::LengthUnit::Px,
            },
            true,
            true,
        );
    }
    if let Some((name, value)) = lower.split_once(':') {
        let name = name.trim();
        let value = value.trim();
        let inline = name.starts_with("min-inline")
            || name.starts_with("max-inline")
            || name == "inline-size";
        if !(width_feature(name) || inline_feature(name)) {
            return false;
        }
        let Some(length) = container_length(value) else {
            return false;
        };
        if inline {
            *inline_size = true;
        }
        return match name {
            "min-width" | "min-inline-size" => merge_width_bound(min_width, length, false, true),
            "max-width" | "max-inline-size" => merge_width_bound(max_width, length, false, false),
            _ => {
                merge_width_bound(min_width, length.clone(), false, true)
                    && merge_width_bound(max_width, length, false, false)
            }
        };
    }
    // Range syntax: `width <op> length`, `length <op> width` or a two-sided range.
    // Pad comparison operators with spaces for tokenization, keeping two-character
    // operators together. Container range values are lengths, so `<=`/`>=` are the only
    // multi-character operators and signs inside numbers are unaffected.
    let mut spaced = String::with_capacity(lower.len() + 16);
    let chars: Vec<char> = lower.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let c = chars[index];
        if matches!(c, '<' | '>' | '=') {
            spaced.push(' ');
            spaced.push(c);
            if matches!(c, '<' | '>') && chars.get(index + 1) == Some(&'=') {
                spaced.push('=');
                index += 1;
            }
            spaced.push(' ');
        } else {
            spaced.push(c);
        }
        index += 1;
    }
    let tokens: Vec<&str> = spaced.split_ascii_whitespace().collect();
    let comparison = |token: &str| matches!(token, "<" | "<=" | ">" | ">=" | "=");
    let feature_index = tokens
        .iter()
        .position(|token| matches!(*token, "width" | "inline-size"));
    let Some(feature_index) = feature_index else {
        return false;
    };
    let inline = inline_feature(tokens[feature_index]);
    if inline {
        *inline_size = true;
    }
    match (feature_index, tokens.len()) {
        (0, 3) => {
            // width <op> length
            let Some(length) = container_length(tokens[2]) else {
                return false;
            };
            comparison(tokens[1])
                && container_range_bound(min_width, max_width, tokens[1], length, false)
        }
        (2, 3) => {
            // length <op> width
            let Some(length) = container_length(tokens[0]) else {
                return false;
            };
            comparison(tokens[1])
                && container_range_bound(min_width, max_width, tokens[1], length, true)
        }
        (2, 5) => {
            // length <op> width <op> length. Both comparisons must belong to
            // the same less-than or greater-than range grammar branch.
            let less_than = matches!(tokens[1], "<" | "<=") && matches!(tokens[3], "<" | "<=");
            let greater_than = matches!(tokens[1], ">" | ">=") && matches!(tokens[3], ">" | ">=");
            if !(less_than || greater_than) {
                return false;
            }
            let (Some(left), Some(right)) =
                (container_length(tokens[0]), container_length(tokens[4]))
            else {
                return false;
            };
            container_range_bound(min_width, max_width, tokens[1], left, true)
                && container_range_bound(min_width, max_width, tokens[3], right, false)
        }
        _ => false,
    }
}
