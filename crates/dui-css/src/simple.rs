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
pub use split::{SPLIT_CSS, split};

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
mod tests {
    use super::words::px;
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

    /// MathML Core §4.3 to §4.5.
    #[test]
    fn math_depths_are_levels_or_steps() {
        assert_eq!(value("math-depth", "2"), V::Number { value: 2.0 });
        for (raw, model) in [
            ("auto-add", "auto-add"),
            ("add( -1 )", "add(-1)"),
            ("ADD(3)", "add(3)"),
        ] {
            assert_eq!(value("math-depth", raw), keyword(model), "{raw}");
        }
        for raw in ["1.5", "add(0.5)", "add()", "normal"] {
            assert!(
                matches!(value("math-depth", raw), V::Unresolved { .. }),
                "{raw}"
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
