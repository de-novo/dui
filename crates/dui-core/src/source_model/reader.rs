//! The features a model may need from its reader.

use super::property::StyleProperty;
use super::simple::SIMPLE_STYLES;
use std::collections::BTreeSet;

/// An additive schema-v1 feature a reader may or may not support. Base v1 documents use
/// none of these features; existing strict readers reject documents that carry them.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReaderFeature {
    StyleProperty(StyleProperty),
    SpLength,
    FontRelativeLength,
    ContainerQueryLength,
    TracksValue,
    GridAreasValue,
    GridLineValue,
    TransformsValue,
    LayerNode,
    ElementRole,
    Motion,
    Animation,
    BuiltCssCascade,
    PlaceholderSubject,
    ElementPropSources,
    SubstitutedStyleValue,
    UnresolvedStyleProperty,
    LocalProgram,
    ExpansionEnvironment,
    ScreenLayoutChain,
    /// `Screen.endsAt`.
    ScreenEnd,
    ReplayDeparture,
    /// `Screen.shownState`.
    ScreenShownState,
    /// `Screen.departures`.
    ScreenDepartures,
    FontSizeEvidence,
    RedirectEdge,
    /// `Edge.address`.
    EdgeAddress,
    JustifyContentStretch,
    FlexWrapReverse,
    FlexWrapBalance,
    LengthExpressionValue,
    ListMarker,
    GeneratedBoxes,
    ShadowRoot,
    DocumentAncestry,
    Drawing,
    /// A picture that a program of the app made (`execution`), and a drawing in place of all
    /// its element paints (`replacesElement`).
    ExecutedPicture,
    /// `anchor()` and `anchor-size()` nodes in length expressions.
    AnchorFunction,
    /// `round()` nodes in length expressions.
    RoundFunction,
    /// The keyword `grow` of `tableLayout`.
    TableLayoutGrow,
    /// The keywords that native text and images added: `fit-width` and `fit-height` of
    /// `replacedContentFit`, `text-middle` and `line-middle` of `verticalAlign`,
    /// `auto-phrase` of `wordBreak`, and `row-lanes` and `column-lanes` of `gridAutoFlow`.
    NativeStyleKeyword,
    /// A [`LengthSum`] of several units.
    LengthSum,
    PlatformControl,
    Symbol,
    /// `Element.particles`.
    Particles,
    /// `Element.embeddedDocument`.
    EmbeddedDocument,
    /// The `textSelection` input state and the `highlight` declaration condition.
    TextSelection,
}

/// Reader-declared support for additive schema-v1 features.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReaderCapabilities {
    features: BTreeSet<ReaderFeature>,
}

impl ReaderCapabilities {
    /// The strict base-v1 feature set: none of the additive features.
    pub fn base() -> Self {
        Self::default()
    }

