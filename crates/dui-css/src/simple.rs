//! CSS spellings of the simple model styles.
//!
//! The value space lives in `dui_core::source_model::SIMPLE_STYLES`. This table adds only
//! what is CSS-specific: the property name and, where the model names a concept by its
//! on-screen meaning, how CSS keywords convert.

mod corner_shape;
mod grammars;
mod placement;
mod split;
mod words;

pub use corner_shape::{LOGICAL_CORNER_SHAPES, logical_corner_shape, physical_corner_shape};
pub use split::{SPLIT_CSS, keeps_the_parents_value, split};

use corner_shape::corner_shape;
use dui_core::source_model::{SimpleValue, StyleProperty as P, StyleValue as V};
use grammars::{
    baseline_metric, combine_upright, contained_size, containment, emphasis_mark,
    emphasis_position, image_orientation, line_width, margin_trim, marker_reference, paint_order,
    size_adjust, snap_align, snap_type, text_box_edge, text_justify, user_length, user_radius,
    will_change,
};
use placement::{placement_area, placement_fallbacks};
use words::{math_depth, names, number, quoted_text, word_set};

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

pub(super) const fn row(css_property: &'static str, property: P, input: CssInput) -> SimpleCss {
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
    row(
        "overlay",
        P::TopLayer,
        CssInput::Keywords(&[("none", "none"), ("auto", "auto")]),
    ),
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
    row("math-depth", P::MathDepth, CssInput::With(math_depth)),
    row("math-style", P::MathStyle, CssInput::Same),
    row("math-shift", P::MathShift, CssInput::Same),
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
        | SimpleValue::Level(_)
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

#[cfg(test)]
mod tests;
