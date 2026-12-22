//! SVG presentation attributes for the typed styles of a vector element.
//!
//! Every renderer that hands inline vector content to an SVG rasterizer needs the same
//! conversion from model values to attribute text. Keeping it here means the painters
//! cannot disagree about which styles they draw.

use dui_core::source_model::{self as sm, StyleProperty as P, StyleValue as V};

/// What one winning style means for an element of an inline vector drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum SvgStyle {
    /// Write this presentation attribute over any authored one.
    Attribute(&'static str, String),
    /// The value changes the drawing but the rasterizer has no equivalent.
    Unsupported(&'static str),
    /// The property has no effect on this vector element, or its value is the default.
    Inert,
}

/// The style that has to differ from its initial value before `property` shows anything.
pub fn activated_by(property: P) -> Option<P> {
    Some(match property {
        P::ColumnDividerWidth
        | P::ColumnDividerColor
        | P::ColumnDividerInsetCapStart
        | P::ColumnDividerInsetCapEnd
        | P::ColumnDividerInsetJunctionStart
        | P::ColumnDividerInsetJunctionEnd
        | P::ColumnDividerBreak
        | P::ColumnDividerVisibility
        | P::DividerOverlap => P::ColumnDividerStyle,
        P::RowDividerWidth
        | P::RowDividerColor
        | P::RowDividerInsetCapStart
        | P::RowDividerInsetCapEnd
        | P::RowDividerInsetJunctionStart
        | P::RowDividerInsetJunctionEnd
        | P::RowDividerBreak
        | P::RowDividerVisibility => P::RowDividerStyle,
        P::PerspectiveOriginX | P::PerspectiveOriginY => P::PerspectiveDistance,
        P::TextStrokeColor => P::TextStrokeWidth,
        P::TextFitMinimumSize | P::TextFitMaximumSize => P::TextFit,
        P::TextBoxEdge => P::TextBoxTrim,
        P::TextEmphasisColor | P::TextEmphasisPosition => P::TextEmphasisMark,
        P::InitialLetterSink => P::InitialLetterSize,
        P::FontSizeAdjustMetric => P::FontSizeAdjust,
        P::ElevationAmbientColor | P::ElevationSpotColor => P::Elevation,
        P::ContentTintMode => P::ContentTintColor,
        P::SurfaceMaterialTint => P::SurfaceMaterial,
        P::ScrollEdgeEffectLength => P::ScrollEdgeEffect,
        _ => return None,
    })
}

/// Styles that only vector drawings can show. On an ordinary box they are carried for
/// vector descendants and paint nothing themselves.
pub fn only_affects_vectors(property: P) -> bool {
    matches!(
        property,
        P::FillPaint
            | P::FillOpacity
            | P::StrokePaint
            | P::StrokeWidth
            | P::StrokeLineCap
            | P::StrokeLineJoin
            | P::StrokeMiterlimit
            | P::StrokeDashArray
            | P::StrokeDashOffset
            | P::StrokeOpacity
            | P::FillRule
            | P::ClipFillRule
            | P::GradientStopColor
            | P::GradientStopOpacity
            | P::TextAnchor
            | P::PaintOrder
            | P::EdgeRendering
            | P::StrokeScaling
            | P::DominantBaseline
            | P::AlignmentBaseline
            | P::MaskChannel
            | P::VectorColorInterpolation
            | P::FilterColorSpace
            | P::FilterFloodColor
            | P::FilterFloodOpacity
            | P::FilterLightingColor
            | P::ShapeX
            | P::ShapeY
            | P::ShapeCenterX
            | P::ShapeCenterY
            | P::ShapeRadius
            | P::ShapeRadiusX
            | P::ShapeRadiusY
    )
}

/// The attribute a style becomes on `tag`, or `None` when the property is not one of the
/// vector styles this conversion covers. `length_px` resolves a non-percentage length
/// against the element.
pub fn svg_style(
    tag: &str,
    property: P,
    value: &V,
    length_px: impl Fn(&sm::Length) -> Option<f64>,
) -> Option<SvgStyle> {
    use SvgStyle::{Attribute, Inert, Unsupported};
    let color = |name| match value {
        V::Color { value, .. } => Attribute(name, value.clone()),
        V::Keyword { value } if value == "none" => Attribute(name, value.clone()),
        _ => Unsupported("the vector color is unresolved"),
    };
    let number = |name| match value {
        V::Number { value } => Attribute(name, value.to_string()),
        _ => Unsupported("the vector number is unresolved"),
    };
    let one_length = |value: &sm::Length| {
        if value.unit == sm::LengthUnit::Percent {
            Some(format!("{}%", value.value))
        } else {
            length_px(value).map(|px| px.to_string())
        }
    };
    let length = |name| match value {
        V::Length { value, unit } => one_length(&sm::Length {
            value: *value,
            unit: *unit,
        })
        .map_or(Unsupported("the vector length is unresolved"), |text| {
            Attribute(name, text)
        }),
        V::Keyword { value } if value == "auto" => Attribute(name, value.clone()),
        _ => Unsupported("the vector length is unresolved"),
    };
    // Model keywords that differ from the SVG spelling are listed; others are the same.
    let keyword = |name, spelling: &[(&str, &str)]| match value {
        V::Keyword { value } => Attribute(
            name,
            spelling
                .iter()
                .find(|(model, _)| model == value)
                .map_or(value.as_str(), |(_, svg)| svg)
                .to_owned(),
        ),
        _ => Unsupported("the vector keyword is unresolved"),
    };
    let is_default = |default: &str| matches!(value, V::Keyword { value } if value == default);
    let on = |tags: &[&str], style: SvgStyle| if tags.contains(&tag) { style } else { Inert };
    const BASELINES: &[(&str, &str)] = &[
        ("text-top", "text-before-edge"),
        ("text-bottom", "text-after-edge"),
    ];
    Some(match property {
        P::Color => color("color"),
        P::FillPaint => color("fill"),
        P::StrokePaint => color("stroke"),
        P::Opacity => number("opacity"),
        P::FillOpacity => number("fill-opacity"),
        P::StrokeOpacity => number("stroke-opacity"),
        P::StrokeWidth => length("stroke-width"),
        P::StrokeDashOffset => length("stroke-dashoffset"),
        P::StrokeMiterlimit => number("stroke-miterlimit"),
        P::StrokeLineCap => keyword("stroke-linecap", &[]),
        P::StrokeLineJoin => keyword("stroke-linejoin", &[]),
        P::StrokeDashArray => {
            if let V::DashPattern { dashes } = value {
                dashes
                    .iter()
                    .map(one_length)
                    .collect::<Option<Vec<_>>>()
                    .map_or(Unsupported("the dash pattern is unresolved"), |dashes| {
                        Attribute("stroke-dasharray", dashes.join(" "))
                    })
            } else {
                keyword("stroke-dasharray", &[])
            }
        }
        P::FontSize => length("font-size"),
        P::FillRule => keyword("fill-rule", &[]),
        P::ClipFillRule => keyword("clip-rule", &[]),
        P::GradientStopColor => on(&["stop"], color("stop-color")),
        P::GradientStopOpacity => on(&["stop"], number("stop-opacity")),
        P::TextAnchor => keyword("text-anchor", &[]),
        P::PaintOrder => keyword("paint-order", &[]),
        P::EdgeRendering => keyword(
            "shape-rendering",
            &[
                ("speed", "optimizeSpeed"),
                ("crisp", "crispEdges"),
                ("precise", "geometricPrecision"),
            ],
        ),
        P::StrokeScaling if is_default("scaled") => Inert,
        P::StrokeScaling => Unsupported("the SVG rasterizer scales every stroke"),
        P::DominantBaseline => keyword("dominant-baseline", BASELINES),
        P::AlignmentBaseline => keyword("alignment-baseline", BASELINES),
        P::MaskChannel => on(&["mask"], keyword("mask-type", &[])),
        P::VectorColorInterpolation if is_default("linear-rgb") => {
            Unsupported("the SVG rasterizer interpolates gradients in sRGB only")
        }
        P::VectorColorInterpolation => Inert,
        P::FilterColorSpace => match value {
            V::Keyword { value } => Attribute(
                "color-interpolation-filters",
                if filters_in_linear_light(value) {
                    "linearRGB"
                } else {
                    "sRGB"
                }
                .into(),
            ),
            _ => Unsupported("the filter color space is unresolved"),
        },
        P::FilterFloodColor => on(&["feFlood", "feDropShadow"], color("flood-color")),
        P::FilterFloodOpacity => on(&["feFlood", "feDropShadow"], number("flood-opacity")),
        P::FilterLightingColor => on(
            &["feDiffuseLighting", "feSpecularLighting"],
            color("lighting-color"),
        ),
        P::ShapeX => on(&["rect", "image"], length("x")),
        P::ShapeY => on(&["rect", "image"], length("y")),
        P::ShapeCenterX => on(&["circle", "ellipse"], length("cx")),
        P::ShapeCenterY => on(&["circle", "ellipse"], length("cy")),
        P::ShapeRadius => on(&["circle"], length("r")),
        P::ShapeRadiusX => on(&["ellipse", "rect"], length("rx")),
        P::ShapeRadiusY => on(&["ellipse", "rect"], length("ry")),
        P::PathTrimStart if matches!(value, V::Number { value } if *value == 0.0) => Inert,
        P::PathTrimEnd if matches!(value, V::Number { value } if *value == 1.0) => Inert,
        P::PathTrimStart | P::PathTrimEnd => {
            Unsupported("the SVG rasterizer cannot trim an outline by length")
        }
        _ => return None,
    })
}

/// Whether filter primitives with this `filterColorSpace` work in linear light. Filter
/// Effects 1 lets a user agent choose for `auto`; Chrome draws it in sRGB (measured:
/// `feFuncR` with slope 0.4 on #808080 gives 51, as `srgb` does, not 83).
pub fn filters_in_linear_light(keyword: &str) -> bool {
    keyword == "linear-srgb"
}

/// The SVG spelling of an attribute that may use the JSX camel-case spelling. Attributes
/// whose SVG name is itself camel case, such as `viewBox`, are unchanged.
pub fn svg_attribute_name(name: &str) -> String {
    if name.contains(':') || !name.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return name.to_owned();
    }
    let mut kebab = String::with_capacity(name.len() + 2);
    for character in name.chars() {
        if character.is_ascii_uppercase() {
            kebab.push('-');
        }
        kebab.push(character.to_ascii_lowercase());
    }
    if HYPHENATED_ATTRIBUTES.contains(&kebab.as_str()) {
        kebab
    } else {
        name.to_owned()
    }
}