    /// Every additive feature known to this crate.
    pub fn current() -> Self {
        let mut capabilities = Self::base();
        for feature in [
            ReaderFeature::StyleProperty(StyleProperty::OverflowY),
            ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
            ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateAreas),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateRows),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnStart),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnEnd),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnSpan),
            ReaderFeature::StyleProperty(StyleProperty::GridRowStart),
            ReaderFeature::StyleProperty(StyleProperty::GridRowEnd),
            ReaderFeature::StyleProperty(StyleProperty::GridRowSpan),
            ReaderFeature::StyleProperty(StyleProperty::Transform),
            ReaderFeature::StyleProperty(StyleProperty::TransformOriginX),
            ReaderFeature::StyleProperty(StyleProperty::TransformOriginY),
            ReaderFeature::StyleProperty(StyleProperty::Isolation),
            ReaderFeature::StyleProperty(StyleProperty::FontOpticalSize),
            ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
            ReaderFeature::StyleProperty(StyleProperty::ColorScheme),
            ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
            ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
            ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
            ReaderFeature::StyleProperty(StyleProperty::AlignContent),
            ReaderFeature::StyleProperty(StyleProperty::FillLayers),
            ReaderFeature::StyleProperty(StyleProperty::MaskLayers),
            ReaderFeature::StyleProperty(StyleProperty::Filter),
            ReaderFeature::StyleProperty(StyleProperty::BackgroundClip),
            ReaderFeature::StyleProperty(StyleProperty::Visibility),
            ReaderFeature::StyleProperty(StyleProperty::TabSize),
            ReaderFeature::StyleProperty(StyleProperty::CaptionSide),
            ReaderFeature::StyleProperty(StyleProperty::WordBreak),
            ReaderFeature::StyleProperty(StyleProperty::OverflowWrap),
            ReaderFeature::StyleProperty(StyleProperty::ColumnCount),
            ReaderFeature::StyleProperty(StyleProperty::ColumnWidth),
            ReaderFeature::StyleProperty(StyleProperty::ColumnFill),
            ReaderFeature::StyleProperty(StyleProperty::ColumnSpan),
            ReaderFeature::StyleProperty(StyleProperty::BreakInside),
            ReaderFeature::StyleProperty(StyleProperty::Float),
            ReaderFeature::StyleProperty(StyleProperty::Clear),
            ReaderFeature::StyleProperty(StyleProperty::ContainerType),
            ReaderFeature::StyleProperty(StyleProperty::MaxLines),
            ReaderFeature::StyleProperty(StyleProperty::BlockEllipsis),
            ReaderFeature::StyleProperty(StyleProperty::TextIndent),
            ReaderFeature::StyleProperty(StyleProperty::TextShadow),
            ReaderFeature::StyleProperty(StyleProperty::LineBreakStrategy),
            ReaderFeature::StyleProperty(StyleProperty::FieldSizing),
            ReaderFeature::StyleProperty(StyleProperty::Zoom),
            ReaderFeature::StyleProperty(StyleProperty::ClipShape),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarWidth),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarColor),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarGutter),
            ReaderFeature::StyleProperty(StyleProperty::FontFeatures),
            ReaderFeature::StyleProperty(StyleProperty::FontVariationAxes),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationColor),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationStyle),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationThickness),
            ReaderFeature::StyleProperty(StyleProperty::TextUnderlineOffset),
            ReaderFeature::StyleProperty(StyleProperty::TextUnderlinePosition),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationSkipInk),
            ReaderFeature::StyleProperty(StyleProperty::FillPaint),
            ReaderFeature::StyleProperty(StyleProperty::FillOpacity),
            ReaderFeature::StyleProperty(StyleProperty::StrokePaint),
            ReaderFeature::StyleProperty(StyleProperty::StrokeWidth),
            ReaderFeature::StyleProperty(StyleProperty::StrokeLineCap),
            ReaderFeature::StyleProperty(StyleProperty::StrokeLineJoin),
            ReaderFeature::StyleProperty(StyleProperty::StrokeMiterlimit),
            ReaderFeature::StyleProperty(StyleProperty::StrokeDashArray),
            ReaderFeature::StyleProperty(StyleProperty::StrokeDashOffset),
            ReaderFeature::StyleProperty(StyleProperty::StrokeOpacity),
            ReaderFeature::StyleProperty(StyleProperty::TableLayout),
            ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentFit),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentPosition),
            ReaderFeature::StyleProperty(StyleProperty::OutlineColor),
            ReaderFeature::StyleProperty(StyleProperty::OutlineStyle),
            ReaderFeature::StyleProperty(StyleProperty::OutlineWidth),
            ReaderFeature::StyleProperty(StyleProperty::OutlineOffset),
            ReaderFeature::StyleProperty(StyleProperty::BorderImage),
            ReaderFeature::StyleProperty(StyleProperty::MaskBorder),
            ReaderFeature::StyleProperty(StyleProperty::Reflection),
            ReaderFeature::StyleProperty(StyleProperty::OffsetPath),
            ReaderFeature::StyleProperty(StyleProperty::WrapShape),
            ReaderFeature::StyleProperty(StyleProperty::ImageCrop),
            ReaderFeature::StyleProperty(StyleProperty::ImageSlice),
            ReaderFeature::StyleProperty(StyleProperty::ForegroundLayers),
            ReaderFeature::StyleProperty(StyleProperty::DecorationArea),
            ReaderFeature::StyleProperty(StyleProperty::BoxShape),
            ReaderFeature::SpLength,
            ReaderFeature::FontRelativeLength,
            ReaderFeature::ContainerQueryLength,
            ReaderFeature::TracksValue,
            ReaderFeature::GridAreasValue,
            ReaderFeature::GridLineValue,
            ReaderFeature::TransformsValue,
            ReaderFeature::LayerNode,
            ReaderFeature::ElementRole,
            ReaderFeature::Motion,
            ReaderFeature::Animation,
            ReaderFeature::BuiltCssCascade,
            ReaderFeature::PlaceholderSubject,
            ReaderFeature::ElementPropSources,
            ReaderFeature::SubstitutedStyleValue,
            ReaderFeature::UnresolvedStyleProperty,
            ReaderFeature::LocalProgram,
            ReaderFeature::ExpansionEnvironment,
            ReaderFeature::ScreenLayoutChain,
            ReaderFeature::ScreenEnd,
            ReaderFeature::ReplayDeparture,
            ReaderFeature::ScreenShownState,
            ReaderFeature::ScreenDepartures,
            ReaderFeature::FontSizeEvidence,
            ReaderFeature::RedirectEdge,
            ReaderFeature::EdgeAddress,
            ReaderFeature::JustifyContentStretch,
            ReaderFeature::FlexWrapReverse,
            ReaderFeature::FlexWrapBalance,
            ReaderFeature::LengthExpressionValue,
            ReaderFeature::ListMarker,
            ReaderFeature::GeneratedBoxes,
            ReaderFeature::ShadowRoot,
            ReaderFeature::DocumentAncestry,
            ReaderFeature::Drawing,
            ReaderFeature::ExecutedPicture,
            ReaderFeature::AnchorFunction,
            ReaderFeature::RoundFunction,
            ReaderFeature::TableLayoutGrow,
            ReaderFeature::NativeStyleKeyword,
            ReaderFeature::LengthSum,
            ReaderFeature::PlatformControl,
            ReaderFeature::Symbol,
            ReaderFeature::Particles,
            ReaderFeature::EmbeddedDocument,
            ReaderFeature::TextSelection,
        ] {
            capabilities.features.insert(feature);
        }
        for style in SIMPLE_STYLES {
            capabilities
                .features
                .insert(ReaderFeature::StyleProperty(style.property));
        }
        capabilities
    }

    /// Returns this set with one additional declared feature.
    pub fn with_feature(mut self, feature: ReaderFeature) -> Self {
        self.features.insert(feature);
        self
    }

    pub fn supports(&self, feature: ReaderFeature) -> bool {
        self.features.contains(&feature)
    }
}
