//! The value grammar of each simple style that keywords, numbers and lengths alone do not cover.

use super::words::{auto, number, px, quoted_text, word_set, words};
use dui_core::source_model::StyleValue as V;

/// CSS `<line-width>`. The keyword thicknesses are those of borders.
pub(super) fn line_width(raw: &str) -> Option<V> {
    match crate::value::border_width_keyword_px(raw) {
        Some(value) => Some(px(value)),
        None => crate::value::length(raw),
    }
}

/// CSS Writing Modes 4 §9.1: `digits` without a count is `digits 2`.
pub(super) fn combine_upright(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    words(match parts.as_slice() {
        ["digits"] => "digits 2".into(),
        parts => parts.join(" "),
    })
}

/// CSS Containment 2 §2: `strict` and `content` name fixed sets.
pub(super) fn containment(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    words(match lower.as_str() {
        "none" => lower,
        "strict" => "size layout style paint".into(),
        "content" => "layout style paint".into(),
        other => word_set(
            other,
            &[
                &["size", "inline-size"],
                &["layout"],
                &["style"],
                &["paint"],
            ],
        )?,
    })
}

/// CSS Will Change 1 §2: `auto | <animateable-feature>#`. Entries that change no frame,
/// such as `scroll-position`, `contents` or a property without a containing block or stacking
/// effect, are dropped; a list left empty is `auto`.
pub(super) fn will_change(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let groups = dui_core::source_model::WILL_CHANGE;
    let mut chosen = vec![false; groups.len()];
    for entry in lower.split(',').map(str::trim) {
        if entry.is_empty() || entry.contains(char::is_whitespace) {
            return None;
        }
        // `auto` and the CSS-wide keywords are not list entries (CSS Will Change 1 §2).
        if matches!(entry, "auto" | "will-change" | "none" | "all") {
            if entry == "auto" && !lower.contains(',') {
                return words("auto".into());
            }
            return None;
        }
        let entry = will_change_alias(entry);
        if let Some(index) = groups.iter().position(|group| group.contains(&entry)) {
            chosen[index] = true;
        }
    }
    let kept: Vec<&str> = groups
        .iter()
        .zip(chosen)
        .filter_map(|(group, on)| on.then_some(group[0]))
        .collect();
    words(if kept.is_empty() {
        "auto".into()
    } else {
        kept.join(" ")
    })
}

/// Prefixed and shorthand names that Chrome 159 treats as the property they set: on a static
/// box each makes the same containing block or stacking context as the name it maps to.
/// `-webkit-backdrop-filter`, `mask-border`, `offset-distance` and the other mask and offset
/// longhands make neither there, so they are not mapped and are dropped.
fn will_change_alias(entry: &str) -> &str {
    match entry {
        "-webkit-transform" => "transform",
        "-webkit-transform-style" => "transform-style",
        "-webkit-perspective" => "perspective",
        "-webkit-filter" => "filter",
        "offset" | "offset-position" => "offset-path",
        "mask-image"
        | "-webkit-mask"
        | "-webkit-mask-image"
        | "-webkit-mask-box-image"
        | "-webkit-mask-box-image-source" => "mask",
        "-webkit-clip-path" => "clip-path",
        "-webkit-opacity" => "opacity",
        other => other,
    }
}

/// CSS Scroll Snap 1 §5.1: `none | [ x | y | block | inline | both ] [ mandatory |
/// proximity ]?`. A missing strictness is `proximity`.
pub(super) fn snap_type(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower.trim() == "none" {
        return words(lower.trim().into());
    }
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    let (axis, strictness) = match parts.as_slice() {
        [axis] => (*axis, "proximity"),
        [axis, strictness] => (*axis, *strictness),
        _ => return None,
    };
    let axis_ok = matches!(axis, "x" | "y" | "block" | "inline" | "both");
    let strict_ok = matches!(strictness, "mandatory" | "proximity");
    (axis_ok && strict_ok).then(|| V::Keyword {
        value: format!("{axis} {strictness}"),
    })
}

/// CSS Scroll Snap 1 §6.3: `[ none | start | end | center ]{1,2}`, block axis first. One value
/// sets both axes.
pub(super) fn snap_align(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    let value = match parts.as_slice() {
        [both] => format!("{both} {both}"),
        [block, inline] => format!("{block} {inline}"),
        _ => return None,
    };
    dui_core::source_model::SNAP_ALIGNMENTS
        .contains(&value.as_str())
        .then_some(V::Keyword { value })
}

/// `auto? [ none | <length> ]`: a first frame has no remembered size.
pub(super) fn contained_size(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let fallback = lower
        .strip_prefix("auto")
        .filter(|rest| rest.starts_with(|c: char| c.is_ascii_whitespace()))
        .map_or(lower.as_str(), str::trim);
    if fallback == "none" {
        return words("none".into());
    }
    crate::value::length(fallback)
}

pub(super) fn margin_trim(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    words(match lower.as_str() {
        "none" => lower,
        "block" => "block-start block-end".into(),
        other => word_set(other, &[&["block-start"], &["block-end"]])?,
    })
}

