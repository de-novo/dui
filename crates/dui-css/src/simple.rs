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
    /// The model keywords, or words of these groups in any order, at most one from each. The
    /// model value lists them in group order.
    Set(&'static [&'static [&'static str]]),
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
        "d",
        P::PathData,
        CssInput::With(crate::motion::path_property),
    ),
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
        "marker-start",
        P::PathMarkerStart,
        CssInput::With(marker_reference),
    ),
    row(
        "marker-mid",
        P::PathMarkerMid,
        CssInput::With(marker_reference),
    ),
    row(
        "marker-end",
        P::PathMarkerEnd,
        CssInput::With(marker_reference),
    ),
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
    row(
        "box-decoration-break",
        P::BoxDecorationBreak,
        CssInput::Same,
    ),
    row(
        "corner-top-left-shape",
        P::CornerTopLeftShape,
        CssInput::With(corner_shape),
    ),
    row(
        "corner-top-right-shape",
        P::CornerTopRightShape,
        CssInput::With(corner_shape),
    ),
    row(
        "corner-bottom-right-shape",
        P::CornerBottomRightShape,
        CssInput::With(corner_shape),
    ),
    row(
        "corner-bottom-left-shape",
        P::CornerBottomLeftShape,
        CssInput::With(corner_shape),
    ),
    row(
        "column-rule-width",
        P::ColumnDividerWidth,
        CssInput::With(line_width),
    ),
    row(
        "row-rule-width",
        P::RowDividerWidth,
        CssInput::With(line_width),
    ),
    row("column-rule-style", P::ColumnDividerStyle, CssInput::Same),
    row("row-rule-style", P::RowDividerStyle, CssInput::Same),
    row("column-rule-color", P::ColumnDividerColor, CssInput::Same),
    row("row-rule-color", P::RowDividerColor, CssInput::Same),
    row(
        "column-rule-inset-cap-start",
        P::ColumnDividerInsetCapStart,
        CssInput::Same,
    ),
    row(
        "column-rule-inset-cap-end",
        P::ColumnDividerInsetCapEnd,
        CssInput::Same,
    ),
    row(
        "column-rule-inset-junction-start",
        P::ColumnDividerInsetJunctionStart,
        CssInput::Same,
    ),
    row(
        "column-rule-inset-junction-end",
        P::ColumnDividerInsetJunctionEnd,
        CssInput::Same,
    ),
    row(
        "row-rule-inset-cap-start",
        P::RowDividerInsetCapStart,
        CssInput::Same,
    ),
    row(
        "row-rule-inset-cap-end",
        P::RowDividerInsetCapEnd,
        CssInput::Same,
    ),
    row(
        "row-rule-inset-junction-start",
        P::RowDividerInsetJunctionStart,
        CssInput::Same,
    ),
    row(
        "row-rule-inset-junction-end",
        P::RowDividerInsetJunctionEnd,
        CssInput::Same,
    ),
    row("column-rule-break", P::ColumnDividerBreak, CssInput::Same),
    row("row-rule-break", P::RowDividerBreak, CssInput::Same),
    row(
        "column-rule-visibility-items",
        P::ColumnDividerVisibility,
        CssInput::Same,
    ),
    row(
        "row-rule-visibility-items",
        P::RowDividerVisibility,
        CssInput::Same,
    ),
    row("rule-overlap", P::DividerOverlap, CssInput::Same),
    row("empty-cells", P::EmptyCells, CssInput::Same),
    row("resize", P::ResizeHandle, CssInput::Same),
    row("perspective", P::PerspectiveDistance, CssInput::Same),
    row("offset-distance", P::OffsetDistance, CssInput::Same),
    row(
        "transform-style",
        P::TransformDepthMode,
        CssInput::Keywords(&[("flat", "flat"), ("preserve-3d", "shared")]),
    ),
    row("backface-visibility", P::BackFaceVisibility, CssInput::Same),
    row(
        "text-orientation",
        P::VerticalGlyphOrientation,
        CssInput::Same,
    ),
    row(
        "text-combine-upright",
        P::CombinedUprightText,
        CssInput::With(combine_upright),
    ),
    row("unicode-bidi", P::BidiMode, CssInput::Same),
    // CSS Writing Modes 4 §3.1.1: the SVG 1.1 keywords compute to the CSS ones.
    row(
        "writing-mode",
        P::WritingMode,
        CssInput::Keywords(&[
            ("horizontal-tb", "horizontal-tb"),
            ("vertical-rl", "vertical-rl"),
            ("vertical-lr", "vertical-lr"),
            ("sideways-rl", "sideways-rl"),
            ("sideways-lr", "sideways-lr"),
            ("lr", "horizontal-tb"),
            ("lr-tb", "horizontal-tb"),
            ("rl", "horizontal-tb"),
            ("rl-tb", "horizontal-tb"),
            ("tb", "vertical-rl"),
            ("tb-rl", "vertical-rl"),
        ]),
    ),
    row(
        "hanging-punctuation",
        P::HangingPunctuation,
        CssInput::Set(&[&["first"], &["force-end", "allow-end"], &["last"]]),
    ),
    row("line-snap", P::LineGridSnap, CssInput::Same),
    row("wrap-inside", P::AvoidLineBreakInside, CssInput::Same),
    row(
        "ruby-position",
        P::RubyPosition,
        CssInput::Set(&[&["alternate"], &["over", "under"]]),
    ),
    row("ruby-align", P::RubyAlign, CssInput::Same),
    row(
        "ruby-overhang",
        P::RubyOverhang,
        CssInput::Keywords(&[("auto", "auto"), ("spaces", "spaces"), ("none", "none")]),
    ),
    row("break-before", P::BreakBefore, CssInput::Same),
    row("break-after", P::BreakAfter, CssInput::Same),
    row("column-height", P::ColumnHeight, CssInput::Same),
    row("column-wrap", P::ColumnWrap, CssInput::Same),
    row("flex-line-count", P::BalancedLineCount, CssInput::Same),
    row("contain", P::Containment, CssInput::With(containment)),
    row(
        "contain-intrinsic-width",
        P::ContainedIntrinsicWidth,
        CssInput::With(contained_size),
    ),
    row(
        "contain-intrinsic-height",
        P::ContainedIntrinsicHeight,
        CssInput::With(contained_size),
    ),
    row("content-visibility", P::ContentVisibility, CssInput::Same),
    row("frame-sizing", P::EmbeddedContentSizing, CssInput::Same),
    row("margin-trim", P::MarginTrim, CssInput::With(margin_trim)),
    row("shape-margin", P::WrapShapeMargin, CssInput::Same),
    row(
        "shape-image-threshold",
        P::WrapShapeImageThreshold,
        CssInput::Same,
    ),
    row(
        "position-visibility",
        P::PlacementVisibility,
        CssInput::Set(&[&["anchor-valid"], &["anchor-visible"], &["no-overflow"]]),
    ),
    row("will-change", P::WillChange, CssInput::With(will_change)),
    row("anchor-name", P::AnchorName, CssInput::Same),
    row("anchor-scope", P::AnchorScope, CssInput::Same),
    row("position-anchor", P::PlacementAnchor, CssInput::Same),
    row(
        "position-area",
        P::PlacementArea,
        CssInput::With(placement_area),
    ),
    row(
        "position-try-fallbacks",
        P::PlacementFallbacks,
        CssInput::With(placement_fallbacks),
    ),
    row(
        "position-try-order",
        P::PlacementFallbackOrder,
        CssInput::Same,
    ),
    row("overlay", P::TopLayer, CssInput::Same),
    row(
        "scroll-initial-target",
        P::InitialScrollTarget,
        CssInput::Same,
    ),
    row(
        "scroll-snap-type",
        P::ScrollSnapType,
        CssInput::With(snap_type),
    ),
    row(
        "scroll-snap-align",
        P::ScrollSnapAlign,
        CssInput::With(snap_align),
    ),
    row("scroll-padding-top", P::ScrollPaddingTop, CssInput::Same),
    row(
        "scroll-padding-right",
        P::ScrollPaddingRight,
        CssInput::Same,
    ),
    row(
        "scroll-padding-bottom",
        P::ScrollPaddingBottom,
        CssInput::Same,
    ),
    row("scroll-padding-left", P::ScrollPaddingLeft, CssInput::Same),
    row("scroll-margin-top", P::ScrollMarginTop, CssInput::Same),
    row("scroll-margin-right", P::ScrollMarginRight, CssInput::Same),
    row(
        "scroll-margin-bottom",
        P::ScrollMarginBottom,
        CssInput::Same,
    ),
    row("scroll-margin-left", P::ScrollMarginLeft, CssInput::Same),
    row("scroll-marker-group", P::ScrollMarkerGroup, CssInput::Same),
    row("scroll-target-group", P::ScrollMarkers, CssInput::Same),
    row("fit-tolerance", P::MasonryTolerance, CssInput::Same),
    row(
        "mix-blend-mode",
        P::BlendMode,
        CssInput::Keywords(&[
            ("normal", "normal"),
            ("multiply", "multiply"),
            ("screen", "screen"),
            ("overlay", "overlay"),
            ("darken", "darken"),
            ("lighten", "lighten"),
            ("color-dodge", "color-dodge"),
            ("color-burn", "color-burn"),
            ("hard-light", "hard-light"),
            ("soft-light", "soft-light"),
            ("difference", "difference"),
            ("exclusion", "exclusion"),
            ("hue", "hue"),
            ("saturation", "saturation"),
            ("color", "color"),
            ("luminosity", "luminosity"),
            ("plus-lighter", "plus-lighter"),
        ]),
    ),
    row("image-rendering", P::ImageSampling, CssInput::Same),
    row(
        "image-orientation",
        P::ImageOrientation,
        CssInput::With(image_orientation),
    ),
    row("dynamic-range-limit", P::DynamicRangeLimit, CssInput::Same),
    row(
        "forced-color-adjust",
        P::SystemColorOverride,
        CssInput::Same,
    ),
    row("accent-color", P::AccentColor, CssInput::Same),
    row("caret-color", P::CaretColor, CssInput::Same),
    row("caret-shape", P::CaretShape, CssInput::Same),
    row(
        "-webkit-text-stroke-width",
        P::TextStrokeWidth,
        CssInput::With(line_width),
    ),
    row(
        "-webkit-text-stroke-color",
        P::TextStrokeColor,
        CssInput::Same,
    ),
    row("-webkit-text-security", P::TextMask, CssInput::Same),
    row("hyphens", P::Hyphenation, CssInput::Same),
    row(
        "hyphenate-character",
        P::HyphenationCharacter,
        CssInput::Same,
    ),
    row(
        "hyphenate-limit-chars",
        P::HyphenationLimits,
        CssInput::Same,
    ),
    row("line-break", P::LineBreakStrictness, CssInput::Same),
    row("-webkit-locale", P::ContentLanguage, CssInput::Same),
    row(
        "font-synthesis-weight",
        P::FontSynthesisWeight,
        CssInput::Same,
    ),
    row(
        "font-synthesis-style",
        P::FontSynthesisStyle,
        CssInput::Same,
    ),
    row(
        "font-synthesis-small-caps",
        P::FontSynthesisSmallCaps,
        CssInput::Same,
    ),
    row(
        "font-synthesis-position",
        P::FontSynthesisPosition,
        CssInput::Same,
    ),
    row("font-palette", P::FontPalette, CssInput::Same),
    row(
        "text-size-adjust",
        P::TextSizeAdjust,
        CssInput::With(size_adjust),
    ),
    row("text-align-last", P::TextAlignLast, CssInput::Same),
    row("text-justify", P::TextJustify, CssInput::With(text_justify)),
    row(
        "text-box-trim",
        P::TextBoxTrim,
        CssInput::Keywords(&[
            ("none", "none"),
            ("trim-start", "start"),
            ("trim-end", "end"),
            ("trim-both", "both"),
        ]),
    ),
    row(
        "text-box-edge",
        P::TextBoxEdge,
        CssInput::With(text_box_edge),
    ),
    row(
        "text-emphasis-style",
        P::TextEmphasisMark,
        CssInput::With(emphasis_mark),
    ),
    row("text-emphasis-color", P::TextEmphasisColor, CssInput::Same),
    row(
        "text-emphasis-position",
        P::TextEmphasisPosition,
        CssInput::With(emphasis_position),
    ),
    row(
        "text-autospace",
        P::TextAutospace,
        CssInput::Set(&[
            &["ideograph-alpha"],
            &["ideograph-numeric"],
            &["punctuation"],
            &["insert", "replace"],
        ]),
    ),
    row(
        "text-spacing-trim",
        P::TextSpacingTrim,
        CssInput::Set(&[
            &["trim-start", "space-start", "space-first"],
            &["trim-adjacent", "space-adjacent"],
            &["trim-end", "space-end", "allow-end"],
        ]),
    ),
    row("baseline-source", P::BaselineSource, CssInput::Same),
    row("orphans", P::MinimumLinesBeforeBreak, CssInput::Same),
    row("widows", P::MinimumLinesAfterBreak, CssInput::Same),
    row("math-style", P::MathStyle, CssInput::Same),
    row("math-shift", P::MathShift, CssInput::Same),
];

