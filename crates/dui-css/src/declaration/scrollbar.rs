//! `scrollbar-gutter` and `scrollbar-color`.

use super::grid::split_track_list;
use super::keyword::keyword_value;
use crate::css_text::css_wide_keyword;
use crate::value::color;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

/// CSS Overflow 3 §5.2. `stable` and `both-edges` are a set in either source order;
/// the model keeps one canonical keyword serialization.
pub(super) fn scrollbar_gutter_value(raw: &str) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword {
            value: keyword.to_owned(),
        });
    }
    let parts = split_track_list(raw)
        .into_iter()
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    let value = match parts.as_slice() {
        [one] if one == "auto" => "auto",
        [one] if one == "stable" => "stable",
        [first, second]
            if (first == "stable" && second == "both-edges")
                || (first == "both-edges" && second == "stable") =>
        {
            "stable both-edges"
        }
        _ => return None,
    };
    Some(V::Keyword {
        value: value.into(),
    })
}

/// CSS Scrollbars 1 §2: two colors, thumb first and track second. Functional
/// color notation is tokenized with its parentheses intact before each color is
/// converted by the shared color parser.
pub(super) fn scrollbar_color_value(raw: &str) -> Option<V> {
    if let Some(keyword) = css_wide_keyword(raw) {
        return Some(V::Keyword {
            value: keyword.to_owned(),
        });
    }
    if raw.trim().eq_ignore_ascii_case("auto") {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    let parts = split_track_list(raw);
    let [thumb, track] = parts.as_slice() else {
        return None;
    };
    let thumb_value = color(thumb)?;
    let track_value = color(track)?;
    let (
        V::Color {
            value: thumb,
            css: thumb_css,
        },
        V::Color {
            value: track,
            css: track_css,
        },
    ) = (thumb_value, track_value)
    else {
        return None;
    };
    Some(V::ScrollbarColor {
        thumb,
        thumb_css,
        track,
        track_css,
    })
}

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "scrollbar-width" => (
            P::ScrollbarWidth,
            keyword_value(raw, &[("auto", "auto"), ("thin", "thin"), ("none", "none")]),
        ),
        "scrollbar-color" => (P::ScrollbarColor, scrollbar_color_value(raw)),
        "scrollbar-gutter" => (P::ScrollbarGutter, scrollbar_gutter_value(raw)),
        _ => return None,
    })
}
