//! Text decoration longhands.

use super::keyword::keyword_value;
use super::text_indent::length_or_calc;
use crate::css_text::css_wide_keyword;
use crate::value::color;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

pub(super) fn decoration_unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn font_metric_decoration_unresolved(raw: &str, keyword: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: Some(Box::new(V::Keyword {
            value: keyword.into(),
        })),
    }
}

pub(super) fn text_decoration_line_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(parts) = crate::value::css_components(raw.trim()) else {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    };
    if parts.len() == 1 {
        let lower = parts[0].to_ascii_lowercase();
        if lower == "none" {
            return V::Keyword { value: lower };
        }
        if matches!(lower.as_str(), "spelling-error" | "grammar-error") {
            return decoration_unresolved(
                raw,
                "text-decoration-line spelling-error and grammar-error have user-agent-defined appearance and are not representable",
            );
        }
    }
    const ORDER: [&str; 3] = ["underline", "overline", "line-through"];
    let mut seen = [false; 3];
    let mut blink = false;
    let mut invalid = parts.is_empty();
    for part in parts {
        let lower = part.to_ascii_lowercase();
        if lower == "blink" {
            if blink {
                invalid = true;
            }
            blink = true;
        } else if let Some(index) = ORDER.iter().position(|keyword| *keyword == lower) {
            if seen[index] {
                invalid = true;
            }
            seen[index] = true;
        } else {
            invalid = true;
        }
    }
    if invalid {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    }
    if blink {
        return decoration_unresolved(
            raw,
            "text-decoration-line blink is deprecated and has no representable decoration semantic",
        );
    }
    if !seen.iter().any(|seen| *seen) {
        return decoration_unresolved(raw, "Unsupported text-decoration-line value");
    }
    V::Keyword {
        value: ORDER
            .iter()
            .zip(seen)
            .filter(|(_, seen)| *seen)
            .map(|(keyword, _)| *keyword)
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub(super) fn text_decoration_color_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    if raw.trim().eq_ignore_ascii_case("currentcolor") {
        return V::Keyword {
            value: "currentcolor".into(),
        };
    }
    if let Some(keyword) = crate::value::system_color_keyword(raw) {
        return V::Keyword { value: keyword };
    }
    color(raw)
        .unwrap_or_else(|| decoration_unresolved(raw, "Unsupported text-decoration-color value"))
}

pub(super) fn text_decoration_thickness_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "auto" {
        return font_metric_decoration_unresolved(
            raw,
            "auto",
            "text-decoration-thickness auto requires user-agent or font metrics to choose a thickness",
        );
    }
    if lower == "from-font" {
        return font_metric_decoration_unresolved(
            raw,
            "from-font",
            "text-decoration-thickness from-font requires first-available-font underline metrics",
        );
    }
    if lower == "hairline" {
        return decoration_unresolved(
            raw,
            "text-decoration-thickness hairline requires the user-agent device-pixel line width",
        );
    }
    if let Some(px) = crate::value::border_width_keyword_px(&lower) {
        return V::Length {
            value: px,
            unit: m::LengthUnit::Px,
        };
    }
    length_or_calc(raw).unwrap_or_else(|| {
        decoration_unresolved(raw, "Unsupported text-decoration-thickness value")
    })
}

pub(super) fn text_underline_offset_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    if raw.trim().eq_ignore_ascii_case("auto") {
        return V::Keyword {
            value: "auto".into(),
        };
    }
    length_or_calc(raw)
        .unwrap_or_else(|| decoration_unresolved(raw, "Unsupported text-underline-offset value"))
}

pub(super) fn text_underline_position_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let Some(parts) = crate::value::css_components(raw.trim()) else {
        return decoration_unresolved(raw, "Unsupported text-underline-position value");
    };
    let mut base: Option<&str> = None;
    let mut side: Option<&str> = None;
    let mut invalid = parts.is_empty() || parts.len() > 2;
    for part in &parts {
        let lower = part.to_ascii_lowercase();
        if lower == "auto" {
            invalid = true;
        } else if matches!(lower.as_str(), "from-font" | "under") {
            if base
                .replace(if lower == "from-font" {
                    "from-font"
                } else {
                    "under"
                })
                .is_some()
            {
                invalid = true;
            }
        } else if matches!(lower.as_str(), "left" | "right") {
            if side
                .replace(if lower == "left" { "left" } else { "right" })
                .is_some()
            {
                invalid = true;
            }
        } else {
            invalid = true;
        }
    }
    if parts.len() == 1 && parts[0].eq_ignore_ascii_case("auto") {
        return V::Keyword {
            value: "auto".into(),
        };
    }
    if invalid || (base.is_none() && side.is_none()) {
        return decoration_unresolved(raw, "Unsupported text-underline-position value");
    }
    V::Keyword {
        value: [base, side]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "text-decoration-line" => (P::TextDecorationLine, Some(text_decoration_line_value(raw))),
        "text-decoration-color" => (
            P::TextDecorationColor,
            Some(text_decoration_color_value(raw)),
        ),
        "text-decoration-style" => (
            P::TextDecorationStyle,
            Some(
                keyword_value(
                    raw,
                    &[
                        ("solid", "solid"),
                        ("double", "double"),
                        ("dotted", "dotted"),
                        ("dashed", "dashed"),
                        ("wavy", "wavy"),
                    ],
                )
                .unwrap_or_else(|| {
                    decoration_unresolved(raw, "Unsupported text-decoration-style value")
                }),
            ),
        ),
        "text-decoration-thickness" => (
            P::TextDecorationThickness,
            Some(text_decoration_thickness_value(raw)),
        ),
        "text-underline-offset" => (
            P::TextUnderlineOffset,
            Some(text_underline_offset_value(raw)),
        ),
        "text-underline-position" => (
            P::TextUnderlinePosition,
            Some(text_underline_position_value(raw)),
        ),
        "text-decoration-skip-ink" => (
            P::TextDecorationSkipInk,
            Some(
                keyword_value(raw, &[("auto", "auto"), ("none", "none"), ("all", "all")])
                    .unwrap_or_else(|| {
                        decoration_unresolved(raw, "Unsupported text-decoration-skip-ink value")
                    }),
            ),
        ),
        _ => return None,
    })
}