/// CSS longhands that set more than one simple style. No single winner value covers one of
/// these properties, so expansion splits the proven winner after the cascade.
pub const SPLIT_CSS: &[(&str, P)] = &[
    ("overflow-clip-margin", P::OverflowClipBox),
    ("overflow-clip-margin", P::OverflowClipMargin),
    ("perspective-origin", P::PerspectiveOriginX),
    ("perspective-origin", P::PerspectiveOriginY),
    ("text-decoration-inset", P::TextDecorationInsetStart),
    ("text-decoration-inset", P::TextDecorationInsetEnd),
    ("initial-letter", P::InitialLetterSize),
    ("initial-letter", P::InitialLetterSink),
    ("font-size-adjust", P::FontSizeAdjust),
    ("font-size-adjust", P::FontSizeAdjustMetric),
    ("text-fit", P::TextFit),
    ("text-fit", P::TextFitMinimumSize),
    ("text-fit", P::TextFitMaximumSize),
];

/// CSS Sizing 4 §6.2 logical spellings that take the value of a physical row. Expansion
/// maps them to the physical axis of the element's proven writing mode; the row named
/// here is the horizontal-tb one.
const LOGICAL_ROWS: [(&str, &str); 2] = [
    ("contain-intrinsic-inline-size", "contain-intrinsic-width"),
    ("contain-intrinsic-block-size", "contain-intrinsic-height"),
];

