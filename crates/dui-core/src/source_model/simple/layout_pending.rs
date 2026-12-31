//! Styles that the model keeps and the layout does not apply yet.

use super::super::property::{StyleProperty, retired_keyword};
use super::super::tab_stops;
use super::super::tree::StyleDeclaration;
use super::super::value::StyleValue;

/// Whether `property` is a simple style that the shared layout does not apply to boxes or
/// text yet. A value other than the initial one may then move or size something, so no
/// reader may call the geometry around it proven.
pub fn layout_pending(property: StyleProperty) -> bool {
    use StyleProperty as P;
    if property == P::WrapShape {
        // Retired, and the only such style that is not a simple one.
        return true;
    }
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
                | P::FontMetricsRounding
                | P::FontAscentOverride
                | P::FontDescentOverride
                | P::FontTracking
                | P::TextWidthRounding
                | P::LetterSpacingEdges
                | P::FontExtentPadding
                | P::SubtreeFit
                | P::MinLines
                | P::MinLineBoxHeight
                | P::MaxLineBoxHeight
                | P::LineHeightMultiple
                | P::LineHeightMode
                | P::LineStrutFontFamily
                | P::LineStrutFontSize
                | P::LineStrutFontWeight
                | P::LineStrutFontStyle
                | P::LineStrutLineHeight
                | P::LineStrutLeading
                | P::LineStrutLeadingDistribution
                | P::LineStrutMode
                | P::WillChange
                | P::InitialScrollTarget
                | P::InitialScrollPosition
                | P::InitialScrollOffsetX
                | P::InitialScrollOffsetY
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
                | P::PlacementVisibility
                | P::SafeAreaInsets
                | P::EdgeConstraint
                | P::AnchorPlacement
                | P::MaxItemsPerLine
                | P::FlexShareRounding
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
                | P::TruncationPosition
                | P::OverlongLineAlign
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
    if retired_keyword(style.property, &style.value) {
        return true;
    }
    if !layout_pending(style.property) {
        return false;
    }
    if style.property.retired()
        && (style.property.simple()).is_some_and(|row| row.is_initial(&style.value))
    {
        return false;
    }
    if style.property == P::WrapShape {
        return !matches!(&style.value, StyleValue::Keyword { value } if value == "none");
    }
    let StyleValue::Keyword { value } = &style.value else {
        return true;
    };
    match style.property {
        // Allowing synthesis is the default, including when a shorthand sets every part.
        P::FontSynthesisWeight | P::FontSynthesisStyle | P::FontSynthesisPosition => {
            value != "auto"
        }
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
        // The control-character switch has no measured positive example.
        P::InvisibleCharacterMarks => value.split(' ').any(|word| word == "controls"),
        P::TabStops => tab_stops::parse_tab_stops(value).is_none(),
        _ => true,
    }
}
