//! Style properties dui-layout applies when it places boxes and text lines. The painter reads
//! only the placed tree, so it draws them by drawing the boxes where layout put them; what
//! layout cannot place it reports on the box.

pub(super) const PROPERTIES: &[&str] = &[
    // dui-layout sizes, aligns and positions the boxes.
    "width",
    "height",
    "minWidth",
    "maxWidth",
    "minHeight",
    "maxHeight",
    "alignContent",
    "alignSelf",
    "justifyContent",
    "flexBasis",
    "order",
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "zIndex",
    "float",
    "clear",
    "containerType",
    "scrollbarGutter",
    // dui-layout computes the tracks of a grid and puts the items on them.
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridTemplateAreas",
    "gridColumnMinimum",
    "gridColumnStart",
    "gridColumnEnd",
    "gridColumnSpan",
    "gridRowStart",
    "gridRowEnd",
    "gridRowSpan",
    "gridAutoFlow",
    "gridAutoColumns",
    "gridAutoRows",
    // dui-layout divides the content among the columns.
    "columnCount",
    "columnWidth",
    "columnFill",
    // dui-layout balances the lines of a text.
    "lineBreakStrategy",
    // dui-layout sizes contained boxes and reports the containment it cannot lay out.
    "containment",
    // dui-layout trims the margins; the painter draws the boxes where they are.
    "marginTrim",
    // dui-layout marks the boxes their placement hides; the painted tree leaves them out.
    "placementVisibility",
    // dui-layout extends the boxes into the safe area; the painter draws them there.
    "safeAreaInsets",
    // dui-layout solves the edge constraints and gives the boxes their frames.
    "edgeConstraint",
    "contentHuggingX",
    "contentHuggingY",
    "contentResistanceX",
    "contentResistanceY",
    // dui-layout places a native popup on its side of the anchor.
    "anchorPlacement",
    // dui-layout decides the popover arrow and the painter fills it.
    "popoverArrowEdge",
    "popoverArrowWidth",
    "popoverArrowHeight",
    "popoverArrowOffset",
    // dui-layout ends the lines where a word may be divided, or between phrases.
    "wordBreak",
    // dui-layout ends the lines of a wrapping container after the most items.
    "maxItemsPerLine",
    "relativeOffsetAxis",
    "flexBasisClamping",
    "flexRatioPriority",
    "absoluteSizeBasis",
    "shrinkOrder",
    // dui-layout rounds the sizes up, gives a turned box the room of its turned sides and puts
    // the children of a row on the baselines their containers name.
    "flexShareRounding",
    "widthStep",
    "heightStep",
    "layoutQuarterTurns",
    "baselineChild",
    "baselineGroupPosition",
    // dui-layout keeps the first fitting child and hides the others.
    "fittingAlternative",
    // dui-layout aligns the box by its alignment rectangle and the frame reaches past it.
    "opticalInsetTop",
    "opticalInsetBottom",
    "opticalInsetStart",
    "opticalInsetEnd",
    // dui-layout marks the boxes and the painter puts their edges on device pixels.
    "pixelSnapping",
    // dui-layout places bar items in their slots and reports those it cannot show.
    "slotPlacement",
    // dui-layout places the classic scroll indicators and the painter fills them.
    "scrollbarPlacement",
    "scrollbarInsetTop",
    "scrollbarInsetBottom",
    "scrollbarInsetStart",
    "scrollbarInsetEnd",
    "scrollbarColor",
    "scrollbarWidth",
    "scrollbarThickness",
    // dui-layout decides where content goes on and the painter draws the lines.
    "scrollEdgeLine",
    // dui-layout wraps a wheel's rows around its cylinder and enlarges the row under its
    // lens; the painter draws them through their transforms.
    "wheelCurvature",
    "wheelOffAxis",
    "wheelCompactness",
    "wheelPerspective",
    // dui-layout moves the box along its container's depth.
    "depthAlignment",
    // dui-layout adds the copies and their steps; the painter tints each copy.
    "repeatedCopies",
    "repeatedCopyOffsetX",
    "repeatedCopyOffsetY",
    "repeatedCopyScale",
    "repeatedCopyTurn",
    "repeatedCopyRedStep",
    "repeatedCopyGreenStep",
    "repeatedCopyBlueStep",
    "repeatedCopyOpacityStep",
    "repeatedCopyColor",
    // Motion sampling writes the copies that differ.
    "repeatedCopyDelay",
    // dui-layout already placed the boxes and text lines these styles move.
    "borderCollapse",
    "borderSpacing",
    "captionSide",
    "tableLayout",
    "textAlignLast",
    "minLines",
    "minLineBoxHeight",
    "maxLineBoxHeight",
    "lineHeightMultiple",
    "lineHeightMode",
    "lineStrutFontFamily",
    "lineStrutFontSize",
    "lineStrutFontWeight",
    "lineStrutFontStyle",
    "lineStrutLineHeight",
    "lineStrutLeading",
    "lineStrutLeadingDistribution",
    "lineStrutMode",
    "balancedLineCount",
    "containedIntrinsicWidth",
    "containedIntrinsicHeight",
    // Layout and paint order apply the containing blocks and stacking contexts it makes.
    "willChange",
    // dui-layout gives scroll containers their initial offset and places sticky boxes.
    "initialScrollTarget",
    "initialScrollPosition",
    "initialScrollOffsetX",
    "initialScrollOffsetY",
    "scrollSnapType",
    "scrollSnapAlign",
    "scrollPaddingTop",
    "scrollPaddingRight",
    "scrollPaddingBottom",
    "scrollPaddingLeft",
    "scrollMarginTop",
    "scrollMarginRight",
    "scrollMarginBottom",
    "scrollMarginLeft",
    // dui-layout places anchored boxes against their anchors.
    "anchorName",
    "anchorScope",
    "placementAnchor",
    "placementArea",
    "placementFallbacks",
    "placementFallbackOrder",
    "textMask",
    // Layout picks the hyphens and the line breaks of the language.
    "contentLanguage",
    "hyphenation",
    "hyphenationCharacter",
    "hyphenationLimits",
    "lineBreakStrictness",
    "rubyAlign",
    "textFit",
    "textFitMinimumSize",
    "textFitMaximumSize",
    "rubyOverhang",
    "fontExtentPadding",
    "textWidthBasis",
    // dui-layout moves letters together before it cuts a line, tries only the sizes a style
    // names, divides lines around an area and counts the ink of their ends.
    "truncationTighteningLimit",
    "textFitStep",
    "textFitSizes",
    "textExclusion",
    "textWidthMeasure",
    "placementMarginTop",
    "placementMarginBottom",
    "placementMarginLeft",
    "placementMarginRight",
    "glyphAdvanceRounding",
    "fontMetricsRounding",
    "fontAscentOverride",
    "fontDescentOverride",
    "fontTracking",
    "textWidthRounding",
    "letterSpacingEdges",
    // dui-layout rounds the advances and the painter puts the glyphs on device pixels.
    "glyphPlacement",
    "truncationTightening",
    "leadingDistribution",
    "lineSpacing",
    "paragraphSpacing",
    "paragraphSpacingBefore",
    "fontLeading",
    // The axis of a page font; the matching of page faces reads it.
    "fontOpticalSize",
    "fallbackFontSpacing",
    "textScale",
    "listMarkerFormat",
    "textBoxTrim",
    "textSpacingTrim",
    // dui-layout sets formulas; what it cannot set it reports on the part.
    "mathStyle",
    "mathDepth",
    "mathShift",
    // Fragmentation and float shapes: dui-layout splits the boxes and lines over the
    // columns and shortens the lines beside a float shape. What it cannot place is
    // reported as unresolved on the box.
    "breakBefore",
    "breakAfter",
    "breakInside",
    "columnSpan",
    "columnHeight",
    "columnWrap",
    "minimumLinesBeforeBreak",
    "minimumLinesAfterBreak",
    "wrapShape",
    "wrapShapeMargin",
    "wrapShapeImageThreshold",
    // CSS Sizing 4 frame-sizing: Chrome 161 never resizes a frame by it, so a frame keeps
    // the size dui-layout gives it with every value.
    "embeddedContentSizing",
    // dui-layout crops the natural size of an img and gives the view box to the image
    // painter; on other elements it reports the crop as unresolved.
    "imageCrop",
    // The box tree gives the painter the area of the decoration.
    "decorationArea",
    // The text lines hold these too. What layout cannot place it reports on the box.
    "firstBaselineOffset",
    "lastBaselineOffset",
    "tabSize",
    "tabStops",
    "maxLines",
    "blockEllipsis",
    "baselineSource",
    "textIndent",
    "truncationPosition",
    "overlongLineAlign",
    "whiteSpace",
    "writingDirection",
    "writingMode",
    "verticalGlyphOrientation",
    "combinedUprightText",
    "listMarkerGap",
    "listMarkerSize",
    // dui-layout grows the frame to the minimum interactive size and centers the control.
    "minInteractiveSize",
];

#[cfg(test)]
mod tests {
    use super::PROPERTIES;

    #[test]
    fn each_property_is_listed_once_and_painted() {
        let values = std::collections::BTreeMap::new();
        for (index, property) in PROPERTIES.iter().enumerate() {
            assert!(!PROPERTIES[..index].contains(property), "{property} twice");
            assert!(
                super::super::paints_property(&values, property),
                "{property}"
            );
        }
    }
}
