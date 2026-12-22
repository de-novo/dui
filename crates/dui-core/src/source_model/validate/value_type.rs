//! The kind of value each property takes.

use crate::source_model::property::StyleProperty;

/// What a property accepts besides `inherit` and unresolved values.
#[derive(Clone, Copy)]
pub(super) enum ValueType {
    Scalar(Scalar),
    Tracks,
    GridAreas,
    GridLineStart,
    GridLineEnd,
    GridSpan,
    Transforms,
    FillLayers,
    ForegroundLayers,
    MaskLayers,
    Filters,
    ListImage,
    BorderShape,
    ClipShape,
    OffsetPath,
    WrapShape,
    ImageCrop,
    ImageSlice,
    ScrollbarColor,
    FontFeatures,
    FontVariationAxes,
    NineSlice,
    Reflection,
    DashPattern,
    TextShadows,
    BorderSpacing,
    Position,
    BackgroundClip,
    TextDecorationLine,
    UnderlinePosition,
}

/// A single length, number, color or keyword.
#[derive(Clone, Copy)]
pub(super) struct Scalar {
    pub(super) length: bool,
    pub(super) number: bool,
    pub(super) color: bool,
    /// `None` when the keywords are an open set.
    pub(super) keywords: Option<&'static [&'static str]>,
}

impl Scalar {
    const ANY_KEYWORD: Self = Self {
        length: false,
        number: false,
        color: false,
        keywords: None,
    };

    const fn of(keywords: &'static [&'static str]) -> Self {
        Self {
            keywords: Some(keywords),
            ..Self::ANY_KEYWORD
        }
    }
}

const fn keywords(keywords: &'static [&'static str]) -> ValueType {
    ValueType::Scalar(Scalar::of(keywords))
}

const fn length(keywords: &'static [&'static str]) -> ValueType {
    ValueType::Scalar(Scalar {
        length: true,
        ..Scalar::of(keywords)
    })
}

const fn number(keywords: &'static [&'static str]) -> ValueType {
    ValueType::Scalar(Scalar {
        number: true,
        ..Scalar::of(keywords)
    })
}

const fn length_or_number(keywords: &'static [&'static str]) -> ValueType {
    ValueType::Scalar(Scalar {
        length: true,
        number: true,
        ..Scalar::of(keywords)
    })
}

const fn color(keywords: &'static [&'static str]) -> ValueType {
    ValueType::Scalar(Scalar {
        color: true,
        ..Scalar::of(keywords)
    })
}

// CSS Sizing 3 §4.1: `max-content` and `min-content` are the intrinsic
// size constraints; like `fit` (fit-content) they size the box from its
// content rather than the containing block.
const SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content"];
// CSS Box Sizing: `none` is the initial value of the maximum sizes and means no limit.
const MAX_SIZE: &[&str] = &["auto", "fill", "fit", "max-content", "min-content", "none"];

