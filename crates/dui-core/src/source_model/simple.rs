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

use super::clip_shape::ClipShape;
use super::length::LengthUnit;
use super::property::StyleProperty;
use super::tree::StyleDeclaration;
use super::value::StyleValue;

/// The value space of one simple style property. `Unresolved` and the explicit keyword
/// `inherit` are accepted for every property and are not repeated here.
#[derive(Clone, Copy, Debug)]
pub enum SimpleValue {
    /// One keyword of a closed set.
    Keywords(&'static [&'static str]),
    /// A color, or one of the listed keywords.
    Color(&'static [&'static str]),
    /// A finite number within inclusive bounds, or one of the listed keywords.
    Number {
        min: f64,
        max: f64,
        integer: bool,
        keywords: &'static [&'static str],
    },
    /// A length or length expression, or one of the listed keywords.
    Length {
        negative: bool,
        percent: bool,
        keywords: &'static [&'static str],
    },
    /// One of the `single` keywords, or at most one keyword of each group, at least one in
    /// all, separated by single spaces and in group order.
    Groups {
        single: &'static [&'static str],
        groups: &'static [&'static [&'static str]],
    },
    /// One of the listed keywords, or a list of tab stops in the grammar of
    /// [`super::parse_tab_stops`].
    TabStops(&'static [&'static str]),
    /// One of the listed keywords, or a text in double quotes. The quotes keep a text such
    /// as `"none"` apart from the keyword.
    Text(&'static [&'static str]),
    /// One of the listed keywords, or a same-document element reference written `#id`. The
    /// leading `#` keeps a reference apart from every keyword.
    Reference(&'static [&'static str]),
    /// One of the listed keywords, or author-chosen names that each start with `--`. With
    /// `list`, several names may be separated by `, `.
    Names {
        keywords: &'static [&'static str],
        list: bool,
    },
    /// One of the `single` keywords, or entries separated by `, `. Each entry matches one of
    /// the `entries` group sets as [`SimpleValue::Groups`] does.
    Sequence {
        single: &'static [&'static str],
        entries: &'static [&'static [&'static [&'static str]]],
    },
    /// A whole number, a step from the inherited number written `add(<whole number>)`, or one
    /// of the listed keywords.
    Level(&'static [&'static str]),
    /// Up to this many whole numbers above zero, each of which may be `auto`, separated by
    /// single spaces.
    Counts(usize),
    /// One shape of the listed kind in user units, as a clip shape list of one entry with
    /// no reference box, or one of the listed keywords.
    Shape {
        kind: ShapeKind,
        keywords: &'static [&'static str],
    },
}

/// The kind of shape a [`SimpleValue::Shape`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// `path()`: an outline.
    Path,
    /// `xywh()` without rounded corners: a rectangle.
    Rectangle,
}

impl ShapeKind {
    fn holds(self, value: &StyleValue) -> bool {
        let StyleValue::ClipShape { clips } = value else {
            return false;
        };
        let [clip] = clips.as_slice() else {
            return false;
        };
        clip.reference_box.is_none()
            && match (self, &clip.shape) {
                (ShapeKind::Path, ClipShape::Path(_)) => true,
                (ShapeKind::Rectangle, ClipShape::Xywh(rect)) => rect.xywh.round.is_none(),
                (
                    ShapeKind::Path | ShapeKind::Rectangle,
                    ClipShape::Inset(_)
                    | ClipShape::Xywh(_)
                    | ClipShape::Rect(_)
                    | ClipShape::Circle(_)
                    | ClipShape::Ellipse(_)
                    | ClipShape::Polygon(_)
                    | ClipShape::Box(_)
                    | ClipShape::Path(_)
                    | ClipShape::BoxPath(_)
                    | ClipShape::Ray(_),
                ) => false,
            }
    }
}