/// Hyphenated SVG attributes (SVG 2 attribute index and Filter Effects 1).
const HYPHENATED_ATTRIBUTES: &[&str] = &[
    "alignment-baseline",
    "baseline-shift",
    "clip-path",
    "clip-rule",
    "color-interpolation",
    "color-interpolation-filters",
    "dominant-baseline",
    "fill-opacity",
    "fill-rule",
    "flood-color",
    "flood-opacity",
    "font-family",
    "font-size",
    "font-size-adjust",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-weight",
    "image-rendering",
    "letter-spacing",
    "lighting-color",
    "marker-end",
    "marker-mid",
    "marker-start",
    "mask-type",
    "paint-order",
    "pointer-events",
    "shape-rendering",
    "stop-color",
    "stop-opacity",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "text-overflow",
    "text-rendering",
    "transform-origin",
    "unicode-bidi",
    "vector-effect",
    "white-space",
    "word-spacing",
    "writing-mode",
];

/// Whether `tag` names an SVG element the rasterizer draws or uses as a resource.
pub fn is_svg_content_tag(tag: &str) -> bool {
    matches!(
        tag,
        "svg"
            | "g"
            | "defs"
            | "symbol"
            | "switch"
            | "use"
            | "title"
            | "desc"
            | "circle"
            | "ellipse"
            | "line"
            | "path"
            | "polygon"
            | "polyline"
            | "rect"
            | "image"
            | "text"
            | "tspan"
            | "textPath"
            | "clipPath"
            | "mask"
            | "marker"
            | "pattern"
            | "linearGradient"
            | "radialGradient"
            | "stop"
            | "filter"
            | "feBlend"
            | "feColorMatrix"
            | "feComponentTransfer"
            | "feComposite"
            | "feConvolveMatrix"
            | "feDiffuseLighting"
            | "feDisplacementMap"
            | "feDistantLight"
            | "feDropShadow"
            | "feFlood"
            | "feFuncA"
            | "feFuncB"
            | "feFuncG"
            | "feFuncR"
            | "feGaussianBlur"
            | "feMerge"
            | "feMergeNode"
            | "feMorphology"
            | "feOffset"
            | "fePointLight"
            | "feSpecularLighting"
            | "feSpotLight"
            | "feTile"
            | "feTurbulence"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyword(value: &str) -> V {
        V::Keyword {
            value: value.into(),
        }
    }

    fn style(tag: &str, property: P, value: V) -> Option<SvgStyle> {
        svg_style(tag, property, &value, |length| {
            (length.unit == sm::LengthUnit::Px).then_some(length.value)
        })
    }

    #[test]
    fn filter_color_space_auto_is_drawn_in_srgb_as_chrome_does() {
        // Chrome: feFuncR slope 0.4 on #808080 gives red 51 for `auto` and `srgb`, 83 for
        // `linear-srgb`.
        for (space, text) in [
            ("auto", "sRGB"),
            ("srgb", "sRGB"),
            ("linear-srgb", "linearRGB"),
        ] {
            assert_eq!(
                style("feComponentTransfer", P::FilterColorSpace, keyword(space)),
                Some(SvgStyle::Attribute(
                    "color-interpolation-filters",
                    text.into()
                ))
            );
        }
    }

    #[test]
    fn typed_values_become_svg_attribute_text() {
        let px = |value| sm::Length {
            value,
            unit: sm::LengthUnit::Px,
        };
        for (tag, property, value, name, text) in [
            (
                "path",
                P::EdgeRendering,
                keyword("crisp"),
                "shape-rendering",
                "crispEdges",
            ),
            (
                "path",
                P::StrokeLineCap,
                keyword("round"),
                "stroke-linecap",
                "round",
            ),
            (
                "text",
                P::DominantBaseline,
                keyword("text-top"),
                "dominant-baseline",
                "text-before-edge",
            ),
            (
                "path",
                P::StrokeDashArray,
                V::DashPattern {
                    dashes: vec![px(4.0), px(1.5)],
                },
                "stroke-dasharray",
                "4 1.5",
            ),
            (
                "circle",
                P::ShapeRadius,
                V::Length {
                    value: 25.0,
                    unit: sm::LengthUnit::Percent,
                },
                "r",
                "25%",
            ),
        ] {
            assert_eq!(
                style(tag, property, value),
                Some(SvgStyle::Attribute(name, text.into()))
            );
        }
    }

    #[test]
    fn values_without_an_equivalent_are_reported_and_inapplicable_ones_are_inert() {
        assert!(matches!(
            style("path", P::StrokeScaling, keyword("fixed")),
            Some(SvgStyle::Unsupported(_))
        ));
        assert_eq!(
            style("path", P::StrokeScaling, keyword("scaled")),
            Some(SvgStyle::Inert)
        );
        // SVG 2 §8: `r` applies to circles and `x` does not move text.
        let ten = V::Length {
            value: 10.0,
            unit: sm::LengthUnit::Px,
        };
        assert_eq!(
            style("rect", P::ShapeRadius, ten.clone()),
            Some(SvgStyle::Inert)
        );
        assert_eq!(style("text", P::ShapeX, ten), Some(SvgStyle::Inert));
        assert_eq!(style("path", P::Display, keyword("block")), None);
    }

    #[test]
    fn jsx_names_convert_only_when_svg_hyphenates_them() {
        for (jsx, svg) in [
            ("strokeLinecap", "stroke-linecap"),
            ("dominantBaseline", "dominant-baseline"),
            ("stopColor", "stop-color"),
            ("viewBox", "viewBox"),
            ("clipPathUnits", "clipPathUnits"),
            ("markerWidth", "markerWidth"),
            ("xlink:href", "xlink:href"),
            ("fill", "fill"),
        ] {
            assert_eq!(svg_attribute_name(jsx), svg);
        }
    }
}