fn css(css_property: &str) -> Option<&'static SimpleCss> {
    let css_property = LOGICAL_ROWS
        .iter()
        .find(|(logical, _)| *logical == css_property)
        .map_or(css_property, |(_, physical)| *physical);
    SIMPLE_CSS
        .iter()
        .find(|row| row.css_property == css_property)
}

/// The model property a CSS longhand sets, when that property is a simple style.
pub fn property(css_property: &str) -> Option<P> {
    css(css_property).map(|row| row.property)
}

/// The CSS longhand that sets a simple style by itself. Styles that only native platforms
/// have and those of [`SPLIT_CSS`] return `None`.
pub fn css_property(property: P) -> Option<&'static str> {
    SIMPLE_CSS
        .iter()
        .find(|row| row.property == property)
        .map(|row| row.css_property)
}

/// The CSS longhand whose winner a simple style comes from, split or not.
pub fn source_css_property(property: P) -> Option<&'static str> {
    css_property(property).or_else(|| {
        SPLIT_CSS
            .iter()
            .find(|(_, split)| *split == property)
            .map(|(css_property, _)| *css_property)
    })
}

/// The CSS spelling of a typed keyword value, when the table alone gives it.
pub fn keyword_text(property: P, value: &V) -> Option<String> {
    let V::Keyword { value } = value else {
        return None;
    };
    let row = SIMPLE_CSS.iter().find(|row| row.property == property)?;
    match row.input {
        CssInput::Same | CssInput::Set(_) => Some(value.clone()),
        CssInput::Keywords(keywords) => keywords
            .iter()
            .find(|(_, model)| model == value)
            .map(|(css, _)| (*css).to_owned()),
        CssInput::With(_) => None,
    }
}