/// The value a simple style has when no source sets it.
#[derive(Clone, Copy, Debug)]
pub enum SimpleInitial {
    Keyword(&'static str),
    Color(&'static str),
    Number(f64),
    Px(f64),
    Percent(f64),
}

/// The longest quoted text a simple style keeps.
const MAX_TEXT_BYTES: usize = 256;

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

impl SimpleValue {
    /// The keywords accepted as a whole value.
    pub fn keywords(&self) -> &'static [&'static str] {
        match *self {
            SimpleValue::Keywords(keywords)
            | SimpleValue::Color(keywords)
            | SimpleValue::Number { keywords, .. }
            | SimpleValue::Length { keywords, .. }
            | SimpleValue::Text(keywords)
            | SimpleValue::TabStops(keywords)
            | SimpleValue::Level(keywords)
            | SimpleValue::Reference(keywords)
            | SimpleValue::Shape { keywords, .. }
            | SimpleValue::Names { keywords, .. }
            | SimpleValue::Groups {
                single: keywords, ..
            }
            | SimpleValue::Sequence {
                single: keywords, ..
            } => keywords,
            SimpleValue::Counts(_) => &["auto"],
        }
    }
}

fn accepts_counts(value: &str, most: usize) -> bool {
    let digits = |part: &str| part.len() < 5 && part.bytes().all(|byte| byte.is_ascii_digit());
    let count = |part: &str| part == "auto" || digits(part) && !part.starts_with('0');
    !value.is_empty()
        && value.split(' ').count() <= most
        && value.split(' ').all(|part| !part.is_empty() && count(part))
}

/// The step of a level `add(<whole number>)` ([`SimpleValue::Level`]).
pub fn level_step(value: &str) -> Option<i32> {
    let step = value.strip_prefix("add(")?.strip_suffix(')')?;
    step.parse()
        .ok()
        .filter(|number: &i32| number.to_string() == step)
}

fn accepts_groups(value: &str, groups: &[&[&str]]) -> bool {
    let mut groups = groups.iter();
    value
        .split(' ')
        .all(|word| groups.any(|group| group.contains(&word)))
}

/// A same-document element reference `#id`. The id is one token: no white space, quotes
/// or parentheses, so it can be written back as `url(#id)` unchanged.
pub fn element_reference_id(value: &str) -> Option<&str> {
    value.strip_prefix('#').filter(|id| {
        !id.is_empty()
            && id.len() <= MAX_TEXT_BYTES
            && !id.contains(|c: char| {
                c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '(' | ')' | '\\')
            })
    })
}

fn accepts_names(value: &str, list: bool) -> bool {
    let mut names = value.split(", ");
    let valid = |name: &str| {
        name.strip_prefix("--").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii())
        })
    };
    let first = names.next().is_some_and(valid);
    first && (list || names.next().is_none()) && names.all(valid) && value.len() <= MAX_TEXT_BYTES
}

