//! Style properties whose value is one scalar, described by data instead of by code.
//!
//! Most on-screen style concepts are one keyword, color, number or length with fixed
//! bounds. [`SIMPLE_STYLES`] states those facts once per property: what the value may be,
//! whether children inherit it, and whether it can move or size a box. Validation,
//! inheritance, layout classification and reader capabilities read this table, so a new
//! simple concept needs an enum variant, a schema name and one row here.
//!
//! The table is platform-neutral. How a platform spells the concept belongs to that
//! platform's input conversion (for CSS, `dui_css::simple`).

mod layout_pending;
mod shapes;
mod value;

use super::length::LengthUnit;
use super::property::StyleProperty;
use super::value::StyleValue;
pub use layout_pending::{layout_pending, layout_pending_style};
pub use shapes::{PLACEMENT_AREA, PLACEMENT_TACTICS, SNAP_ALIGNMENTS, WILL_CHANGE};
use shapes::{SCROLL_MARGIN, SCROLL_PADDING, SCROLL_POSITIONS, SIGNED_LENGTH, UNIT_INTERVAL};
pub use value::{ShapeKind, SimpleValue, element_reference_id, level_step};
use value::{accepts_counts, accepts_groups, accepts_names, accepts_text};

/// The value a simple style has when no source sets it.
#[derive(Clone, Copy, Debug)]
pub enum SimpleInitial {
    Keyword(&'static str),
    Color(&'static str),
    Number(f64),
    Px(f64),
    Percent(f64),
}

#[derive(Clone, Copy, Debug)]
pub struct SimpleStyle {
    pub property: StyleProperty,
    /// The serialized model name.
    pub name: &'static str,
    pub inherited: bool,
    /// Whether a value can change the size or position of any laid-out box.
    pub affects_geometry: bool,
    pub initial: SimpleInitial,
    pub value: SimpleValue,
}

impl SimpleStyle {
    /// Whether `value` is what the property has without any declaration, so it asks nothing
    /// of a layout engine or painter.
    pub fn is_initial(&self, value: &StyleValue) -> bool {
        match (self.initial, value) {
            (SimpleInitial::Keyword(initial), StyleValue::Keyword { value }) => value == initial,
            (SimpleInitial::Color(initial), StyleValue::Color { value, .. }) => value == initial,
            (SimpleInitial::Number(initial), StyleValue::Number { value }) => *value == initial,
            (SimpleInitial::Px(initial), StyleValue::Length { value, unit }) => {
                *value == initial
                    && (*unit == LengthUnit::Px || initial == 0.0 && *unit != LengthUnit::Percent)
            }
            (SimpleInitial::Percent(initial), StyleValue::Length { value, unit }) => {
                *value == initial && *unit == LengthUnit::Percent
            }
            _ => false,
        }
    }

    pub fn accepts(&self, value: &StyleValue) -> bool {
        if matches!(value, StyleValue::Unresolved { .. }) {
            return true;
        }
        if let StyleValue::Keyword { value } = value {
            return value == "inherit"
                || self.value.keywords().contains(&value.as_str())
                || match self.value {
                    SimpleValue::Groups { groups, .. } => accepts_groups(value, groups),
                    SimpleValue::Text(_) => accepts_text(value),
                    SimpleValue::TabStops(_) => super::tab_stops::parse_tab_stops(value).is_some(),
                    SimpleValue::Reference(_) => element_reference_id(value).is_some(),
                    SimpleValue::Names { list, .. } => accepts_names(value, list),
                    SimpleValue::Sequence { entries, .. } => value.split(", ").all(|entry| {
                        !entry.is_empty()
                            && entries.iter().any(|groups| accepts_groups(entry, groups))
                    }),
                    SimpleValue::Counts(most) => accepts_counts(value, most),
                    SimpleValue::Level(_) => level_step(value).is_some(),
                    SimpleValue::Keywords(_)
                    | SimpleValue::Color(_)
                    | SimpleValue::Number { .. }
                    | SimpleValue::Length { .. }
                    | SimpleValue::Shape { .. } => false,
                };
        }
        match self.value {
            SimpleValue::Keywords(_)
            | SimpleValue::Groups { .. }
            | SimpleValue::Text(_)
            | SimpleValue::TabStops(_)
            | SimpleValue::Reference(_)
            | SimpleValue::Names { .. }
            | SimpleValue::Sequence { .. }
            | SimpleValue::Counts(_) => false,
            SimpleValue::Level(_) => matches!(value, StyleValue::Number { value }
                if value.fract() == 0.0 && value.abs() <= f64::from(i32::MAX)),
            SimpleValue::Shape { kind, .. } => kind.holds(value),
            SimpleValue::Color(_) => matches!(value, StyleValue::Color { .. }),
            SimpleValue::Number {
                min, max, integer, ..
            } => {
                matches!(value, StyleValue::Number { value }
                    if value.is_finite()
                        && *value >= min
                        && *value <= max
                        && (!integer || value.fract() == 0.0))
            }
            SimpleValue::Length {
                negative, percent, ..
            } => {
                let bounded = |value: f64, unit: LengthUnit| {
                    value.is_finite()
                        && (negative || value >= 0.0)
                        && (percent || unit != LengthUnit::Percent)
                };
                if let StyleValue::Length { value, unit } = value {
                    bounded(*value, *unit)
                } else if let StyleValue::Clamp {
                    min,
                    preferred,
                    max,
                } = value
                {
                    [min, preferred, max]
                        .into_iter()
                        .all(|length| bounded(length.value, length.unit))
                } else if let StyleValue::LengthExpression { expression } = value {
                    percent || !expression.contains_percentage()
                } else {
                    false
                }
            }
        }
    }
}

macro_rules! simple_styles {
    ($($variant:ident, $name:literal, $inherited:literal, $geometry:literal, $initial:expr, $value:expr;)*) => {
        /// Every simple style property, in model declaration order.
        pub const SIMPLE_STYLES: &[SimpleStyle] = &[$(SimpleStyle {
            property: StyleProperty::$variant,
            name: $name,
            inherited: $inherited,
            affects_geometry: $geometry,
            initial: $initial,
            value: $value,
        }),*];

        impl StyleProperty {
            /// The table row of a simple style property. Rows follow the declaration
            /// order of [`StyleProperty`], which is its `Ord`.
            pub fn simple(self) -> Option<&'static SimpleStyle> {
                SIMPLE_STYLES
                    .binary_search_by_key(&self, |row| row.property)
                    .ok()
                    .and_then(|row| SIMPLE_STYLES.get(row))
            }
        }

        /// A pattern matching every simple style property, for the matches that name each
        /// [`StyleProperty`](crate::source_model::StyleProperty) explicitly. A new row
        /// joins those matches without another edit.
        #[macro_export]
        macro_rules! simple_style_properties {
            () => { $($crate::source_model::StyleProperty::$variant)|* };
        }
    };
}

/// CSS `<color>` properties whose used value may be the element's own color.
const CURRENT_COLOR: &[&str] = &["currentcolor"];

simple_styles! {
    // variant, model name, inherited, affects geometry, initial value, value space
    FillRule, "fillRule", true, false, SimpleInitial::Keyword("nonzero"),
        SimpleValue::Keywords(&["nonzero", "evenodd"]);
    ClipFillRule, "clipFillRule", true, false, SimpleInitial::Keyword("nonzero"),
        SimpleValue::Keywords(&["nonzero", "evenodd"]);
    GradientStopColor, "gradientStopColor", false, false, SimpleInitial::Color("#000000"),
        SimpleValue::Color(CURRENT_COLOR);
    GradientStopOpacity, "gradientStopOpacity", false, false, SimpleInitial::Number(1.0),
        UNIT_INTERVAL;
    TextAnchor, "textAnchor", true, true, SimpleInitial::Keyword("start"),
        SimpleValue::Keywords(&["start", "middle", "end"]);
    PaintOrder, "paintOrder", true, false, SimpleInitial::Keyword("fill stroke markers"),
        SimpleValue::Keywords(&[
        "fill stroke markers", "fill markers stroke", "stroke fill markers",
        "stroke markers fill", "markers fill stroke", "markers stroke fill",
    ]);
    EdgeRendering, "edgeRendering", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "speed", "crisp", "precise"]);
    StrokeScaling, "strokeScaling", false, false, SimpleInitial::Keyword("scaled"),
        SimpleValue::Keywords(&["scaled", "fixed"]);
    TextFillColor, "textFillColor", true, false, SimpleInitial::Keyword("currentcolor"),
        SimpleValue::Color(CURRENT_COLOR);
    GlyphSmoothing, "glyphSmoothing", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "grayscale", "subpixel"]);
    DominantBaseline, "dominantBaseline", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&[
        "auto", "text-bottom", "alphabetic", "ideographic", "middle", "central",
        "mathematical", "hanging", "text-top",
    ]);
    AlignmentBaseline, "alignmentBaseline", false, true, SimpleInitial::Keyword("baseline"),
        SimpleValue::Keywords(&[
        "baseline", "text-bottom", "alphabetic", "ideographic", "middle", "central",
        "mathematical", "hanging", "text-top",
    ]);
    MaskChannel, "maskChannel", false, false, SimpleInitial::Keyword("luminance"),
        SimpleValue::Keywords(&["luminance", "alpha"]);
    VectorColorInterpolation, "vectorColorInterpolation", true, false, SimpleInitial::Keyword("srgb"),
        SimpleValue::Keywords(&["auto", "srgb", "linear-rgb"]);
    FilterColorSpace, "filterColorSpace", true, false, SimpleInitial::Keyword("linear-srgb"),
        SimpleValue::Keywords(&["auto", "srgb", "linear-srgb"]);
    FilterFloodColor, "filterFloodColor", false, false, SimpleInitial::Color("#000000"),
        SimpleValue::Color(CURRENT_COLOR);
    FilterFloodOpacity, "filterFloodOpacity", false, false, SimpleInitial::Number(1.0),
        UNIT_INTERVAL;
    FilterLightingColor, "filterLightingColor", false, false, SimpleInitial::Color("#ffffff"),
        SimpleValue::Color(CURRENT_COLOR);
    ShapeX, "shapeX", false, true, SimpleInitial::Px(0.0), SIGNED_LENGTH;
    ShapeY, "shapeY", false, true, SimpleInitial::Px(0.0), SIGNED_LENGTH;
    ShapeCenterX, "shapeCenterX", false, true, SimpleInitial::Px(0.0), SIGNED_LENGTH;
    ShapeCenterY, "shapeCenterY", false, true, SimpleInitial::Px(0.0), SIGNED_LENGTH;
    ShapeRadius, "shapeRadius", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: true, keywords: &[] };
    ShapeRadiusX, "shapeRadiusX", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    ShapeRadiusY, "shapeRadiusY", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    TransformReferenceBox, "transformReferenceBox", false, true, SimpleInitial::Keyword("viewBox"),
        SimpleValue::Keywords(&[
        "contentBox", "borderBox", "fillBox", "strokeBox", "viewBox",
    ]);
    PathTrimStart, "pathTrimStart", false, false, SimpleInitial::Number(0.0), UNIT_INTERVAL;
    PathTrimEnd, "pathTrimEnd", false, false, SimpleInitial::Number(1.0), UNIT_INTERVAL;
    PathTrimOffset, "pathTrimOffset", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number {
        min: f64::MIN, max: f64::MAX, integer: false, keywords: &[],
    };
    PathMarkerStart, "pathMarkerStart", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Reference(&["none"]);
    PathMarkerMid, "pathMarkerMid", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Reference(&["none"]);
    PathMarkerEnd, "pathMarkerEnd", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Reference(&["none"]);
    BoxDecorationBreak, "boxDecorationBreak", false, true, SimpleInitial::Keyword("slice"),
        SimpleValue::Keywords(&["slice", "clone"]);
    CornerTopLeftShape, "cornerTopLeftShape", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &["square",
        "notch", "continuous"] };
    CornerTopRightShape, "cornerTopRightShape", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &["square",
        "notch", "continuous"] };
    CornerBottomRightShape, "cornerBottomRightShape", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &["square",
        "notch", "continuous"] };
    CornerBottomLeftShape, "cornerBottomLeftShape", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &["square",
        "notch", "continuous"] };
    ColumnDividerWidth, "columnDividerWidth", false, false, SimpleInitial::Px(3.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    RowDividerWidth, "rowDividerWidth", false, false, SimpleInitial::Px(3.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    ColumnDividerStyle, "columnDividerStyle", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "hidden", "dotted", "dashed", "solid", "double", "groove",
        "ridge", "inset", "outset"]);
    RowDividerStyle, "rowDividerStyle", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "hidden", "dotted", "dashed", "solid", "double", "groove",
        "ridge", "inset", "outset"]);
    ColumnDividerColor, "columnDividerColor", false, false,
        SimpleInitial::Keyword("currentcolor"), SimpleValue::Color(CURRENT_COLOR);
    RowDividerColor, "rowDividerColor", false, false, SimpleInitial::Keyword("currentcolor"),
        SimpleValue::Color(CURRENT_COLOR);
    ColumnDividerInsetCapStart, "columnDividerInsetCapStart", false, false,
        SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    ColumnDividerInsetCapEnd, "columnDividerInsetCapEnd", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    ColumnDividerInsetJunctionStart, "columnDividerInsetJunctionStart", false, false,
        SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    ColumnDividerInsetJunctionEnd, "columnDividerInsetJunctionEnd", false, false,
        SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    RowDividerInsetCapStart, "rowDividerInsetCapStart", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    RowDividerInsetCapEnd, "rowDividerInsetCapEnd", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    RowDividerInsetJunctionStart, "rowDividerInsetJunctionStart", false, false,
        SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    RowDividerInsetJunctionEnd, "rowDividerInsetJunctionEnd", false, false,
        SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["overlap-join"] };
    ColumnDividerBreak, "columnDividerBreak", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["none", "normal", "intersection"]);
    RowDividerBreak, "rowDividerBreak", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["none", "normal", "intersection"]);
    ColumnDividerVisibility, "columnDividerVisibility", false, false,
        SimpleInitial::Keyword("normal"), SimpleValue::Keywords(&["all", "around", "between",
        "normal"]);
    RowDividerVisibility, "rowDividerVisibility", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["all", "around", "between", "normal"]);
    DividerOverlap, "dividerOverlap", false, false, SimpleInitial::Keyword("row-over-column"),
        SimpleValue::Keywords(&["row-over-column", "column-over-row"]);
    EmptyCells, "emptyCells", true, true, SimpleInitial::Keyword("show"),
        SimpleValue::Keywords(&["show", "hide"]);
    OverflowClipBox, "overflowClipBox", false, true, SimpleInitial::Keyword("padding-box"),
        SimpleValue::Keywords(&["content-box", "padding-box", "border-box"]);
    OverflowClipMargin, "overflowClipMargin", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    OverflowClipRadius, "overflowClipRadius", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    ResizeHandle, "resizeHandle", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "both", "horizontal", "vertical"]);
    PerspectiveDistance, "perspectiveDistance", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    PerspectiveOriginX, "perspectiveOriginX", false, true, SimpleInitial::Percent(50.0),
        SIGNED_LENGTH;
    PerspectiveOriginY, "perspectiveOriginY", false, true, SimpleInitial::Percent(50.0),
        SIGNED_LENGTH;
    TransformDepthMode, "transformDepthMode", false, true, SimpleInitial::Keyword("flat"),
        SimpleValue::Keywords(&["flat", "shared"]);
    BackFaceVisibility, "backFaceVisibility", false, true, SimpleInitial::Keyword("visible"),
        SimpleValue::Keywords(&["visible", "hidden"]);
    TransformOriginZ, "transformOriginZ", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    VerticalGlyphOrientation, "verticalGlyphOrientation", true, true,
        SimpleInitial::Keyword("mixed"), SimpleValue::Keywords(&["mixed", "upright", "sideways"]);
    CombinedUprightText, "combinedUprightText", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "all", "digits 2", "digits 3", "digits 4"]);
    BidiMode, "bidiMode", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "embed", "isolate", "bidi-override", "isolate-override",
        "plaintext"]);
    RubyPosition, "rubyPosition", true, true, SimpleInitial::Keyword("alternate"),
        SimpleValue::Keywords(&["alternate", "over", "under", "alternate over", "alternate under",
        "inter-character"]);
    RubyAlign, "rubyAlign", true, true, SimpleInitial::Keyword("space-around"),
        SimpleValue::Keywords(&["start", "center", "space-between", "space-around"]);
    RubyOverhang, "rubyOverhang", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "spaces", "none"]);
    BreakBefore, "breakBefore", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "avoid", "always", "all", "avoid-page", "page", "left",
        "right", "recto", "verso", "avoid-column", "column", "avoid-region", "region"]);
    BreakAfter, "breakAfter", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "avoid", "always", "all", "avoid-page", "page", "left",
        "right", "recto", "verso", "avoid-column", "column", "avoid-region", "region"]);
    ColumnHeight, "columnHeight", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    ColumnWrap, "columnWrap", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "nowrap", "wrap"]);
    BalancedLineCount, "balancedLineCount", false, true, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &[] };
    Containment, "containment", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["size", "inline-size"], &["layout"],
        &["style"], &["paint"]] };
    ContainedIntrinsicWidth, "containedIntrinsicWidth", false, true,
        SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    ContainedIntrinsicHeight, "containedIntrinsicHeight", false, true,
        SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    ContentVisibility, "contentVisibility", false, true, SimpleInitial::Keyword("visible"),
        SimpleValue::Keywords(&["visible", "auto", "hidden"]);
    EmbeddedContentSizing, "embeddedContentSizing", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "content-width", "content-height", "content-block-size",
        "content-inline-size"]);
    MarginTrim, "marginTrim", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["block-start"], &["block-end"]] };
    WrapShapeMargin, "wrapShapeMargin", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: true, keywords: &[] };
    WrapShapeImageThreshold, "wrapShapeImageThreshold", false, true, SimpleInitial::Number(0.0),
        UNIT_INTERVAL;
    PlacementVisibility, "placementVisibility", false, true,
        SimpleInitial::Keyword("anchor-visible"), SimpleValue::Groups { single: &["always"],
        groups: &[&["anchor-valid"], &["anchor-visible"], &["no-overflow"]] };
    WillChange, "willChange", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &["auto"], groups: WILL_CHANGE };
    InitialScrollTarget, "initialScrollTarget", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "nearest", "into-view"]);
    InitialScrollPosition, "initialScrollPosition", false, true,
        SimpleInitial::Keyword("start start"), SimpleValue::Keywords(SCROLL_POSITIONS);
    InitialScrollOffsetX, "initialScrollOffsetX", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    InitialScrollOffsetY, "initialScrollOffsetY", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    ScrollSnapType, "scrollSnapType", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["x", "y", "block", "inline",
        "both"], &["mandatory", "proximity"]] };
    ScrollSnapAlign, "scrollSnapAlign", false, true, SimpleInitial::Keyword("none none"),
        SimpleValue::Keywords(SNAP_ALIGNMENTS);
    ScrollPaddingTop, "scrollPaddingTop", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    ScrollPaddingRight, "scrollPaddingRight", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    ScrollPaddingBottom, "scrollPaddingBottom", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    ScrollPaddingLeft, "scrollPaddingLeft", false, true, SimpleInitial::Keyword("auto"),
        SCROLL_PADDING;
    ScrollMarginTop, "scrollMarginTop", false, true, SimpleInitial::Px(0.0), SCROLL_MARGIN;
    ScrollMarginRight, "scrollMarginRight", false, true, SimpleInitial::Px(0.0), SCROLL_MARGIN;
    ScrollMarginBottom, "scrollMarginBottom", false, true, SimpleInitial::Px(0.0), SCROLL_MARGIN;
    ScrollMarginLeft, "scrollMarginLeft", false, true, SimpleInitial::Px(0.0), SCROLL_MARGIN;
    ScrollMarkerGroup, "scrollMarkerGroup", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "before", "after"]);
    AnchorName, "anchorName", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Names { keywords: &["none"], list: true };
    AnchorScope, "anchorScope", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Names { keywords: &["none", "all"], list: true };
    PlacementAnchor, "placementAnchor", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Names { keywords: &["normal", "none", "auto"], list: false };
    PlacementArea, "placementArea", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Sequence { single: &["none"], entries: &[PLACEMENT_AREA] };
    PlacementFallbacks, "placementFallbacks", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Sequence { single: &["none"], entries: &[PLACEMENT_TACTICS, PLACEMENT_AREA] };
    PlacementFallbackOrder, "placementFallbackOrder", false, true,
        SimpleInitial::Keyword("normal"), SimpleValue::Keywords(&["normal", "most-width",
        "most-height", "most-block-size", "most-inline-size"]);
    TopLayer, "topLayer", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "auto", "painted"]);
    BlendMode, "blendMode", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "multiply", "screen", "overlay", "darken", "lighten",
        "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue",
        "saturation", "color", "luminosity", "plus-lighter", "plus-darker", "plus", "modulate",
        "clear", "source", "destination", "source-in", "source-out", "source-atop",
        "destination-over", "destination-in", "destination-out", "destination-atop", "xor"]);
    ImageSampling, "imageSampling", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "smooth", "high-quality", "crisp-edges", "pixelated"]);
    ImageOrientation, "imageOrientation", true, true, SimpleInitial::Keyword("from-image"),
        SimpleValue::Keywords(&["from-image", "none", "rotate-90", "rotate-180", "rotate-270",
        "flip", "flip-rotate-90", "flip-rotate-180", "flip-rotate-270"]);
    ImageResolution, "imageResolution", false, true, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false,
        keywords: &[] };
    DynamicRangeLimit, "dynamicRangeLimit", true, false, SimpleInitial::Keyword("no-limit"),
        SimpleValue::Keywords(&["standard", "constrained", "no-limit"]);
    SystemColorOverride, "systemColorOverride", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "preserve-parent-color"]);
    AccentColor, "accentColor", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto", "currentcolor"]);
    TextStrokeWidth, "textStrokeWidth", true, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    TextStrokeColor, "textStrokeColor", true, false, SimpleInitial::Keyword("currentcolor"),
        SimpleValue::Color(CURRENT_COLOR);
    TextMask, "textMask", true, true, SimpleInitial::Keyword("none"), SimpleValue::Text(&["none",
        "disc", "circle", "square"]);
    Hyphenation, "hyphenation", true, true, SimpleInitial::Keyword("manual"),
        SimpleValue::Keywords(&["none", "manual", "auto"]);
    HyphenationCharacter, "hyphenationCharacter", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto"]);
    LineBreakStrictness, "lineBreakStrictness", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "loose", "normal", "strict", "anywhere"]);
    ContentLanguage, "contentLanguage", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto"]);
    FontSynthesisWeight, "fontSynthesisWeight", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
    FontSynthesisStyle, "fontSynthesisStyle", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "oblique-only"]);
    FontSynthesisSmallCaps, "fontSynthesisSmallCaps", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
    FontVariantCaps, "fontVariantCaps", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "small-caps", "all-small-caps", "petite-caps",
            "all-petite-caps", "unicase", "titling-caps"]);
    FontSynthesisPosition, "fontSynthesisPosition", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
    FontPalette, "fontPalette", true, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Names { keywords: &["normal", "light", "dark"], list: false };
    FontSizeAdjust, "fontSizeAdjust", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false, keywords: &["none",
        "from-font"] };
    FontSizeAdjustMetric, "fontSizeAdjustMetric", true, true,
        SimpleInitial::Keyword("ex-height"), SimpleValue::Keywords(&["ex-height", "cap-height",
        "ch-width", "ic-width", "ic-height"]);
    TextSizeAdjust, "textSizeAdjust", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false, keywords: &["auto",
        "none"] };
    TextAlignLast, "textAlignLast", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "start", "end", "left", "right", "center", "justify"]);
    TextJustify, "textJustify", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &[], groups: &[&["auto", "none", "inter-word",
        "inter-character", "ruby"], &["no-compress"]] };
    TextFit, "textFit", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["grow", "shrink", "grow-shrink"],
        &["consistent", "per-line", "per-line-all"]] };
    TextFitMinimumSize, "textFitMinimumSize", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["none"] };
    TextFitMaximumSize, "textFitMaximumSize", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["none"] };
    TextBoxTrim, "textBoxTrim", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "start", "end", "both"]);
    TextBoxEdge, "textBoxEdge", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "text text", "text ideographic", "text ideographic-ink",
        "text alphabetic", "ideographic text", "ideographic ideographic",
        "ideographic ideographic-ink", "ideographic alphabetic", "ideographic-ink text",
        "ideographic-ink ideographic", "ideographic-ink ideographic-ink",
        "ideographic-ink alphabetic", "cap text", "cap ideographic", "cap ideographic-ink",
        "cap alphabetic", "ex text", "ex ideographic", "ex ideographic-ink", "ex alphabetic"]);
    TextEmphasisMark, "textEmphasisMark", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none", "filled dot", "filled circle", "filled double-circle",
        "filled triangle", "filled sesame", "open dot", "open circle", "open double-circle",
        "open triangle", "open sesame"]);
    TextEmphasisColor, "textEmphasisColor", true, false, SimpleInitial::Keyword("currentcolor"),
        SimpleValue::Color(CURRENT_COLOR);
    TextEmphasisPosition, "textEmphasisPosition", true, true,
        SimpleInitial::Keyword("over right"), SimpleValue::Keywords(&["over right", "over left",
        "under right", "under left"]);
    TextDecorationInsetStart, "textDecorationInsetStart", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["auto"] };
    TextDecorationInsetEnd, "textDecorationInsetEnd", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &["auto"] };
    TextAutospace, "textAutospace", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Groups { single: &["normal", "auto", "no-autospace"],
        groups: &[&["ideograph-alpha"], &["ideograph-numeric"], &["punctuation"], &["insert",
        "replace"]] };
    TextSpacingTrim, "textSpacingTrim", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Groups { single: &["normal", "auto", "space-all", "trim-both", "trim-all"],
        groups: &[&["trim-start", "space-start", "space-first"], &["trim-adjacent",
        "space-adjacent"], &["trim-end", "space-end", "allow-end"]] };
    InitialLetterSize, "initialLetterSize", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: false, keywords: &["normal"] };
    InitialLetterSink, "initialLetterSink", false, true, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &[] };
    BaselineSource, "baselineSource", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "first", "last"]);
    MinimumLinesBeforeBreak, "minimumLinesBeforeBreak", true, true, SimpleInitial::Number(2.0),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &[] };
    MinimumLinesAfterBreak, "minimumLinesAfterBreak", true, true, SimpleInitial::Number(2.0),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &[] };
    MathDepth, "mathDepth", true, true, SimpleInitial::Number(0.0),
        SimpleValue::Level(&["auto-add"]);
    MathStyle, "mathStyle", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "compact"]);
    MathShift, "mathShift", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "compact"]);
    Elevation, "elevation", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    ElevationAmbientColor, "elevationAmbientColor", false, false, SimpleInitial::Color("#000000"),
        SimpleValue::Color(&[]);
    ElevationSpotColor, "elevationSpotColor", false, false, SimpleInitial::Color("#000000"),
        SimpleValue::Color(&[]);
    ElevationLight, "elevationLight", true, false, SimpleInitial::Keyword("levels"),
        SimpleValue::Keywords(&["levels", "window", "overhead"]);
    ContentTintColor, "contentTintColor", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Color(&["none", "currentcolor"]);
    ContentTintMode, "contentTintMode", false, false, SimpleInitial::Keyword("source-in"),
        SimpleValue::Keywords(&["source-in", "source-atop", "source-over", "multiply", "screen",
        "plus"]);
    SurfaceMaterial, "surfaceMaterial", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "ultra-thin", "thin", "regular", "thick", "ultra-thick",
        "bar", "chrome", "glass", "glass-clear"]);
    SurfaceMaterialTint, "surfaceMaterialTint", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Color(&["none"]);
    ContentVibrancy, "contentVibrancy", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "label", "secondary-label", "tertiary-label",
        "quaternary-label", "fill", "secondary-fill", "tertiary-fill", "separator",
        "glass-label"]);
    LeadingDistribution, "leadingDistribution", true, true, SimpleInitial::Number(0.5),
        SimpleValue::Number { min: 0.0, max: 1.0, integer: false, keywords: &["proportional"] };
    MinLineBoxHeight, "minLineBoxHeight", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    MaxLineBoxHeight, "maxLineBoxHeight", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    LineHeightMultiple, "lineHeightMultiple", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false,
        keywords: &["none"] };
    LineStrutFontFamily, "lineStrutFontFamily", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto", "system-ui"]);
    LineStrutFontSize, "lineStrutFontSize", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    LineStrutFontWeight, "lineStrutFontWeight", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 1.0, max: 1000.0, integer: false, keywords: &["auto"] };
    LineStrutFontStyle, "lineStrutFontStyle", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "normal", "italic"]);
    LineStrutLineHeight, "lineStrutLineHeight", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false,
        keywords: &["auto", "normal"] };
    LineStrutLeading, "lineStrutLeading", false, true, SimpleInitial::Keyword("font"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false, keywords: &["font"] };
    LineStrutLeadingDistribution, "lineStrutLeadingDistribution", false, true,
        SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1.0, integer: false,
        keywords: &["auto", "proportional"] };
    LineStrutMode, "lineStrutMode", false, true, SimpleInitial::Keyword("minimum"),
        SimpleValue::Keywords(&["minimum", "exact"]);
    FontExtentPadding, "fontExtentPadding", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "font-extents"]);
    TruncationPosition, "truncationPosition", false, true, SimpleInitial::Keyword("end"),
        SimpleValue::Keywords(&["end", "end-filled", "start", "middle"]);
    OverlongLineAlign, "overlongLineAlign", true, true, SimpleInitial::Keyword("start"),
        SimpleValue::Keywords(&["start", "left", "aligned"]);
    TextWidthBasis, "textWidthBasis", true, true, SimpleInitial::Keyword("available"),
        SimpleValue::Keywords(&["available", "longest-line"]);
    ParagraphSpacing, "paragraphSpacing", true, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    GlyphScaleX, "glyphScaleX", true, true, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false,
        keywords: &[] };
    GlyphSkewX, "glyphSkewX", true, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    TruncationTightening, "truncationTightening", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "allow"]);
    SubtreeFit, "subtreeFit", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "fill", "contain", "cover", "fit-width", "fit-height",
        "none", "scale-down"]);
    OpacityCompositing, "opacityCompositing", false, false, SimpleInitial::Keyword("group"),
        SimpleValue::Keywords(&["group", "bounded-group", "per-draw", "shadow-apart"]);
    ScrollEdgeEffect, "scrollEdgeEffect", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "soft", "hard"]);
    ScrollEdgeEffectLength, "scrollEdgeEffectLength", false, false,
        SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    SymbolRenderingMode, "symbolRenderingMode", true, false, SimpleInitial::Keyword("automatic"),
        SimpleValue::Keywords(&["automatic", "monochrome", "hierarchical", "palette",
        "multicolor"]);
    SymbolVariableValue, "symbolVariableValue", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Number { min: 0.0, max: 1.0, integer: false, keywords: &["none"] };
    ControlTrackColor, "controlTrackColor", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto"]);
    ControlThumbColor, "controlThumbColor", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto"]);
    ControlSize, "controlSize", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "mini", "small", "regular", "large", "extra-large"]);
    FirstBaselineOffset, "firstBaselineOffset", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    LastBaselineOffset, "lastBaselineOffset", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    ConcentricCornerMinimum, "concentricCornerMinimum", false, false,
        SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    ContentRedaction, "contentRedaction", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "placeholder", "privacy"]);
    ContentPrivacy, "contentPrivacy", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "sensitive"]);
    BackgroundExtension, "backgroundExtension", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "mirror-blur"]);
    ContentMirroring, "contentMirroring", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "rtl"]);
    SpacePriority, "spacePriority", false, true, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    LineThroughColor, "lineThroughColor", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto", "currentcolor"]);
    LineThroughStyle, "lineThroughStyle", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "solid", "double", "dotted", "dashed", "wavy"]);
    MinLines, "minLines", false, true, SimpleInitial::Number(0.0), SimpleValue::Number { min: 0.0,
        max: f64::MAX, integer: true, keywords: &[] };
    OffsetDistance, "offsetDistance", false, true, SimpleInitial::Px(0.0), SIGNED_LENGTH;
    OffsetRotateMode, "offsetRotateMode", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "reverse", "fixed"]);
    OffsetRotateAngle, "offsetRotateAngle", false, true, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    OffsetAnchorX, "offsetAnchorX", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: true, percent: true, keywords: &["auto"] };
    OffsetAnchorY, "offsetAnchorY", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: true, percent: true, keywords: &["auto"] };
    OffsetPositionX, "offsetPositionX", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Length { negative: true, percent: true, keywords: &["normal", "auto"] };
    OffsetPositionY, "offsetPositionY", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Length { negative: true, percent: true, keywords: &["normal", "auto"] };
    ShadowBlurStyle, "shadowBlurStyle", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "solid", "outer", "inner"]);
    GrainTexture, "grainTexture", false, false, SimpleInitial::Number(0.0), UNIT_INTERVAL;
    MaterialUnion, "materialUnion", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none"]);
    SurfaceLighting, "surfaceLighting", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none", "ambient", "distant", "point", "spot"]);
    ShaderEffect, "shaderEffect", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "color", "distortion", "layer"]);
    AnchorPlacement, "anchorPlacement", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "top", "bottom", "left", "right", "start", "end", "over"]);
    EdgeConstraint, "edgeConstraint", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none"]);
    SafeAreaInsets, "safeAreaInsets", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &["auto"], groups: &[&["all", "container", "keyboard"], &["top"], &["bottom"], &["start"], &["end"]] };
    SlotPlacement, "slotPlacement", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "start", "center", "end", "bottom", "overflow", "keyboard", "status"]);
    DepthAlignment, "depthAlignment", false, true, SimpleInitial::Keyword("center"),
        SimpleValue::Keywords(&["front", "center", "back"]);
    FittingAlternative, "fittingAlternative", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "horizontal", "vertical", "both"]);
    MaxItemsPerLine, "maxItemsPerLine", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &["none"] };
    RelativeOffsetAxis, "relativeOffsetAxis", false, true, SimpleInitial::Keyword("physical"),
        SimpleValue::Keywords(&["physical", "flex-flow"]);
    FlexBasisClamping, "flexBasisClamping", false, true, SimpleInitial::Keyword("after-sharing"),
        SimpleValue::Keywords(&["after-sharing", "before-sharing"]);
    FlexRatioPriority, "flexRatioPriority", false, true, SimpleInitial::Keyword("stretch"),
        SimpleValue::Keywords(&["stretch", "main-size"]);
    AbsoluteSizeBasis, "absoluteSizeBasis", false, true, SimpleInitial::Keyword("padding-box"),
        SimpleValue::Keywords(&["padding-box", "content-box"]);
    ScrollMarkers, "scrollMarkers", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "auto"]);
    ScrollbarPlacement, "scrollbarPlacement", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &["auto"], groups: &[&["left", "right", "start", "end"], &["top", "bottom"]] };
    ScrollbarInsetTop, "scrollbarInsetTop", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    ScrollbarInsetBottom, "scrollbarInsetBottom", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    ScrollbarInsetStart, "scrollbarInsetStart", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    ScrollbarInsetEnd, "scrollbarInsetEnd", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    OpticalInsetTop, "opticalInsetTop", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    OpticalInsetBottom, "opticalInsetBottom", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    OpticalInsetStart, "opticalInsetStart", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    OpticalInsetEnd, "opticalInsetEnd", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    PixelSnapping, "pixelSnapping", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "round", "round-half-down", "half-down", "text-point", "text-nearest-point", "text-pixel", "none"]);
    PopoverArrowEdge, "popoverArrowEdge", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "top", "bottom", "left", "right", "start", "end"]);
    WheelCurvature, "wheelCurvature", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &["none"] };
    WheelOffAxis, "wheelOffAxis", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    WheelCompactness, "wheelCompactness", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &[] };
    WheelPerspective, "wheelPerspective", false, false, SimpleInitial::Number(0.003),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &[] };
    MasonryTolerance, "masonryTolerance", false, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["normal", "infinite"] };
    RepeatedCopies, "repeatedCopies", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: true, keywords: &[] };
    LensMagnification, "lensMagnification", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &[] };
    WritingMode, "writingMode", true, true, SimpleInitial::Keyword("horizontal-tb"),
        SimpleValue::Keywords(&["horizontal-tb", "vertical-rl", "vertical-lr", "sideways-rl",
        "sideways-lr"]);
    HangingPunctuation, "hangingPunctuation", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"],
        groups: &[&["first"], &["force-end", "allow-end"], &["last"]] };
    LineGridSnap, "lineGridSnap", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "baseline", "contain"]);
    AvoidLineBreakInside, "avoidLineBreakInside", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "avoid"]);
    ListMarkerGap, "listMarkerGap", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    ListMarkerSize, "listMarkerSize", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    TabStops, "tabStops", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::TabStops(&["none"]);
    InvisibleCharacterMarks, "invisibleCharacterMarks", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"],
        groups: &[&["spaces"], &["tabs"], &["separators"], &["line-breaks"], &["controls"], &["ignorables"]] };
    SymbolVariant, "symbolVariant", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["circle", "square", "rectangle"],
        &["fill"], &["slash"]] };
    SymbolSecondaryColor, "symbolSecondaryColor", true, false,
        SimpleInitial::Keyword("currentcolor"), SimpleValue::Color(CURRENT_COLOR);
    SymbolTertiaryColor, "symbolTertiaryColor", true, false,
        SimpleInitial::Keyword("currentcolor"), SimpleValue::Color(CURRENT_COLOR);
    TextLetterpress, "textLetterpress", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "letterpress"]);
    HyphenationLimits, "hyphenationLimits", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Counts(3);
    FixedGlyphAdvance, "fixedGlyphAdvance", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["none"] };
    TallScriptGlyphVariant, "tallScriptGlyphVariant", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "tall", "compact"]);
    TextDecorationSkipSpaces, "textDecorationSkipSpaces", true, false,
        SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none", "all"], groups: &[&["start"], &["end"]] };
    CaretColor, "caretColor", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto", "currentcolor"]);
    CaretShape, "caretShape", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "bar", "block", "underscore"]);
    CaretWidth, "caretWidth", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    CaretHeight, "caretHeight", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    CaretCornerRadius, "caretCornerRadius", true, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    SelectionHighlightHeight, "selectionHighlightHeight", true, false,
        SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "glyphs", "tallest-glyph", "line", "line-from-top",
        "line-to-bottom", "strut"]);
    SelectionHighlightWidth, "selectionHighlightWidth", true, false,
        SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "glyphs", "widest-line"]);
    TickMarks, "tickMarks", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: true, keywords: &["auto"] };
    TickMarkSide, "tickMarkSide", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "before", "after", "both"]);
    MinInteractiveSize, "minInteractiveSize", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    PathData, "pathData", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Shape { kind: ShapeKind::Path, keywords: &["none"] };
    VectorViewBox, "vectorViewBox", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Shape { kind: ShapeKind::Rectangle, keywords: &["none"] };
    StrokeAlignment, "strokeAlignment", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: -1.0, max: 1.0, integer: false, keywords: &[] };
    StrokeWaveAmplitude, "strokeWaveAmplitude", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    StrokeWaveLength, "strokeWaveLength", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    EdgeCutoutEdge, "edgeCutoutEdge", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "top", "right", "bottom", "left"]);
    EdgeCutoutCenter, "edgeCutoutCenter", false, false, SimpleInitial::Percent(50.0),
        SimpleValue::Length { negative: true, percent: true, keywords: &[] };
    EdgeCutoutRadius, "edgeCutoutRadius", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    EdgeCutoutMargin, "edgeCutoutMargin", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    EdgeCutoutFilletRadius, "edgeCutoutFilletRadius", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    EdgeCutoutOffset, "edgeCutoutOffset", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    RepeatedCopyOffsetX, "repeatedCopyOffsetX", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    RepeatedCopyOffsetY, "repeatedCopyOffsetY", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    RepeatedCopyScale, "repeatedCopyScale", false, false, SimpleInitial::Number(1.0),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &[] };
    RepeatedCopyTurn, "repeatedCopyTurn", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    RepeatedCopyRedStep, "repeatedCopyRedStep", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: -1.0, max: 1.0, integer: false, keywords: &[] };
    RepeatedCopyGreenStep, "repeatedCopyGreenStep", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: -1.0, max: 1.0, integer: false, keywords: &[] };
    RepeatedCopyBlueStep, "repeatedCopyBlueStep", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: -1.0, max: 1.0, integer: false, keywords: &[] };
    RepeatedCopyOpacityStep, "repeatedCopyOpacityStep", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: -1.0, max: 1.0, integer: false, keywords: &[] };
    RepeatedCopyColor, "repeatedCopyColor", false, false, SimpleInitial::Color("#ffffff"),
        SimpleValue::Color(&[]);
    RepeatedCopyDelay, "repeatedCopyDelay", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    BorderTopLeftRadiusY, "borderTopLeftRadiusY", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    BorderTopRightRadiusY, "borderTopRightRadiusY", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    BorderBottomRightRadiusY, "borderBottomRightRadiusY", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    BorderBottomLeftRadiusY, "borderBottomLeftRadiusY", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: true, keywords: &["auto"] };
    SurfaceReflection, "surfaceReflection", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none"]);
    SurfaceRelief, "surfaceRelief", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none"]);
    SurfaceLightingBlend, "surfaceLightingBlend", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity", "plus"]);
    PopoverArrowWidth, "popoverArrowWidth", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    PopoverArrowHeight, "popoverArrowHeight", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    PopoverArrowOffset, "popoverArrowOffset", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    PlacementMarginTop, "placementMarginTop", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    PlacementMarginBottom, "placementMarginBottom", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    PlacementMarginLeft, "placementMarginLeft", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    PlacementMarginRight, "placementMarginRight", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    TickMarkPositions, "tickMarkPositions", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto"]);
    MajorTickMarks, "majorTickMarks", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: true, keywords: &[] };
    MaterialUnionDistance, "materialUnionDistance", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    DynamicRangeHeadroom, "dynamicRangeHeadroom", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 1.0, max: f64::MAX, integer: false, keywords: &["auto"] };
    ToneMapping, "toneMapping", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "when-supported"]);
    ListMarkerFormat, "listMarkerFormat", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto"]);
    FontLeading, "fontLeading", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: true, percent: false, keywords: &["auto", "none", "below", "tight", "standard", "loose"] };
    SymbolScale, "symbolScale", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "small", "medium", "large"]);
    SymbolColorRenderingMode, "symbolColorRenderingMode", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "flat", "gradient"]);
    SymbolVariableValueMode, "symbolVariableValueMode", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "color", "draw"]);
    MaterialActivity, "materialActivity", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "match-window", "active", "inactive"]);
    MaterialEmphasis, "materialEmphasis", false, false, SimpleInitial::Keyword("normal"),
        SimpleValue::Keywords(&["normal", "emphasized"]);
    SurfaceMaterialSystem, "surfaceMaterialSystem", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "ios"]);
    ImageMinification, "imageMinification", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "smooth", "pixelated", "mipmap"]);
    ImageMinificationBias, "imageMinificationBias", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    EdgeAntialiasing, "edgeAntialiasing", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &["auto", "none"], groups: &[&["top"], &["right"], &["bottom"], &["left"]] };
    GlyphHinting, "glyphHinting", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "slight", "medium", "full"]);
    GlyphPlacement, "glyphPlacement", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "subpixel", "pixel", "free", "row-under"]);
    LensFocusOffsetX, "lensFocusOffsetX", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    LensFocusOffsetY, "lensFocusOffsetY", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    LayoutQuarterTurns, "layoutQuarterTurns", false, true, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: 0.0, max: 3.0, integer: true, keywords: &[] };
    TruncationTighteningLimit, "truncationTighteningLimit", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1.0, integer: false, keywords: &["auto"] };
    BaselineGroupPosition, "baselineGroupPosition", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "top", "center", "bottom"]);
    BaselineChild, "baselineChild", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: true, keywords: &["auto", "none"] };
    ShadowOutline, "shadowOutline", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Shape { kind: ShapeKind::Path, keywords: &["none"] };
    CornerRadiusBasis, "cornerRadiusBasis", false, false, SimpleInitial::Keyword("axis"),
        SimpleValue::Keywords(&["axis", "short-side"]);
    FlexShareRounding, "flexShareRounding", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "device-pixel"]);
    WidthStep, "widthStep", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    HeightStep, "heightStep", false, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    TextWidthMeasure, "textWidthMeasure", false, true, SimpleInitial::Keyword("advance"),
        SimpleValue::Keywords(&["advance", "ink", "ink-shifted"]);
    TextBackgroundSpreadTop, "textBackgroundSpreadTop", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    TextBackgroundSpreadBottom, "textBackgroundSpreadBottom", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    TextBackgroundSpreadStart, "textBackgroundSpreadStart", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    TextBackgroundSpreadEnd, "textBackgroundSpreadEnd", false, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    TextBackgroundJoin, "textBackgroundJoin", false, false, SimpleInitial::Keyword("separate"),
        SimpleValue::Keywords(&["separate", "merged"]);
    TextBackgroundHeight, "textBackgroundHeight", false, false, SimpleInitial::Keyword("glyphs"),
        SimpleValue::Keywords(&["glyphs", "line"]);
    TextFitStep, "textFitStep", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    TextFitSizes, "textFitSizes", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Text(&["auto"]);
    CaretLayer, "caretLayer", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "above-text", "below-text"]);
    CaretOffsetX, "caretOffsetX", true, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    CaretOffsetY, "caretOffsetY", true, false, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: true, percent: false, keywords: &[] };
    CaretAspectRatio, "caretAspectRatio", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: f64::MIN_POSITIVE, max: f64::MAX, integer: false, keywords: &["auto"] };
    FontFallback, "fontFallback", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
    FallbackFontSpacing, "fallbackFontSpacing", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
    RowStripeColor, "rowStripeColor", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Color(&["none", "auto"]);
    TextScale, "textScale", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false,
        keywords: &["auto", "secondary"] };
    CornerFillColor, "cornerFillColor", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Color(&["none", "currentcolor"]);
    TrackGap, "trackGap", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "thumb"]);
    BorderDashLength, "borderDashLength", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    BorderDashGap, "borderDashGap", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    ParagraphSpacingBefore, "paragraphSpacingBefore", true, true, SimpleInitial::Px(0.0),
        SimpleValue::Length { negative: false, percent: false, keywords: &[] };
    ScrollEdgeLine, "scrollEdgeLine", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Groups { single: &["none"], groups: &[&["top"], &["bottom"], &["start"], &["end"]] };
    ScrollbarThickness, "scrollbarThickness", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Length { negative: false, percent: false, keywords: &["auto"] };
    BlurRamp, "blurRamp", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Text(&["none"]);
    TextExclusion, "textExclusion", false, true, SimpleInitial::Keyword("none"),
        SimpleValue::Shape { kind: ShapeKind::Path, keywords: &["none"] };
    LineHeightMode, "lineHeightMode", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "fixed", "minimum", "per-line", "tight", "between"]);
    ContentHuggingX, "contentHuggingX", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: false, keywords: &["auto"] };
    ContentHuggingY, "contentHuggingY", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: false, keywords: &["auto"] };
    ContentResistanceX, "contentResistanceX", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: false, keywords: &["auto"] };
    ContentResistanceY, "contentResistanceY", false, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Number { min: 0.0, max: 1000.0, integer: false, keywords: &["auto"] };
    TopLayerScope, "topLayerScope", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "painted"]);
    ElevationUnderBox, "elevationUnderBox", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "band", "whole"]);
    GlyphAdvanceRounding, "glyphAdvanceRounding", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "device-pixel", "whole"]);
    FontMetricsRounding, "fontMetricsRounding", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "whole", "line", "line-from-bottom"]);
    TextWidthRounding, "textWidthRounding", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "device-pixel", "whole"]);
    ShrinkOrder, "shrinkOrder", false, true, SimpleInitial::Keyword("together"),
        SimpleValue::Keywords(&["together", "last-first"]);
    LetterSpacingEdges, "letterSpacingEdges", true, true, SimpleInitial::Keyword("keep"),
        SimpleValue::Keywords(&["keep", "trim"]);
    ActivityOffset, "activityOffset", false, false, SimpleInitial::Number(0.0), UNIT_INTERVAL;
    SelectionHandles, "selectionHandles", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "drops", "pins"]);
    SelectionHandleColor, "selectionHandleColor", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Color(&["auto", "currentcolor"]);
    FontAscentOverride, "fontAscentOverride", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false, keywords: &["normal"] };
    FontDescentOverride, "fontDescentOverride", true, true, SimpleInitial::Keyword("normal"),
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: false, keywords: &["normal"] };
    FontTracking, "fontTracking", true, true, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none"]);
}

// The lookup is a binary search, so a row out of the order of `StyleProperty` does not build.
const _: () = {
    let mut row = 1;
    while row < SIMPLE_STYLES.len() {
        assert!(
            (SIMPLE_STYLES[row - 1].property as usize) < (SIMPLE_STYLES[row].property as usize),
            "a row of the simple style table is out of the order of StyleProperty"
        );
        row += 1;
    }
};

#[cfg(test)]
mod tests;