/// CSS Images 3 §6.1: the angle rounds to the nearest quarter turn, up when ambiguous.
pub(super) fn image_orientation(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if matches!(lower.as_str(), "from-image" | "none") {
        return words(lower);
    }
    let mut flip = false;
    let mut turns = None;
    for word in lower.split_ascii_whitespace() {
        if word == "flip" {
            if flip {
                return None;
            }
            flip = true;
        } else {
            let quarter = angle_degrees(word)? / 90.0;
            let quarter = (quarter + 0.5).floor().rem_euclid(4.0);
            if turns.replace(quarter).is_some() {
                return None;
            }
        }
    }
    let rotation = match turns {
        Some(1.0) => "rotate-90",
        Some(2.0) => "rotate-180",
        Some(3.0) => "rotate-270",
        _ => "",
    };
    words(match (flip, rotation) {
        (true, "") => "flip".into(),
        (true, rotation) => format!("flip-{rotation}"),
        // An upright image with its metadata ignored.
        (false, "") => "none".into(),
        (false, rotation) => rotation.into(),
    })
}

fn angle_degrees(word: &str) -> Option<f64> {
    if word == "0" {
        return Some(0.0);
    }
    [
        ("deg", 1.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("turn", 360.0),
    ]
    .into_iter()
    .find_map(|(unit, factor)| {
        let value: f64 = word.strip_suffix(unit)?.parse().ok()?;
        value.is_finite().then_some(value * factor)
    })
}

pub(super) fn size_adjust(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if matches!(lower.as_str(), "auto" | "none") {
        return words(lower);
    }
    let percent: f64 = lower.strip_suffix('%')?.trim().parse().ok()?;
    Some(V::Number {
        value: percent / 100.0,
    })
}

pub(super) fn text_justify(raw: &str) -> Option<V> {
    const METHOD: &[&str] = &["auto", "none", "inter-word", "inter-character", "ruby"];
    let lower = raw.to_ascii_lowercase();
    let value = match lower.as_str() {
        // The CSS Text 3 name of `inter-character`.
        "distribute" => "inter-character".into(),
        "no-compress" => "auto no-compress".into(),
        other => word_set(other, &[METHOD, &["no-compress"]])?,
    };
    words(value)
}

/// CSS Inline 3 §5.2: one metric names both edges.
pub(super) fn text_box_edge(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    words(match parts.as_slice() {
        ["auto"] => "auto".into(),
        [edge] => format!("{edge} {edge}"),
        [over, under] => format!("{over} {under}"),
        _ => return None,
    })
}

/// CSS Text Decoration 4 §3.1. A shape alone is filled. A fill alone picks its shape from
/// the writing mode, so it stays unresolved.
pub(super) fn emphasis_mark(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return words(lower);
    }
    if let Some(text) = quoted_text(raw) {
        return Some(text);
    }
    const SHAPES: &[&str] = &["dot", "circle", "double-circle", "triangle", "sesame"];
    let value = word_set(&lower, &[&["filled", "open"], SHAPES])?;
    words(if SHAPES.contains(&value.as_str()) {
        format!("filled {value}")
    } else {
        value
    })
}

pub(super) fn emphasis_position(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let value = word_set(&lower, &[&["over", "under"], &["right", "left"]])?;
    words(if matches!(value.as_str(), "over" | "under") {
        format!("{value} right")
    } else {
        value
    })
}

/// A plain number in a vector geometry value counts user units, which are CSS px (SVG 2
/// §8.9). Engines accept it in style sheets as well as in presentation attributes.
pub(super) fn user_length(raw: &str) -> Option<V> {
    if let Some(value) = number(raw) {
        return Some(px(value));
    }
    crate::value::length(raw)
}

/// SVG 2 §13.7.2 `none | <url>`. Only a same-document fragment is a reference the model
/// can hold; another document's marker stays unresolved.
pub(super) fn marker_reference(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    let inner = raw
        .get(..4)
        .filter(|head| head.eq_ignore_ascii_case("url("))
        .and_then(|_| raw[4..].strip_suffix(')'))?
        .trim();
    let unquoted = ['"', '\'']
        .iter()
        .find_map(|quote| {
            inner
                .strip_prefix(*quote)
                .and_then(|rest| rest.strip_suffix(*quote))
        })
        .unwrap_or(inner);
    dui_core::source_model::element_reference_id(unquoted).map(|_| V::Keyword {
        value: unquoted.to_owned(),
    })
}

pub(super) fn user_radius(raw: &str) -> Option<V> {
    if raw.eq_ignore_ascii_case("auto") {
        return Some(auto());
    }
    user_length(raw)
}

/// CSS Inline 3 §4.2 with the SVG 1.1 names it replaces.
pub(super) fn baseline_metric(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let value = match lower.as_str() {
        "text-before-edge" => "text-top",
        "text-after-edge" => "text-bottom",
        other => other,
    };
    Some(V::Keyword {
        value: value.into(),
    })
}

/// SVG 2 §13.8: `normal | [ fill || stroke || markers ]`. Omitted parts follow the listed
/// ones in their normal order.
pub(super) fn paint_order(raw: &str) -> Option<V> {
    const NORMAL: [&str; 3] = ["fill", "stroke", "markers"];
    let lower = raw.to_ascii_lowercase();
    let mut order: Vec<&str> = Vec::new();
    if lower != "normal" {
        for word in lower.split_ascii_whitespace() {
            let part = NORMAL.into_iter().find(|part| *part == word)?;
            if order.contains(&part) {
                return None;
            }
            order.push(part);
        }
        if order.is_empty() {
            return None;
        }
    }
    for part in NORMAL {
        if !order.contains(&part) {
            order.push(part);
        }
    }
    Some(V::Keyword {
        value: order.join(" "),
    })
}