/// The model values of one [`SPLIT_CSS`] declaration. `None` when the value is outside the
/// model, so that no part of it is guessed.
pub fn split(css_property: &str, raw: &str) -> Option<Vec<(P, V)>> {
    let raw = raw.trim();
    let raw = match crate::css_text::css_wide_keyword(raw) {
        // None of these properties inherits, so `unset` is `initial`.
        Some("initial" | "unset") => crate::property_values::facts(css_property)?
            .initial
            .as_str(),
        Some(_) => return None,
        None => raw,
    };
    let parts = match css_property {
        "perspective-origin" => {
            let (x, y) = crate::value::transform_origin(raw)?;
            vec![(P::PerspectiveOriginX, x), (P::PerspectiveOriginY, y)]
        }
        "overflow-clip-margin" => {
            let mut edge = None;
            let mut margin = None;
            for word in raw.split_ascii_whitespace() {
                let lower = word.to_ascii_lowercase();
                if matches!(lower.as_str(), "content-box" | "padding-box" | "border-box") {
                    if edge.replace(V::Keyword { value: lower }).is_some() {
                        return None;
                    }
                } else if margin.replace(crate::value::length(word)?).is_some() {
                    return None;
                }
            }
            let initial = || V::Keyword {
                value: "padding-box".into(),
            };
            vec![
                (P::OverflowClipBox, edge.unwrap_or_else(initial)),
                (P::OverflowClipMargin, margin.unwrap_or_else(|| px(0.0))),
            ]
        }
        "text-decoration-inset" => {
            let words: Vec<&str> = raw.split_ascii_whitespace().collect();
            let (start, end) = match words.as_slice() {
                [word] if word.eq_ignore_ascii_case("auto") => (auto(), auto()),
                [both] => (crate::value::length(both)?, crate::value::length(both)?),
                [start, end] => (crate::value::length(start)?, crate::value::length(end)?),
                _ => return None,
            };
            vec![
                (P::TextDecorationInsetStart, start),
                (P::TextDecorationInsetEnd, end),
            ]
        }
        "font-size-adjust" => {
            // CSS Fonts 5 §2.6: `none` or an optional metric followed by a number or
            // `from-font`. `from-font` stays a keyword: only the font gives its value.
            let words: Vec<String> = raw
                .split_ascii_whitespace()
                .map(str::to_ascii_lowercase)
                .collect();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let metric = |word: &str| {
                matches!(
                    word,
                    "ex-height" | "cap-height" | "ch-width" | "ic-width" | "ic-height"
                )
                .then(|| V::Keyword {
                    value: word.to_owned(),
                })
            };
            let ratio = |word: &str| match word {
                "from-font" => Some(V::Keyword {
                    value: "from-font".into(),
                }),
                _ => number(word)
                    .filter(|value| *value >= 0.0)
                    .map(|value| V::Number { value }),
            };
            let ex = || V::Keyword {
                value: "ex-height".into(),
            };
            let (adjust, metric) = match words.as_slice() {
                ["none"] => (
                    V::Keyword {
                        value: "none".into(),
                    },
                    ex(),
                ),
                [value] => (ratio(value)?, ex()),
                [kind, value] => (ratio(value)?, metric(kind)?),
                _ => return None,
            };
            vec![
                (P::FontSizeAdjust, adjust),
                (P::FontSizeAdjustMetric, metric),
            ]
        }
        "text-fit" => text_fit(raw)?,
        "initial-letter" => {
            let words: Vec<String> = raw
                .split_ascii_whitespace()
                .map(str::to_ascii_lowercase)
                .collect();
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let normal = V::Keyword {
                value: "normal".into(),
            };
            let (size, sink) = match words.as_slice() {
                ["normal"] => (normal, 1.0),
                // CSS Inline 3 §7.2: without a sink the letter drops by its size rounded
                // down; `raise` is a sink of one line.
                [size] | [size, "drop"] | ["drop", size] => {
                    let size = number(size)?;
                    (V::Number { value: size }, size.floor())
                }
                [size, "raise"] | ["raise", size] => (
                    V::Number {
                        value: number(size)?,
                    },
                    1.0,
                ),
                [size, sink] => (
                    V::Number {
                        value: number(size)?,
                    },
                    number(sink)?,
                ),
                _ => return None,
            };
            vec![
                (P::InitialLetterSize, size),
                (P::InitialLetterSink, V::Number { value: sink }),
            ]
        }
        _ => return None,
    };
    parts
        .iter()
        .all(|(property, value)| dui_core::source_model::accepts_style_value(*property, value))
        .then_some(parts)
}

