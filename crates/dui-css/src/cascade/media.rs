//! Media conditions of `@media` rules.

use super::length::IntoLength;
use dui_core::source_model as m;

/// Media facts for one `@media` prelude or `media` attribute value. Unsupported query
/// syntax stays listed in `unsupported`, so it can never be proven false.
pub fn media_condition(query: &str) -> m::BuiltCssMediaCondition {
    let compact = query.trim();
    let mut out = m::BuiltCssMediaCondition {
        query: compact.into(),
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: None,
        color_scheme: None,
        hover: None,
        pointer: None,
        prefers_reduced_motion: None,
        prefers_contrast: None,
        forced_colors: None,
        boolean_features: vec![],
        unsupported: vec![],
    };
    let lower = compact.to_ascii_lowercase();
    if lower.contains(',') || lower.contains(" or ") || lower.starts_with("not ") {
        out.unsupported.push(format!("media-logic:{compact}"));
        return out;
    }
    for feature in lower.split(" and ").map(str::trim) {
        let feature = feature.strip_prefix("screen").unwrap_or(feature).trim();
        if feature.is_empty() || feature == "only" {
            continue;
        }
        let inner = feature
            .strip_prefix('(')
            .and_then(|f| f.strip_suffix(')'))
            .unwrap_or(feature)
            .trim();
        if matches!(
            inner,
            "width"
                | "height"
                | "hover"
                | "pointer"
                | "prefers-reduced-motion"
                | "prefers-contrast"
                | "forced-colors"
                | "prefers-color-scheme"
        ) {
            out.boolean_features.push(inner.to_owned());
            continue;
        }
        if let Some((name, value)) = inner.split_once(':') {
            let name = name.trim();
            let value = value.trim();
            if matches!(
                name,
                "min-width" | "max-width" | "width" | "min-height" | "max-height" | "height"
            ) {
                if let Some(m::Length { value, unit }) = crate::value::length(value).into_length() {
                    let length = Some(m::Length { value, unit });
                    match name {
                        "min-width" => out.min_width = length,
                        "max-width" => out.max_width = length,
                        "width" => {
                            out.min_width = length.clone();
                            out.max_width = length;
                        }
                        "min-height" => out.min_height = length,
                        "max-height" => out.max_height = length,
                        _ => {
                            out.min_height = length.clone();
                            out.max_height = length;
                        }
                    }
                } else {
                    out.unsupported.push(format!("media-feature:{inner}"));
                }
            } else if name == "prefers-color-scheme" {
                let selected = match value {
                    "light" => Some(m::ColorScheme::Light),
                    "dark" => Some(m::ColorScheme::Dark),
                    _ => None,
                };
                if selected.is_none()
                    || (out.color_scheme.is_some() && out.color_scheme != selected)
                {
                    // Conflicting conjuncts cannot be reduced to the last one.
                    out.unsupported.push(format!("media-feature:{inner}"));
                } else {
                    out.color_scheme = selected;
                }
            } else if name == "hover" {
                match value {
                    "none" => out.hover = Some(m::MediaHover::None),
                    "hover" => out.hover = Some(m::MediaHover::Hover),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "pointer" {
                match value {
                    "none" => out.pointer = Some(m::MediaPointer::None),
                    "coarse" => out.pointer = Some(m::MediaPointer::Coarse),
                    "fine" => out.pointer = Some(m::MediaPointer::Fine),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "forced-colors" {
                match m::MediaForcedColors::from_keyword(value) {
                    Some(choice) if out.forced_colors.is_none_or(|prior| prior == choice) => {
                        out.forced_colors = Some(choice);
                    }
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "prefers-contrast" {
                match m::MediaContrast::from_keyword(value) {
                    Some(choice) if out.prefers_contrast.is_none_or(|prior| prior == choice) => {
                        out.prefers_contrast = Some(choice);
                    }
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else if name == "prefers-reduced-motion" {
                match value {
                    "no-preference" => {
                        out.prefers_reduced_motion = Some(m::MediaReducedMotion::NoPreference)
                    }
                    "reduce" => out.prefers_reduced_motion = Some(m::MediaReducedMotion::Reduce),
                    _ => out.unsupported.push(format!("media-feature:{inner}")),
                }
            } else {
                out.unsupported.push(format!("media-feature:{inner}"));
            }
        } else if let Some((feature, range)) = inner
            .strip_prefix("width")
            .map(|range| ("width", range))
            .or_else(|| inner.strip_prefix("height").map(|range| ("height", range)))
        {
            let range = range.trim_start();
            let parsed = [">=", "<=", ">", "<", "="].into_iter().find_map(|op| {
                range.strip_prefix(op).and_then(|raw| {
                    crate::value::length(raw.trim())
                        .into_length()
                        .map(|l| (op, l))
                })
            });
            if let Some((op, length)) = parsed {
                let (min, max) = if feature == "width" {
                    (&mut out.min_width, &mut out.max_width)
                } else {
                    (&mut out.min_height, &mut out.max_height)
                };
                match op {
                    ">=" => *min = Some(length),
                    "<=" => *max = Some(length),
                    ">" => {
                        *min = Some(m::Length {
                            value: length.value.next_up(),
                            unit: length.unit,
                        })
                    }
                    "<" => {
                        *max = Some(m::Length {
                            value: length.value.next_down(),
                            unit: length.unit,
                        })
                    }
                    _ => {
                        *min = Some(m::Length {
                            value: length.value,
                            unit: length.unit,
                        });
                        *max = Some(length);
                    }
                }
            } else {
                out.unsupported.push(format!("media-feature:{inner}"));
            }
        } else {
            out.unsupported.push(format!("media-feature:{inner}"));
        }
    }
    out.boolean_features.sort();
    out.boolean_features.dedup();
    out
}