fn accepts_text(value: &str) -> bool {
    value.len() <= MAX_TEXT_BYTES
        && value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .is_some_and(|text| {
                !text.is_empty() && !text.contains(|c: char| c == '"' || c.is_control())
            })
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

/// Whether `property` is a simple style that the shared layout does not apply to boxes or
/// text yet. A value other than the initial one may then move or size something, so no
/// reader may call the geometry around it proven.
pub fn layout_pending(property: StyleProperty) -> bool {
    use StyleProperty as P;
    property.simple().is_some_and(|style| style.affects_geometry)
        // The shared layout applies these.
        && !matches!(
            property,
            P::TextAlignLast
                | P::GlyphScaleX
                | P::TextWidthBasis
                | P::TruncationTighteningLimit
                | P::TextFitStep
                | P::TextFitSizes
                | P::TextExclusion
                | P::TextWidthMeasure
                | P::PlacementMarginTop
                | P::PlacementMarginBottom
                | P::PlacementMarginLeft
                | P::PlacementMarginRight
                | P::GlyphAdvanceRounding
                | P::TextWidthRounding
                | P::LetterSpacingEdges
                | P::FontExtentPadding
                | P::SubtreeFit
                | P::MinLines
                | P::MinLineBoxHeight
                | P::MaxLineBoxHeight
                | P::LineHeightMultiple
                | P::LineStrutFontFamily
                | P::LineStrutFontSize
                | P::LineStrutFontWeight
                | P::LineStrutFontStyle
                | P::LineStrutLineHeight
                | P::LineStrutLeading
                | P::LineStrutLeadingDistribution
                | P::LineStrutMode
                | P::BalancedLineCount
                | P::WillChange
                | P::InitialScrollTarget
                | P::InitialScrollPosition
                | P::ScrollSnapType
                | P::ScrollSnapAlign
                | P::ScrollPaddingTop
                | P::ScrollPaddingRight
                | P::ScrollPaddingBottom
                | P::ScrollPaddingLeft
                | P::ScrollMarginTop
                | P::ScrollMarginRight
                | P::ScrollMarginBottom
                | P::ScrollMarginLeft
                | P::AnchorName
                | P::AnchorScope
                | P::PlacementAnchor
                | P::PlacementArea
                | P::PlacementFallbacks
                | P::PlacementFallbackOrder
                | P::TopLayer
                | P::ContainedIntrinsicWidth
                | P::ContainedIntrinsicHeight
                | P::MarginTrim
                | P::PlacementVisibility
                | P::SafeAreaInsets
                | P::EdgeConstraint
                | P::AnchorPlacement
                | P::MaxItemsPerLine
                | P::WidthStep
                | P::HeightStep
                | P::LayoutQuarterTurns
                | P::BaselineChild
                | P::BaselineGroupPosition
                | P::FittingAlternative
                | P::SlotPlacement
                | P::ScrollbarPlacement
                | P::ScrollbarThickness
                | P::DepthAlignment
                | P::OpticalInsetTop
                | P::OpticalInsetBottom
                | P::OpticalInsetStart
                | P::OpticalInsetEnd
                | P::TextMask
                | P::HyphenationCharacter
                | P::LineBreakStrictness
                | P::LeadingDistribution
                | P::ParagraphSpacing
                | P::ParagraphSpacingBefore
                | P::FontLeading
                | P::FallbackFontSpacing
                | P::TextScale
                | P::ListMarkerFormat
                | P::SymbolScale
                | P::TextBoxTrim
                | P::TextSpacingTrim
                | P::ImageOrientation
                | P::ImageResolution
                // Paint transforms of a motion path.
                | P::OffsetDistance
                | P::OffsetRotateMode
                | P::OffsetRotateAngle
                | P::OffsetAnchorX
                | P::OffsetAnchorY
                | P::OffsetPositionX
                | P::OffsetPositionY
                | P::TextEmphasisMark
                | P::TextEmphasisPosition
                | P::TruncationPosition
                | P::FirstBaselineOffset
                | P::LastBaselineOffset
                | P::BidiMode
                // Drop caps; what layout cannot place is reported on the letter's box.
                | P::InitialLetterSize
                | P::InitialLetterSink
                | P::ListMarkerGap
                | P::ListMarkerSize
                | P::SpacePriority
                | P::HyphenationLimits
                | P::ContentLanguage
                | P::RubyAlign
                | P::TextFit
                | P::TextFitMinimumSize
                | P::TextFitMaximumSize
                | P::RubyOverhang
                | P::TruncationTightening
                | P::FixedGlyphAdvance
                | P::FontSizeAdjust
                | P::FontSizeAdjustMetric
                // Drawn over the end corner. It takes no space.
                | P::ResizeHandle
        )
        // Vector drawings apply these. They do not reach a box or its text.
        && !matches!(
            property,
            P::TextAnchor
                | P::DominantBaseline
                | P::AlignmentBaseline
                | P::ShapeX
                | P::ShapeY
                | P::ShapeCenterX
                | P::ShapeCenterY
                | P::ShapeRadius
                | P::ShapeRadiusX
                | P::ShapeRadiusY
                | P::TransformReferenceBox
        )
}

/// Whether the shared layout does not apply this style yet. Some properties are applied for
/// a part of their values.
pub fn layout_pending_style(style: &StyleDeclaration) -> bool {
    use StyleProperty as P;
    if !layout_pending(style.property) {
        return false;
    }
    let StyleValue::Keyword { value } = &style.value else {
        return true;
    };
    match style.property {
        P::TextJustify => value.contains("no-compress"),
        // Chrome has neither of these, so their size is not known.
        P::TextAutospace => value
            .split(' ')
            .any(|part| matches!(part, "punctuation" | "replace")),
        P::Containment => value.split(' ').any(|kind| kind == "inline-size"),
        P::ContentVisibility => value == "auto",
        // The layout measurer may divide words in other places than the browser.
        P::Hyphenation => value == "auto",
        // The ink of the font's ideographs is not measured.
        P::TextBoxEdge => value.contains("ideographic-ink"),
        P::RubyPosition => value == "inter-character",
        P::TallScriptGlyphVariant => value == "compact",
        // Rules Chrome does not implement; their initial values change nothing.
        P::HangingPunctuation | P::LineGridSnap => value != "none",
        P::AvoidLineBreakInside => value != "auto",
        // The advances of the substitute marks are not documented.
        P::InvisibleCharacterMarks => value != "none",
        // Stops whose text starts at the stop are laid out; other alignments are not yet.
        P::TabStops => super::tab_stops::parse_tab_stops(value).is_none_or(|stops| {
            stops
                .iter()
                .any(|stop| stop.alignment != super::tab_stops::TabAlignment::Start)
        }),
        _ => true,
    }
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
        SimpleValue::Keywords(&["none", "nearest"]);
    InitialScrollPosition, "initialScrollPosition", false, true,
        SimpleInitial::Keyword("start start"), SimpleValue::Keywords(SCROLL_POSITIONS);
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
        "quaternary-label", "fill", "secondary-fill", "tertiary-fill", "separator"]);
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
        SimpleValue::Keywords(&["end", "start", "middle"]);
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
        SimpleValue::Keywords(&["group", "per-draw", "shadow-apart"]);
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
    ContentRedaction, "contentRedaction", true, false, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "placeholder", "privacy"]);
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
        SimpleValue::Keywords(&["auto", "round", "half-down", "none"]);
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
        groups: &[&["spaces"], &["tabs"], &["line-breaks"], &["controls"]] };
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
        SimpleValue::Keywords(&["auto", "none", "tight", "standard", "loose"]);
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
    ImageMinification, "imageMinification", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "smooth", "pixelated", "mipmap"]);
    ImageMinificationBias, "imageMinificationBias", false, false, SimpleInitial::Number(0.0),
        SimpleValue::Number { min: f64::MIN, max: f64::MAX, integer: false, keywords: &[] };
    EdgeAntialiasing, "edgeAntialiasing", false, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Groups { single: &["auto", "none"], groups: &[&["top"], &["right"], &["bottom"], &["left"]] };
    GlyphHinting, "glyphHinting", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "none", "slight", "medium", "full"]);
    GlyphPlacement, "glyphPlacement", true, false, SimpleInitial::Keyword("auto"),
        SimpleValue::Keywords(&["auto", "subpixel", "pixel"]);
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
        SimpleValue::Number { min: 0.0, max: f64::MAX, integer: true, keywords: &["auto"] };
    ShadowOutline, "shadowOutline", false, false, SimpleInitial::Keyword("none"),
        SimpleValue::Shape { kind: ShapeKind::Path, keywords: &["none"] };
    CornerRadiusBasis, "cornerRadiusBasis", false, false, SimpleInitial::Keyword("axis"),
        SimpleValue::Keywords(&["axis", "short-side"]);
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
        SimpleValue::Keywords(&["auto", "secondary"]);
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
        SimpleValue::Keywords(&["auto", "fixed", "minimum", "per-line", "tight"]);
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
        SimpleValue::Keywords(&["none", "device-pixel"]);
    TextWidthRounding, "textWidthRounding", true, true, SimpleInitial::Keyword("none"),
        SimpleValue::Keywords(&["none", "device-pixel", "whole"]);
    ShrinkOrder, "shrinkOrder", false, true, SimpleInitial::Keyword("together"),
        SimpleValue::Keywords(&["together", "last-first"]);
    LetterSpacingEdges, "letterSpacingEdges", true, true, SimpleInitial::Keyword("keep"),
        SimpleValue::Keywords(&["keep", "trim"]);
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

