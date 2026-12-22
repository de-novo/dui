//! CSS spellings of the simple model styles.
//!
//! The value space lives in `dui_core::source_model::SIMPLE_STYLES`. This table adds only
//! what is CSS-specific: the property name and, where the model names a concept by its
//! on-screen meaning, how CSS keywords convert.

use dui_core::source_model::{SimpleValue, StyleProperty as P, StyleValue as V};

/// How a CSS value becomes the model value of one simple style.
#[derive(Clone, Copy)]
pub enum CssInput {
    /// CSS keywords are the model keywords.
    Same,
    /// CSS keywords, in lower case, and the model keywords they mean.
    Keywords(&'static [(&'static str, &'static str)]),
    /// A grammar the value space alone does not describe.
    With(fn(&str) -> Option<V>),
}

#[derive(Clone, Copy)]
pub struct SimpleCss {
    pub css_property: &'static str,
    pub property: P,
    pub input: CssInput,
}

const fn row(css_property: &'static str, property: P, input: CssInput) -> SimpleCss {
    SimpleCss {
        css_property,
        property,
        input,
    }
}

pub const SIMPLE_CSS: &[SimpleCss] = &[
    row("fill-rule", P::FillRule, CssInput::Same),
    row("clip-rule", P::ClipFillRule, CssInput::Same),
    row("stop-color", P::GradientStopColor, CssInput::Same),
    row("stop-opacity", P::GradientStopOpacity, CssInput::Same),
    row("text-anchor", P::TextAnchor, CssInput::Same),
    row("paint-order", P::PaintOrder, CssInput::With(paint_order)),
    row(
        "shape-rendering",
        P::EdgeRendering,
        CssInput::Keywords(&[
            ("auto", "auto"),
            ("optimizespeed", "speed"),
            ("crispedges", "crisp"),
            ("geometricprecision", "precise"),
        ]),
    ),
    row(
        "vector-effect",
        P::StrokeScaling,
        CssInput::Keywords(&[("none", "scaled"), ("non-scaling-stroke", "fixed")]),
    ),
    row("-webkit-text-fill-color", P::TextFillColor, CssInput::Same),
    row(
        "-webkit-font-smoothing",
        P::GlyphSmoothing,
        CssInput::Keywords(&[
            ("auto", "auto"),
            ("none", "none"),
            ("antialiased", "grayscale"),
            ("subpixel-antialiased", "subpixel"),
        ]),
    ),
    row(
        "dominant-baseline",
        P::DominantBaseline,
        CssInput::With(baseline_metric),
    ),
    row(
        "alignment-baseline",
        P::AlignmentBaseline,
        CssInput::With(baseline_metric),
    ),
    row("mask-type", P::MaskChannel, CssInput::Same),
    row(
        "color-interpolation",
        P::VectorColorInterpolation,
        CssInput::Keywords(&[
            ("auto", "auto"),
            ("srgb", "srgb"),
            ("linearrgb", "linear-rgb"),
        ]),
    ),
    row(
        "color-interpolation-filters",
        P::FilterColorSpace,
        CssInput::Keywords(&[
            ("auto", "auto"),
            ("srgb", "srgb"),
            ("linearrgb", "linear-srgb"),
        ]),
    ),
    row("flood-color", P::FilterFloodColor, CssInput::Same),
    row("flood-opacity", P::FilterFloodOpacity, CssInput::Same),
    row("lighting-color", P::FilterLightingColor, CssInput::Same),
    row("x", P::ShapeX, CssInput::With(user_length)),
    row("y", P::ShapeY, CssInput::With(user_length)),
    row("cx", P::ShapeCenterX, CssInput::With(user_length)),
    row("cy", P::ShapeCenterY, CssInput::With(user_length)),
    row("r", P::ShapeRadius, CssInput::With(user_length)),
    row("rx", P::ShapeRadiusX, CssInput::With(user_radius)),
    row("ry", P::ShapeRadiusY, CssInput::With(user_radius)),
    row(
        "transform-box",
        P::TransformReferenceBox,
        CssInput::Keywords(&[
            ("content-box", "contentBox"),
            ("border-box", "borderBox"),
            ("fill-box", "fillBox"),
            ("stroke-box", "strokeBox"),
            ("view-box", "viewBox"),
        ]),
    ),
];

fn css(css_property: &str) -> Option<&'static SimpleCss> {
    SIMPLE_CSS
        .iter()
        .find(|row| row.css_property == css_property)
}

/// The model property a CSS longhand sets, when that property is a simple style.
pub fn property(css_property: &str) -> Option<P> {
    css(css_property).map(|row| row.property)
}

/// The CSS longhand that sets a simple style. Styles that only native platforms have
/// return `None`.
pub fn css_property(property: P) -> Option<&'static str> {
    SIMPLE_CSS
        .iter()
        .find(|row| row.property == property)
        .map(|row| row.css_property)
}

/// The typed value of a simple style declaration. Values outside the model's value space
/// stay unresolved with their text.
pub fn declaration(css_property: &str, raw: &str) -> Option<(P, V)> {
    let row = css(css_property)?;
    let raw = raw.trim();
    let value = if let Some(keyword) = crate::cascade::css_wide_keyword(raw) {
        V::Keyword {
            value: keyword.into(),
        }
    } else {
        typed(row, raw)
            .filter(|value| dui_core::source_model::accepts_style_value(row.property, value))
            .unwrap_or_else(|| V::Unresolved {
                text: raw.into(),
                reason: format!("Unsupported {css_property} value"),
                refinement: None,
            })
    };
    Some((row.property, value))
}