/// The typed value of a simple style declaration. Values outside the model's value space
/// stay unresolved with their text.
pub fn declaration(css_property: &str, raw: &str) -> Option<(P, V)> {
    let row = css(css_property)?;
    let raw = raw.trim();
    let value = if let Some(keyword) = crate::css_text::css_wide_keyword(raw) {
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
        CssInput::Same | CssInput::Set(_) => {}
    }
    let shape = row.property.simple()?.value;
    if !matches!(row.input, CssInput::Keywords(_)) && shape.keywords().contains(&lower.as_str()) {
        return Some(V::Keyword { value: lower });
    }
    if let CssInput::Set(groups) = row.input {
        return word_set(&lower, groups).map(|value| V::Keyword { value });
    }
    match shape {
        // A shape has its own grammar, given by the row.
        SimpleValue::Keywords(_)
        | SimpleValue::Groups { .. }
        | SimpleValue::Sequence { .. }
        | SimpleValue::Reference(_)
        | SimpleValue::TabStops(_)
        | SimpleValue::Shape { .. } => None,
        SimpleValue::Names { list, .. } => names(raw, list),
        SimpleValue::Text(_) => quoted_text(raw),
        SimpleValue::Counts(_) => Some(V::Keyword {
            value: lower.split_ascii_whitespace().collect::<Vec<_>>().join(" "),
        }),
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

fn px(value: f64) -> V {
    V::Length {
        value,
        unit: dui_core::source_model::LengthUnit::Px,
    }
}

fn auto() -> V {
    V::Keyword {
        value: "auto".into(),
    }
}

fn word_set(lower: &str, groups: &[&[&str]]) -> Option<String> {
    let mut chosen: Vec<Option<&str>> = vec![None; groups.len()];
    for word in lower.split_ascii_whitespace() {
        let index = groups.iter().position(|group| group.contains(&word))?;
        if chosen.get_mut(index)?.replace(word).is_some() {
            return None;
        }
    }
    let words: Vec<&str> = chosen.into_iter().flatten().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// `<dashed-ident>#` or one `<dashed-ident>`. Names are case-sensitive (CSS Values 4 §4.2).
fn names(raw: &str, list: bool) -> Option<V> {
    let names: Vec<&str> = raw.split(',').map(str::trim).collect();
    if (!list && names.len() != 1) || names.iter().any(|name| !name.starts_with("--")) {
        return None;
    }
    words(names.join(", "))
}

/// CSS Anchor Positioning 1 §3.1 `<position-area>`, as the vertical then the horizontal
/// word, or the block then the inline word. One word spans the whole other axis, or repeats
/// when its own axis is ambiguous; generic `start`/`end` words name the block axis first. The
/// `x-*`, `y-*` and `self-*` words depend on the writing mode of the containing block and stay
/// unresolved.
fn area(lower: &str) -> Option<String> {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Vertical,
        Horizontal,
        Block,
        Inline,
        Generic,
        Either,
    }
    let kind = |word: &str| {
        Some(match word {
            "top" | "bottom" | "span-top" | "span-bottom" => Kind::Vertical,
            "left" | "right" | "span-left" | "span-right" => Kind::Horizontal,
            "block-start" | "block-end" | "span-block-start" | "span-block-end" => Kind::Block,
            "inline-start" | "inline-end" | "span-inline-start" | "span-inline-end" => Kind::Inline,
            "start" | "end" | "span-start" | "span-end" => Kind::Generic,
            "center" | "span-all" => Kind::Either,
            _ => return None,
        })
    };
    let logical = |word: &str, axis: &str| match word.strip_prefix("span-") {
        Some(edge) => format!("span-{axis}-{edge}"),
        None => format!("{axis}-{word}"),
    };
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    let pair = match parts.as_slice() {
        [word] => match kind(word)? {
            Kind::Vertical | Kind::Block => (word.to_string(), "span-all".to_string()),
            Kind::Horizontal | Kind::Inline => ("span-all".to_string(), word.to_string()),
            Kind::Generic => (logical(word, "block"), logical(word, "inline")),
            Kind::Either => (word.to_string(), word.to_string()),
        },
        [first, second] => {
            let (a, b) = (kind(first)?, kind(second)?);
            let row = |kind: Kind| matches!(kind, Kind::Vertical | Kind::Block);
            let column = |kind: Kind| matches!(kind, Kind::Horizontal | Kind::Inline);
            let physical = |kind: Kind| matches!(kind, Kind::Vertical | Kind::Horizontal);
            let logical_word = |kind: Kind| matches!(kind, Kind::Block | Kind::Inline);
            let generic = |kind: Kind| matches!(kind, Kind::Generic | Kind::Either);
            if a == Kind::Generic || b == Kind::Generic {
                if !generic(a) || !generic(b) {
                    return None;
                }
                let side = |word: &str, kind: Kind, axis: &str| {
                    if kind == Kind::Generic {
                        logical(word, axis)
                    } else {
                        word.to_string()
                    }
                };
                (side(first, a, "block"), side(second, b, "inline"))
            } else if (physical(a) && logical_word(b)) || (logical_word(a) && physical(b)) {
                return None;
            } else if (row(a) || a == Kind::Either) && !row(b) {
                (first.to_string(), second.to_string())
            } else if (row(b) && !row(a)) || (column(a) && b == Kind::Either) {
                (second.to_string(), first.to_string())
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(format!("{} {}", pair.0, pair.1))
}

fn placement_area(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return words(lower);
    }
    words(area(&lower)?)
}

/// CSS Anchor Positioning 1 §5.1 `none | [ [ <dashed-ident> || <try-tactic> ] |
/// <position-area> ]#`. Names of `@position-try` rules stay unresolved: the model has no such
/// rules.
fn placement_fallbacks(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if lower == "none" {
        return words(lower);
    }
    let mut entries = Vec::new();
    for entry in lower.split(',').map(str::trim) {
        let tactics = entry
            .split_ascii_whitespace()
            .all(|word| word.starts_with("flip-"));
        entries.push(if tactics {
            // `||` takes each tactic once, in any order; the order is kept.
            let words: Vec<&str> = entry.split_ascii_whitespace().collect();
            let known = [
                "flip-block",
                "flip-inline",
                "flip-start",
                "flip-x",
                "flip-y",
            ];
            if words.is_empty()
                || words.iter().any(|word| !known.contains(word))
                || words
                    .iter()
                    .enumerate()
                    .any(|(index, word)| words[..index].contains(word))
            {
                return None;
            }
            words.join(" ")
        } else {
            area(entry)?
        });
    }
    words(entries.join(", "))
}

fn words(value: String) -> Option<V> {
    Some(V::Keyword { value })
}

/// One CSS string in either quote style. Escapes stay unresolved instead of being guessed.
fn quoted_text(raw: &str) -> Option<V> {
    let quote = raw.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let text = raw.strip_prefix(quote)?.strip_suffix(quote)?;
    if text.contains(['\\', quote]) {
        return None;
    }
    words(format!("\"{text}\""))
}

/// The logical corner-shape longhands of CSS Borders 4 and the physical corner each one
/// names in a horizontal-tb, left-to-right box. The cascade lets a logical longhand
/// compete with its physical corner only after it proves that writing mode.
pub const LOGICAL_CORNER_SHAPES: [(&str, &str); 4] = [
    ("corner-start-start-shape", "corner-top-left-shape"),
    ("corner-start-end-shape", "corner-top-right-shape"),
    ("corner-end-start-shape", "corner-bottom-left-shape"),
    ("corner-end-end-shape", "corner-bottom-right-shape"),
];

/// Whether a longhand is the shape of one physical corner.
pub fn physical_corner_shape(css_property: &str) -> bool {
    LOGICAL_CORNER_SHAPES
        .iter()
        .any(|(_, physical)| *physical == css_property)
}

/// The physical corner-shape longhand whose value grammar a logical one shares.
pub fn logical_corner_shape(css_property: &str) -> Option<&'static str> {
    LOGICAL_CORNER_SHAPES
        .iter()
        .find(|(logical, _)| *logical == css_property)
        .map(|(_, physical)| *physical)
}

/// CSS Borders 4 `<corner-shape-value>`, where every name is a superellipse exponent.
fn corner_shape(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let exponent = lower
        .strip_prefix("superellipse(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::trim);
    let value = match exponent.unwrap_or(lower.as_str()) {
        "round" if exponent.is_none() => 1.0,
        "squircle" if exponent.is_none() => 2.0,
        "bevel" if exponent.is_none() => 0.0,
        "scoop" if exponent.is_none() => -1.0,
        "square" if exponent.is_none() => return words("square".into()),
        "notch" if exponent.is_none() => return words("notch".into()),
        "infinity" if exponent.is_some() => return words("square".into()),
        "-infinity" if exponent.is_some() => return words("notch".into()),
        text => {
            exponent?;
            number(text)?
        }
    };
    Some(V::Number { value })
}

/// CSS `<line-width>`. The keyword thicknesses are those of borders.
fn line_width(raw: &str) -> Option<V> {
    match crate::value::border_width_keyword_px(raw) {
        Some(value) => Some(px(value)),
        None => crate::value::length(raw),
    }
}

/// CSS Writing Modes 4 §9.1: `digits` without a count is `digits 2`.
fn combine_upright(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_ascii_whitespace().collect();
    words(match parts.as_slice() {
        ["digits"] => "digits 2".into(),
        parts => parts.join(" "),
    })
}

/// CSS Containment 2 §2: `strict` and `content` name fixed sets.
fn containment(raw: &str) -> Option<V> {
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
fn will_change(raw: &str) -> Option<V> {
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
fn snap_type(raw: &str) -> Option<V> {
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
fn snap_align(raw: &str) -> Option<V> {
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
fn contained_size(raw: &str) -> Option<V> {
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

fn margin_trim(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    words(match lower.as_str() {
        "none" => lower,
        "block" => "block-start block-end".into(),
        other => word_set(other, &[&["block-start"], &["block-end"]])?,
    })
}

/// CSS Images 3 §6.1: the angle rounds to the nearest quarter turn, up when ambiguous.
fn image_orientation(raw: &str) -> Option<V> {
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

fn size_adjust(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    if matches!(lower.as_str(), "auto" | "none") {
        return words(lower);
    }
    let percent: f64 = lower.strip_suffix('%')?.trim().parse().ok()?;
    Some(V::Number {
        value: percent / 100.0,
    })
}

fn text_justify(raw: &str) -> Option<V> {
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

/// CSS Text 5 `text-fit`. A percentage is the largest size of growing text and the smallest
/// size of shrinking text.
fn text_fit(raw: &str) -> Option<Vec<(P, V)>> {
    let keyword = |value: &str| V::Keyword {
        value: value.to_owned(),
    };
    let lower = raw.to_ascii_lowercase();
    let mut size = None;
    let mut words_only = Vec::new();
    for word in lower.split_ascii_whitespace() {
        if word.ends_with('%') {
            let part = crate::value::length(word)?;
            if number(word.trim_end_matches('%'))? < 0.0 || size.replace(part).is_some() {
                return None;
            }
        } else {
            words_only.push(word);
        }
    }
    let value = if words_only == ["none"] && size.is_none() {
        "none".to_owned()
    } else {
        word_set(
            &words_only.join(" "),
            &[
                &["grow", "shrink"],
                &["consistent", "per-line", "per-line-all"],
            ],
        )
        .filter(|value| value.starts_with(['g', 's']))?
    };
    let (least, most) = if value.starts_with("shrink") {
        (size, None)
    } else {
        (None, size)
    };
    let limit = |size: Option<V>| size.unwrap_or_else(|| keyword("none"));
    Some(vec![
        (P::TextFit, keyword(&value)),
        (P::TextFitMinimumSize, limit(least)),
        (P::TextFitMaximumSize, limit(most)),
    ])
}

/// CSS Inline 3 §5.2: one metric names both edges.
fn text_box_edge(raw: &str) -> Option<V> {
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
fn emphasis_mark(raw: &str) -> Option<V> {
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

fn emphasis_position(raw: &str) -> Option<V> {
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
fn user_length(raw: &str) -> Option<V> {
    if let Some(value) = number(raw) {
        return Some(px(value));
    }
    crate::value::length(raw)
}

/// SVG 2 §13.7.2 `none | <url>`. Only a same-document fragment is a reference the model
/// can hold; another document's marker stays unresolved.
fn marker_reference(raw: &str) -> Option<V> {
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

fn user_radius(raw: &str) -> Option<V> {
    if raw.eq_ignore_ascii_case("auto") {
        return Some(auto());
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

    /// CSS Text 4 `hanging-punctuation`, CSS Line Grid 1 `line-snap` and CSS Text 4
    /// `wrap-inside`.
    #[test]
    fn hanging_punctuation_line_snap_and_wrap_inside_are_read() {
        assert_eq!(
            value("hanging-punctuation", "first allow-end"),
            keyword("first allow-end")
        );
        assert_eq!(value("line-snap", "baseline"), keyword("baseline"));
        assert_eq!(value("wrap-inside", "avoid"), keyword("avoid"));
        for (css, raw) in [
            ("hanging-punctuation", "allow-end force-end"),
            ("line-snap", "lines"),
            ("wrap-inside", "never"),
        ] {
            assert!(
                matches!(value(css, raw), V::Unresolved { .. }),
                "{css}: {raw}"
            );
        }
    }

    /// CSS Overflow 5 `scroll-target-group` and CSS Grid 3 `fit-tolerance`.
    #[test]
    fn scroll_target_groups_and_masonry_tolerances_are_read() {
        assert_eq!(value("scroll-target-group", "auto"), keyword("auto"));
        assert_eq!(value("fit-tolerance", "infinite"), keyword("infinite"));
        assert!(matches!(
            value("fit-tolerance", "12px"),
            V::Length { value, .. } if value == 12.0
        ));
        for (css, raw) in [("scroll-target-group", "all"), ("fit-tolerance", "-1px")] {
            assert!(
                matches!(value(css, raw), V::Unresolved { .. }),
                "{css}: {raw}"
            );
        }
    }

    /// Chrome 161 draws `font-palette: --green` with the palette of the
    /// `@font-palette-values --green` rule, and ignores a name without `--`.
    #[test]
    fn a_font_palette_is_a_keyword_or_the_name_of_a_palette_rule() {
        for raw in ["normal", "dark", "--green", "--Mix"] {
            assert_eq!(value("font-palette", raw), keyword(raw), "{raw}");
        }
        assert!(matches!(
            value("font-palette", "green"),
            V::Unresolved { .. }
        ));
        assert!(matches!(
            value("font-palette", "--a, --b"),
            V::Unresolved { .. }
        ));
    }

    /// The values Chrome 159 accepts and rejects in `CSS.supports`.
    #[test]
    fn anchor_placement_values_keep_their_grid_cells_and_names() {
        for (css, raw, expected) in [
            ("anchor-name", "--a, --B", "--a, --B"),
            ("anchor-name", "none", "none"),
            ("anchor-scope", "all", "all"),
            ("anchor-scope", "--a,--b", "--a, --b"),
            ("position-anchor", "--Tip", "--Tip"),
            ("position-anchor", "normal", "normal"),
            ("position-area", "top", "top span-all"),
            ("position-area", "left", "span-all left"),
            ("position-area", "left top", "top left"),
            ("position-area", "center top", "top center"),
            ("position-area", "left center", "center left"),
            ("position-area", "center", "center center"),
            ("position-area", "span-all", "span-all span-all"),
            ("position-area", "start", "block-start inline-start"),
            (
                "position-area",
                "span-start end",
                "span-block-start inline-end",
            ),
            (
                "position-area",
                "inline-end block-start",
                "block-start inline-end",
            ),
            ("position-area", "center span-all", "center span-all"),
            (
                "position-try-fallbacks",
                "flip-block, flip-inline flip-block",
                "flip-block, flip-inline flip-block",
            ),
            (
                "position-try-fallbacks",
                "top, left bottom",
                "top span-all, bottom left",
            ),
            ("position-try-fallbacks", "flip-x", "flip-x"),
            ("position-try-fallbacks", "none", "none"),
            ("position-try-order", "most-width", "most-width"),
        ] {
            assert_eq!(value(css, raw), keyword(expected), "{css}: {raw}");
        }
        for (css, raw) in [
            ("position-anchor", "--a, --b"),
            ("anchor-name", "a"),
            ("position-area", "top inline-start"),
            ("position-area", "top bottom"),
            ("position-area", "start left"),
            // Valid CSS whose axes depend on the writing mode of the containing block.
            ("position-area", "x-start"),
            ("position-try-fallbacks", "flip-start top"),
            ("position-try-fallbacks", "flip-block flip-block"),
            // `@position-try` rules are not in the model.
            ("position-try-fallbacks", "--t flip-block"),
        ] {
            assert!(
                matches!(value(css, raw), V::Unresolved { .. }),
                "{css}: {raw} {:?}",
                value(css, raw)
            );
        }
        assert_eq!(
            value("align-self", "anchor-center"),
            keyword("anchorCenter")
        );
        assert_eq!(
            value("justify-self", "anchor-center"),
            keyword("anchorCenter")
        );
    }

    #[test]
    fn will_change_keeps_the_entries_that_change_a_frame() {
        for (raw, expected) in [
            ("auto", "auto"),
            ("transform, opacity", "transform opacity"),
            ("Opacity,TRANSFORM", "transform opacity"),
            ("scroll-position, contents", "auto"),
            ("left, position", "position"),
            ("backdrop-filter", "backdrop-filter"),
            // Chrome 159 aliases: each acts as the property it maps to.
            ("-webkit-transform", "transform"),
            ("-webkit-transform-style", "transform-style"),
            ("-webkit-perspective", "perspective"),
            ("-webkit-filter", "filter"),
            ("offset", "offset-path"),
            ("offset-position", "offset-path"),
            ("mask-image, -webkit-mask", "mask"),
            ("-webkit-mask-image", "mask"),
            ("-webkit-mask-box-image-source", "mask"),
            ("-webkit-clip-path", "clip-path"),
            ("-webkit-opacity", "opacity"),
            ("view-transition-name", "view-transition-name"),
            ("-webkit-box-reflect", "-webkit-box-reflect"),
            // These make neither a containing block nor a stacking context in Chrome 159.
            (
                "-webkit-backdrop-filter, mask-border, offset-distance",
                "auto",
            ),
        ] {
            assert_eq!(value("will-change", raw), keyword(expected), "{raw}");
        }
        for raw in ["none", "all", "auto, transform", "transform opacity", ""] {
            assert!(
                matches!(value("will-change", raw), V::Unresolved { .. }),
                "{raw}"
            );
        }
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
            assert!(
                style.is_initial(&value(row.css_property, &facts.initial)),
                "{} initial {}",
                row.css_property,
                facts.initial
            );
        }
    }

    #[test]
    fn styles_without_a_geometry_effect_are_classified_so() {
        for row in SIMPLE_CSS {
            let style = row.property.simple().unwrap();
            assert!(
                style.affects_geometry
                    || !crate::property_effects::classify(row.css_property).affects_layout,
                "{}",
                row.css_property
            );
        }
    }

    #[test]
    fn grammars_with_parts_take_one_canonical_form() {
        for (css, raw, model) in [
            ("contain", "strict", "size layout style paint"),
            ("contain", "paint inline-size", "inline-size paint"),
            ("margin-trim", "block", "block-start block-end"),
            (
                "position-visibility",
                "no-overflow anchor-valid",
                "anchor-valid no-overflow",
            ),
            ("ruby-position", "under alternate", "alternate under"),
            ("ruby-position", "inter-character", "inter-character"),
            ("text-combine-upright", "digits", "digits 2"),
            ("text-box-edge", "text", "text text"),
            ("text-box-trim", "trim-both", "both"),
            ("text-emphasis-style", "sesame open", "open sesame"),
            ("text-emphasis-style", "circle", "filled circle"),
            ("text-emphasis-style", "'x'", "\"x\""),
            ("text-emphasis-position", "under", "under right"),
            ("text-justify", "no-compress ruby", "ruby no-compress"),
            (
                "text-autospace",
                "insert ideograph-numeric",
                "ideograph-numeric insert",
            ),
            (
                "text-spacing-trim",
                "allow-end trim-start",
                "trim-start allow-end",
            ),
            ("image-orientation", "from-image", "from-image"),
            ("image-orientation", "-45deg", "none"),
            ("image-orientation", "0.25turn flip", "flip-rotate-90"),
            ("hyphenate-character", "\"-\"", "\"-\""),
            ("hyphenate-limit-chars", "auto  3", "auto 3"),
            ("transform-style", "preserve-3d", "shared"),
            ("corner-top-left-shape", "superellipse(infinity)", "square"),
        ] {
            assert_eq!(value(css, raw), keyword(model), "{css}: {raw}");
        }
        assert_eq!(
            value("corner-top-left-shape", "squircle"),
            V::Number { value: 2.0 }
        );
        assert_eq!(value("text-size-adjust", "80%"), V::Number { value: 0.8 });
        assert_eq!(value("column-rule-width", "thick"), px(5.0));
        assert_eq!(value("contain-intrinsic-width", "auto 30px"), px(30.0));
        for (css, raw) in [
            ("contain", "size inline-size"),
            ("contain", "none paint"),
            ("text-emphasis-style", "open"),
            ("resize", "block"),
            ("column-rule-width", "1px, 2px"),
            ("orphans", "0"),
            ("orphans", "1.5"),
            ("hyphenate-character", "\"\\2010\""),
            ("text-combine-upright", "digits 5"),
            ("mix-blend-mode", "xor"),
        ] {
            assert!(
                matches!(value(css, raw), V::Unresolved { .. }),
                "{css}: {raw}"
            );
        }
    }

    #[test]
    fn split_longhands_give_every_part_or_none() {
        let split = |css: &str, raw: &str| split(css, raw);
        assert_eq!(
            split("initial-letter", "3.5"),
            Some(vec![
                (P::InitialLetterSize, V::Number { value: 3.5 }),
                (P::InitialLetterSink, V::Number { value: 3.0 }),
            ])
        );
        assert_eq!(
            split("initial-letter", "raise 3").unwrap()[1],
            (P::InitialLetterSink, V::Number { value: 1.0 })
        );
        assert_eq!(
            split("overflow-clip-margin", "content-box 4px"),
            Some(vec![
                (P::OverflowClipBox, keyword("content-box")),
                (P::OverflowClipMargin, px(4.0)),
            ])
        );
        assert_eq!(
            split("text-decoration-inset", "2px").unwrap()[1],
            (P::TextDecorationInsetEnd, px(2.0))
        );
        assert_eq!(
            split("font-size-adjust", "cap-height 0.8"),
            Some(vec![
                (P::FontSizeAdjust, V::Number { value: 0.8 }),
                (P::FontSizeAdjustMetric, keyword("cap-height")),
            ])
        );
        assert_eq!(
            split("font-size-adjust", "from-font").unwrap()[0],
            (P::FontSizeAdjust, keyword("from-font"))
        );
        assert_eq!(
            split("text-fit", "per-line shrink 80%"),
            Some(vec![
                (P::TextFit, keyword("shrink per-line")),
                (P::TextFitMinimumSize, crate::value::length("80%").unwrap()),
                (P::TextFitMaximumSize, keyword("none")),
            ])
        );
        assert_eq!(
            split("text-fit", "grow 150%").unwrap()[2],
            (P::TextFitMaximumSize, crate::value::length("150%").unwrap())
        );
        for (css, raw) in [
            ("font-size-adjust", "-1"),
            ("font-size-adjust", "ex-height"),
            ("text-fit", "per-line"),
            ("text-fit", "none 50%"),
            ("text-fit", "grow -50%"),
            ("initial-letter", "2 1.5"),
            ("overflow-clip-margin", "4px 5px"),
            ("text-decoration-inset", "inherit"),
            ("perspective-origin", "var(--x)"),
        ] {
            assert_eq!(split(css, raw), None, "{css}: {raw}");
        }
        for (css, property) in SPLIT_CSS {
            let initial = split(css, "initial").unwrap();
            let (_, value) = initial.iter().find(|(p, _)| p == property).unwrap();
            assert!(property.simple().unwrap().is_initial(value), "{css}");
            assert_eq!(source_css_property(*property), Some(*css));
        }
    }

    #[test]
    fn css_keywords_convert_to_on_screen_meanings() {
        assert_eq!(value("shape-rendering", "crispEdges"), keyword("crisp"));
        // SVG 2 §13.7.2: the `marker` shorthand sets all three longhands; Chrome draws
        // no marker for `marker:none` over `marker-end:url(#m)`.
        for (raw, expected) in [("none", "none"), ("url(#m)", "#m")] {
            let declaration = crate::cascade::expand_declaration(
                "marker",
                raw,
                false,
                dui_core::source_model::StyleSource {
                    syntax: dui_core::source_model::StyleSyntax::Stylesheet,
                    text: format!("marker:{raw}"),
                    location: dui_core::source_model::Location {
                        file: "a.css".into(),
                        line: 1,
                        column: 1,
                        start: 0,
                        end: 1,
                    },
                },
            );
            assert_eq!(
                declaration
                    .longhands
                    .iter()
                    .map(|longhand| (longhand.css_property.as_str(), longhand.value.clone()))
                    .collect::<Vec<_>>(),
                ["marker-start", "marker-mid", "marker-end"]
                    .map(|property| (property, keyword(expected)))
                    .to_vec(),
                "{raw}"
            );
        }
        assert_eq!(value("marker-start", "url(#arrow)"), keyword("#arrow"));
        assert_eq!(value("marker-end", "URL( '#a-1' )"), keyword("#a-1"));
        assert_eq!(value("marker-mid", "none"), keyword("none"));
        assert!(matches!(
            value("marker-start", "url(other.svg#arrow)"),
            V::Unresolved { .. }
        ));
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