/// The `will-change` entries that change a frame, in model order: those that make a
/// containing block for positioned descendants or a stacking context (CSS Will Change 1
/// §2.1). Measured in Chrome 159: every entry before `position` contains absolutely and fixed
/// positioned boxes, `position` only absolutely positioned ones.
pub const WILL_CHANGE: &[&[&str]] = &[
    &["transform"],
    &["translate"],
    &["rotate"],
    &["scale"],
    &["perspective"],
    &["transform-style"],
    &["offset-path"],
    &["filter"],
    &["backdrop-filter"],
    &["contain"],
    &["position"],
    &["view-transition-name"],
    &["-webkit-box-reflect"],
    &["opacity"],
    &["isolation"],
    &["mix-blend-mode"],
    &["clip-path"],
    &["mask"],
    &["z-index"],
];

/// A `placementArea` cell span: the vertical, then the horizontal track words of CSS Anchor
/// Positioning 1 §3.1, or the block, then the inline words. Each word picks the start, center or
/// end track of its axis or spans two or all three. Physical and logical words do not mix.
pub const PLACEMENT_AREA: &[&[&str]] = &[
    &[
        "top",
        "center",
        "bottom",
        "span-top",
        "span-bottom",
        "span-all",
        "block-start",
        "block-end",
        "span-block-start",
        "span-block-end",
    ],
    &[
        "left",
        "center",
        "right",
        "span-left",
        "span-right",
        "span-all",
        "inline-start",
        "inline-end",
        "span-inline-start",
        "span-inline-end",
    ],
];