fn typed(row: &SimpleCss, raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    match row.input {
        CssInput::With(parse) => return parse(raw),
        CssInput::Keywords(keywords) => {
            if let Some((_, model)) = keywords.iter().find(|(css, _)| *css == lower) {
                return Some(V::Keyword {
                    value: (*model).into(),
                });
            }
        }
        CssInput::Same => {}
    }
    let shape = row.property.simple()?.value;
    let keywords = match shape {
        SimpleValue::Keywords(keywords)
        | SimpleValue::Color(keywords)
        | SimpleValue::Number { keywords, .. }
        | SimpleValue::Length { keywords, .. } => keywords,
    };
    if matches!(row.input, CssInput::Same) && keywords.contains(&lower.as_str()) {
        return Some(V::Keyword { value: lower });
    }
    match shape {
        SimpleValue::Keywords(_) => None,
        SimpleValue::Color(_) => crate::value::color(raw),
        // `<number> | <percentage>` clamped to the unit interval is one CSS grammar,
        // shared by every opacity-like property (CSS Color 4 §3.3).
        SimpleValue::Number { min, max, .. } if min == 0.0 && max == 1.0 => {
            Some(crate::paint::paint_opacity_value(raw))
        }
        SimpleValue::Number { .. } => number(raw).map(|value| V::Number { value }),
        SimpleValue::Length { .. } => crate::value::length(raw),
    }
}

fn number(raw: &str) -> Option<f64> {
    raw.parse().ok().or_else(|| {
        match crate::evaluation::calc_value(raw, &std::collections::BTreeMap::new()) {
            Some(crate::evaluation::CalcValue::Number(value)) => Some(value),
            _ => None,
        }
    })
}

/// A plain number in a vector geometry value counts user units, which are CSS px (SVG 2
/// §8.9). Engines accept it in style sheets as well as in presentation attributes.
fn user_length(raw: &str) -> Option<V> {
    if let Some(value) = number(raw) {
        return Some(V::Length {
            value,
            unit: dui_core::source_model::LengthUnit::Px,
        });
    }
    crate::value::length(raw)
}

fn user_radius(raw: &str) -> Option<V> {
    if raw.eq_ignore_ascii_case("auto") {
        return Some(V::Keyword {
            value: "auto".into(),
        });
    }
    user_length(raw)
}

/// CSS Inline 3 §4.2 with the SVG 1.1 names it replaces.
fn baseline_metric(raw: &str) -> Option<V> {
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
fn paint_order(raw: &str) -> Option<V> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn keyword(value: &str) -> V {
        V::Keyword {
            value: value.into(),
        }
    }

    fn value(css: &str, raw: &str) -> V {
        crate::cascade::typed_value(css, raw)
    }

    #[test]
    fn every_row_names_a_simple_style_once() {
        for row in SIMPLE_CSS {
            assert!(row.property.simple().is_some(), "{}", row.css_property);
            assert_eq!(property(row.css_property), Some(row.property));
            assert_eq!(css_property(row.property), Some(row.css_property));
        }
    }

    #[test]
    fn spec_facts_agree_with_the_model_table() {
        for row in SIMPLE_CSS {
            let Some(facts) = crate::property_values::facts(row.css_property) else {
                continue;
            };
            let style = row.property.simple().unwrap();
            assert_eq!(
                facts.inherited == "yes",
                style.inherited,
                "{}",
                row.css_property
            );
            assert!(
                !matches!(
                    value(row.css_property, &facts.initial),
                    V::Unresolved { .. }
                ),
                "{} initial {}",
                row.css_property,
                facts.initial
            );
        }
    }

    #[test]
    fn css_keywords_convert_to_on_screen_meanings() {
        assert_eq!(value("shape-rendering", "crispEdges"), keyword("crisp"));
        assert_eq!(value("vector-effect", "none"), keyword("scaled"));
        assert_eq!(
            value("vector-effect", "non-scaling-stroke"),
            keyword("fixed")
        );
        assert_eq!(
            value("-webkit-font-smoothing", "antialiased"),
            keyword("grayscale")
        );
        // The model word is not CSS syntax.
        assert!(matches!(
            value("-webkit-font-smoothing", "grayscale"),
            V::Unresolved { .. }
        ));
        assert_eq!(value("fill-rule", "EvenOdd"), keyword("evenodd"));
        assert_eq!(value("fill-rule", "inherit"), keyword("inherit"));
        assert!(matches!(
            value("fill-rule", "var(--rule)"),
            V::Unresolved { .. }
        ));
    }

    #[test]
    fn paint_order_is_completed_to_the_full_order() {
        for (raw, full) in [
            ("normal", "fill stroke markers"),
            ("stroke", "stroke fill markers"),
            ("markers stroke", "markers stroke fill"),
        ] {
            assert_eq!(value("paint-order", raw), keyword(full));
        }
        for raw in ["stroke stroke", "normal stroke", "outline"] {
            assert!(matches!(value("paint-order", raw), V::Unresolved { .. }));
        }
    }

    #[test]
    fn vector_geometry_accepts_user_units() {
        assert_eq!(
            value("cx", "12"),
            V::Length {
                value: 12.0,
                unit: dui_core::source_model::LengthUnit::Px
            }
        );
        assert_eq!(value("rx", "auto"), keyword("auto"));
        assert!(matches!(value("r", "-1px"), V::Unresolved { .. }));
        assert_eq!(value("x", "3"), value("x", "3px"));
    }

    #[test]
    fn colors_and_opacities_use_the_shared_grammars() {
        assert_eq!(
            value("-webkit-text-fill-color", "transparent"),
            V::Color {
                value: "#00000000".into(),
                css: None
            }
        );
        assert_eq!(value("stop-color", "currentColor"), keyword("currentcolor"));
        assert_eq!(value("stop-opacity", "40%"), V::Number { value: 0.4 });
        assert_eq!(value("stop-opacity", "3"), V::Number { value: 1.0 });
    }
}