impl ValueType {
    /// The type of every property that is not a simple style, one row each.
    pub(super) fn of(property: StyleProperty) -> Self {
        use StyleProperty as P;
        match property {
            P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows => {
                Self::Tracks
            }
            P::GridTemplateAreas => Self::GridAreas,
            P::GridColumnStart | P::GridRowStart => Self::GridLineStart,
            P::GridColumnEnd | P::GridRowEnd => Self::GridLineEnd,
            P::GridColumnSpan | P::GridRowSpan => Self::GridSpan,
            P::Transform => Self::Transforms,
            P::FillLayers => Self::FillLayers,
            P::ForegroundLayers => Self::ForegroundLayers,
            P::MaskLayers => Self::MaskLayers,
            P::Filter => Self::Filters,
            P::ListStyleImage => Self::ListImage,
            P::BoxShape => Self::BorderShape,
            P::ClipShape => Self::ClipShape,
            P::OffsetPath => Self::OffsetPath,
            P::WrapShape => Self::WrapShape,
            P::ImageCrop => Self::ImageCrop,
            P::ImageSlice => Self::ImageSlice,
            P::ScrollbarColor => Self::ScrollbarColor,
            P::FontFeatures => Self::FontFeatures,
            P::FontVariationAxes => Self::FontVariationAxes,
            P::BorderImage | P::MaskBorder => Self::NineSlice,
            P::Reflection => Self::Reflection,
            P::StrokeDashArray => Self::DashPattern,
            P::TextShadow => Self::TextShadows,
            P::BorderSpacing => Self::BorderSpacing,
            P::ReplacedContentPosition => Self::Position,
            P::BackgroundClip => Self::BackgroundClip,
            P::TextDecorationLine => Self::TextDecorationLine,
            P::TextUnderlinePosition => Self::UnderlinePosition,
            P::Display => keywords(&[
                "grid",
                "flex",
                "inline-flex",
                "block",
                "inline",
                "inline-block",
                "inline-grid",
                "flow-root",
                "contents",
                "table",
                "inline-table",
                "table-cell",
                "table-row",
                "table-row-group",
                "table-header-group",
                "table-footer-group",
                "table-column",
                "table-column-group",
                "table-caption",
                "list-item",
                "none",
            ]),
            P::OverflowX | P::OverflowY => {
                keywords(&["auto", "scroll", "hidden", "clip", "visible"])
            }
            P::Appearance => keywords(&["none", "auto", "textfield", "menulist", "button"]),
            P::Visibility => keywords(&["visible", "hidden", "collapse"]),
            P::TabSize => length_or_number(&[]),
            P::TextIndent => length(&[]),
            P::LineBreakStrategy => keywords(&["greedy", "balance", "pretty"]),
            P::ScrollbarWidth => keywords(&["auto", "thin", "none"]),
            P::ScrollbarGutter => keywords(&["auto", "stable", "stable both-edges"]),
            P::FieldSizing => keywords(&["fixed", "content"]),
            P::Zoom => number(&[]),
            P::ReplacedContentFit => keywords(&["fill", "contain", "cover", "none", "scale-down"]),
            // CSS Lists 3: counter-style names are open-ended custom idents, so the keyword
            // set cannot be closed; `none` is the layout-relevant absence of a marker.
            P::ListStyleType => Self::Scalar(Scalar::ANY_KEYWORD),
            P::ListStylePosition => keywords(&["inside", "outside"]),
            P::GridColumnMinimum => length(&["single"]),
            P::ColumnCount => number(&["auto"]),
            P::ColumnWidth => length(&["auto"]),
            P::ColumnFill => keywords(&["auto", "balance", "balance-all"]),
            P::ColumnSpan => keywords(&["none", "all"]),
            P::BreakInside => keywords(&[
                "auto",
                "avoid",
                "avoid-page",
                "avoid-column",
                "avoid-region",
            ]),
            P::Position => keywords(&["static", "relative", "absolute", "fixed", "sticky"]),
            P::Top | P::Right | P::Bottom | P::Left => length(&["auto"]),
            P::ZIndex => number(&["auto"]),
            P::DotColor | P::ShadowColor => color(&[]),
            P::BoxShadow => Self::Scalar(Scalar::ANY_KEYWORD),
            P::DotRadius
            | P::TileWidth
            | P::TileHeight
            | P::ShadowX
            | P::ShadowY
            | P::ShadowBlur
            | P::ShadowSpread
            | P::BorderTopLeftRadius
            | P::BorderTopRightRadius
            | P::BorderBottomRightRadius
            | P::BorderBottomLeftRadius => length(&[]),
            P::Direction => {
                keywords(&["row", "column", "row-reverse", "column-reverse", "overlay"])
            }
            P::AlignItems => keywords(&["start", "center", "end", "stretch", "baseline"]),
            P::JustifyContent => keywords(&[
                "start",
                "center",
                "end",
                "stretch",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
            P::JustifyItems => keywords(&["start", "center", "end", "stretch", "baseline"]),
            P::JustifySelf | P::AlignSelf => keywords(&[
                "auto",
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "anchorCenter",
            ]),
            P::AlignContent => keywords(&[
                "start",
                "center",
                "end",
                "stretch",
                "baseline",
                "spaceBetween",
                "spaceAround",
                "spaceEvenly",
            ]),
            P::Wrap => keywords(&[
                "wrap",
                "nowrap",
                "wrap-reverse",
                "balance",
                "balance-reverse",
            ]),
            P::Shrink | P::Order | P::Grow | P::Opacity | P::FontWeight => number(&[]),
            P::FlexBasis => length(&[
                "auto",
                "min-content",
                "max-content",
                "content",
                "fit-content",
            ]),
            P::RowGap
            | P::ColumnGap
            | P::Gap
            | P::PaddingTop
            | P::PaddingBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::BorderRadius
            | P::BorderWidth
            | P::TransformOriginX
            | P::TransformOriginY
            | P::LineSpacing => length(&[]),
            P::LetterSpacing | P::WordSpacing => length(&["normal"]),
            P::MarginTop | P::MarginBottom | P::MarginStart | P::MarginEnd => length(&["auto"]),
            P::Width | P::Height | P::MinWidth | P::MinHeight => length(SIZE),
            P::MaxWidth | P::MaxHeight => length(MAX_SIZE),
            P::AspectRatio => number(&["auto"]),
            P::Color | P::Background | P::BorderColor => color(&[]),
            P::FontFamily => Self::Scalar(Scalar::ANY_KEYWORD),
            P::FontSize => length(&[
                "xx-small",
                "x-small",
                "small",
                "medium",
                "large",
                "x-large",
                "xx-large",
                "xxx-large",
                "smaller",
                "larger",
            ]),
            P::FontStyle => keywords(&["normal", "italic"]),
            P::LineHeight => length_or_number(&["normal"]),
            P::TextDecorationColor => color(&[]),
            P::TextDecorationStyle => keywords(&["solid", "double", "dotted", "dashed", "wavy"]),
            P::TextDecorationThickness => length(&[]),
            P::TextUnderlineOffset => length(&["auto"]),
            P::TextDecorationSkipInk => keywords(&["auto", "none", "all"]),
            P::BorderCollapse => keywords(&["collapse", "separate"]),
            P::CaptionSide => keywords(&["top", "bottom"]),
            P::TableLayout => keywords(&["auto", "fixed"]),
            P::WordBreak => keywords(&["normal", "break-all", "keep-all", "break-word"]),
            P::OverflowWrap => keywords(&["normal", "break-word", "anywhere"]),
            P::VerticalAlign => length(&[
                "baseline",
                "top",
                "middle",
                "bottom",
                "text-top",
                "text-bottom",
                "sub",
                "super",
                "baseline-middle",
            ]),
            P::TextTransform => keywords(&["none", "uppercase", "lowercase", "capitalize"]),
            P::WhiteSpace => keywords(&[
                "normal",
                "pre",
                "nowrap",
                "pre-wrap",
                "pre-line",
                "break-spaces",
            ]),
            P::BorderStyle
            | P::BorderTopStyle
            | P::BorderRightStyle
            | P::BorderBottomStyle
            | P::BorderLeftStyle => keywords(&[
                "none", "hidden", "dotted", "dashed", "solid", "double", "groove", "ridge",
                "inset", "outset",
            ]),
            P::BorderTopWidth
            | P::BorderRightWidth
            | P::BorderBottomWidth
            | P::BorderLeftWidth
            | P::BackdropBlur => length(&[]),
            P::BorderTopColor | P::BorderRightColor | P::BorderBottomColor | P::BorderLeftColor => {
                color(&[])
            }
            P::OutlineColor => color(&[]),
            P::OutlineStyle => keywords(&[
                "auto", "none", "dotted", "dashed", "solid", "double", "groove", "ridge", "inset",
                "outset",
            ]),
            P::OutlineWidth => length(&[]),
            P::OutlineOffset => length(&[]),
            P::TextAlign => keywords(&[
                "start",
                "center",
                "end",
                "justify",
                "left",
                "right",
                "-webkit-left",
                "-webkit-center",
                "-webkit-right",
            ]),
            P::Float => keywords(&["left", "right", "none", "inline-start", "inline-end"]),
            P::Clear => keywords(&[
                "left",
                "right",
                "both",
                "none",
                "inline-start",
                "inline-end",
            ]),
            P::WritingDirection => keywords(&["ltr", "rtl"]),
            P::ColorScheme => keywords(&["normal", "light", "dark"]),
            P::BoxSizing => keywords(&["content-box", "border-box"]),
            P::Isolation => keywords(&["auto", "isolate"]),
            P::FontOpticalSize => length(&["auto"]),
            P::GridAutoFlow => keywords(&["row", "column"]),
            P::ContainerType => keywords(&["normal", "size", "inline-size"]),
            // CSS Overflow 4 §max-lines: only positive integers; `none` is the absence of a limit.
            P::MaxLines => number(&["none"]),
            // CSS Overflow 4 §block-ellipsis. A custom string is not modeled yet.
            P::BlockEllipsis => keywords(&["ellipsis", "no-ellipsis"]),
            // SVG 2 §13.2 <paint>: a solid color, the `none` absence of paint, or the
            // `currentcolor` keyword the expansion resolves against the element's own color.
            // Paint servers and context paints never enter the scalar model as keywords.
            P::FillPaint | P::StrokePaint => color(&["none", "currentcolor"]),
            P::FillOpacity | P::StrokeOpacity => number(&[]),
            // SVG 2 §13.5.3: lengths only; unitless numbers convert to absolute user-unit
            // lengths at computed-value time, so no number form remains in the model.
            P::StrokeWidth | P::StrokeDashOffset => length(&[]),
            P::StrokeLineCap => keywords(&["butt", "round", "square"]),
            P::StrokeLineJoin => keywords(&["miter", "round", "bevel"]),
            P::StrokeMiterlimit => number(&[]),
            // CSS Overflow 3 §text-overflow. Strings and two-edge lists are valid input
            // but need glyph coverage or an edge-pair representation, so they stay unresolved.
            P::InlineTruncation => keywords(&["clip", "ellipsis"]),
            simple_style_properties!() => {
                unreachable!("simple styles carry their own value type")
            }
        }
    }
}