/// The CSS Anchor Positioning 1 §5.1 try tactics: mirror the block axis, the inline axis, swap
/// the axes, mirror the horizontal or the vertical axis.
const TACTICS: &[&str] = &[
    "flip-block",
    "flip-inline",
    "flip-start",
    "flip-x",
    "flip-y",
];

/// The try tactics of one `placementFallbacks` entry. They apply in the written order, which
/// matters once `flip-start` swaps the axes (measured in Chrome 159).
pub const PLACEMENT_TACTICS: &[&[&str]] = &[TACTICS, TACTICS, TACTICS, TACTICS, TACTICS];

/// The horizontal, then vertical alignment of `initialScrollPosition`.
const SCROLL_POSITIONS: &[&str] = &[
    "start start",
    "start center",
    "start end",
    "center start",
    "center center",
    "center end",
    "end start",
    "end center",
    "end end",
];

/// The block-axis, then inline-axis value of `scrollSnapAlign`.
pub const SNAP_ALIGNMENTS: &[&str] = &[
    "none none",
    "none start",
    "none end",
    "none center",
    "start none",
    "start start",
    "start end",
    "start center",
    "end none",
    "end start",
    "end end",
    "end center",
    "center none",
    "center start",
    "center end",
    "center center",
];

/// CSS Scroll Snap 1 §6.1: `auto | <length-percentage [0,∞]>`, percentages of the scrollport.
const SCROLL_PADDING: SimpleValue = SimpleValue::Length {
    negative: false,
    percent: true,
    keywords: &["auto"],
};

/// CSS Scroll Snap 1 §6.2: `<length>`, which may be negative.
const SCROLL_MARGIN: SimpleValue = SimpleValue::Length {
    negative: true,
    percent: false,
    keywords: &[],
};

const SIGNED_LENGTH: SimpleValue = SimpleValue::Length {
    negative: true,
    percent: true,
    keywords: &[],
};

const UNIT_INTERVAL: SimpleValue = SimpleValue::Number {
    min: 0.0,
    max: 1.0,
    integer: false,
    keywords: &[],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_match_their_serialized_names_and_lookup() {
        for row in SIMPLE_STYLES {
            assert_eq!(
                serde_json::to_value(row.property).unwrap(),
                serde_json::Value::String(row.name.into())
            );
            assert_eq!(row.property.simple().unwrap().name, row.name);
        }
        assert!(StyleProperty::Display.simple().is_none());
    }

    #[test]
    fn every_initial_value_is_a_value_of_its_property() {
        for row in SIMPLE_STYLES {
            let length = |value, unit| StyleValue::Length { value, unit };
            let value = match row.initial {
                SimpleInitial::Keyword(value) => StyleValue::Keyword {
                    value: value.into(),
                },
                SimpleInitial::Color(value) => StyleValue::Color {
                    value: value.into(),
                    css: None,
                },
                SimpleInitial::Number(value) => StyleValue::Number { value },
                SimpleInitial::Px(value) => length(value, LengthUnit::Px),
                SimpleInitial::Percent(value) => length(value, LengthUnit::Percent),
            };
            assert!(
                row.accepts(&value) && row.is_initial(&value),
                "{}",
                row.name
            );
        }
    }

    #[test]
    fn grouped_and_quoted_values_have_one_spelling() {
        let accepts = |property: StyleProperty, value: &str| {
            super::super::accepts_style_value(
                property,
                &StyleValue::Keyword {
                    value: value.into(),
                },
            )
        };
        use StyleProperty as P;
        assert!(accepts(P::Containment, "none"));
        assert!(accepts(P::Containment, "inline-size style"));
        for value in [
            "",
            "style layout",
            "none style",
            "size inline-size",
            "layout  style",
        ] {
            assert!(!accepts(P::Containment, value), "{value:?}");
        }
        assert!(accepts(P::InvisibleCharacterMarks, "spaces line-breaks"));
        assert!(!accepts(P::InvisibleCharacterMarks, "tabs spaces"));
        assert!(accepts(P::TextMask, "disc"));
        assert!(accepts(P::TextMask, "\"*\""));
        for value in ["*", "\"", "\"\"", "\"a\"b\"", "\"\n\""] {
            assert!(!accepts(P::TextMask, value), "{value:?}");
        }
        for value in ["auto", "8", "auto 3", "10 auto 4"] {
            assert!(accepts(P::HyphenationLimits, value), "{value:?}");
        }
        for value in ["", "0", "-1", "1.5", "5 2 2 2", "5  2", "05"] {
            assert!(!accepts(P::HyphenationLimits, value), "{value:?}");
        }
    }

    #[test]
    fn values_stay_inside_their_declared_space() {
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.into(),
        };
        let accepts = |property: StyleProperty, value: &StyleValue| {
            super::super::accepts_style_value(property, value)
        };
        assert!(accepts(StyleProperty::FillRule, &keyword("evenodd")));
        assert!(accepts(StyleProperty::FillRule, &keyword("inherit")));
        assert!(!accepts(StyleProperty::FillRule, &keyword("odd")));
        assert!(!accepts(
            StyleProperty::GradientStopOpacity,
            &StyleValue::Number { value: 1.5 }
        ));
        assert!(accepts(
            StyleProperty::TextFillColor,
            &StyleValue::Color {
                value: "#11223300".into(),
                css: None
            }
        ));
        let length = SimpleStyle {
            property: StyleProperty::Width,
            name: "width",
            inherited: false,
            affects_geometry: true,
            initial: SimpleInitial::Px(0.0),
            value: SimpleValue::Length {
                negative: false,
                percent: false,
                keywords: &["none"],
            },
        };
        let px = |value, unit| StyleValue::Length { value, unit };
        assert!(length.accepts(&px(2.0, LengthUnit::Px)));
        assert!(!length.accepts(&px(-2.0, LengthUnit::Px)));
        assert!(!length.accepts(&px(2.0, LengthUnit::Percent)));
        assert!(length.accepts(&keyword("none")));
    }

    #[test]
    fn tab_stops_other_than_start_stops_are_pending() {
        let pending = |value: &str| {
            let text = r#"{"property":"tabStops","value":{"kind":"keyword","value":"VALUE"},"from":{"syntax":"inline","text":"","location":{"file":"a","line":1,"column":1,"start":0,"end":0}}}"#;
            let declaration: StyleDeclaration =
                serde_json::from_str(&text.replace("VALUE", value)).unwrap();
            layout_pending_style(&declaration)
        };
        assert!(!pending("none"));
        assert!(!pending("start 28px, start 56px"));
        assert!(pending("start 28px, end 120px"));
    }

    #[test]
    fn applied_text_rules_leave_only_automatic_hyphenation_pending() {
        use StyleProperty as P;
        for property in [
            P::TextMask,
            P::HyphenationCharacter,
            P::LineBreakStrictness,
            P::LeadingDistribution,
            P::ParagraphSpacing,
            P::TextBoxTrim,
            P::TextEmphasisMark,
            P::TextEmphasisPosition,
            P::TruncationPosition,
            P::FirstBaselineOffset,
            P::LastBaselineOffset,
            P::BidiMode,
        ] {
            assert!(!layout_pending(property), "{property:?}");
        }
        let hyphens = |value: &str| {
            let text = r#"{"property":"hyphenation","value":{"kind":"keyword","value":"VALUE"},"from":{"syntax":"inline","text":"","location":{"file":"a","line":1,"column":1,"start":0,"end":0}}}"#;
            let declaration: StyleDeclaration =
                serde_json::from_str(&text.replace("VALUE", value)).unwrap();
            layout_pending_style(&declaration)
        };
        assert!(hyphens("auto"));
        assert!(!hyphens("manual"));
        assert!(!hyphens("none"));
    }
}
