// Properties whose cell tables are still to be written. Each has a CSS counterpart, so it
// does not belong in `without-proof.ts`; until its table exists its cells report
// `not-implemented` and get no fixture. A property leaves this list when its table lands.

const PENDING: { group: string; properties: string[] }[] = [
  {
    group: "Layout: containment, fragmentation, multi-column, margin trim, embedded content",
    properties: [
      "containment",
      "containedIntrinsicWidth",
      "containedIntrinsicHeight",
      "contentVisibility",
      "embeddedContentSizing",
      "marginTrim",
      "breakBefore",
      "breakAfter",
      "columnHeight",
      "columnWrap",
      "balancedLineCount",
      "minimumLinesBeforeBreak",
      "minimumLinesAfterBreak",
      "wrapShape",
      "wrapShapeMargin",
      "wrapShapeImageThreshold",
      // CSS writes it as the margins that grow a control's frame; the adapter does not yet.
      "minInteractiveSize",
    ],
  },
  {
    group: "3D transforms",
    properties: [
      "perspectiveDistance",
      "perspectiveOriginX",
      "perspectiveOriginY",
      "transformDepthMode",
      "backFaceVisibility",
      "transformOriginZ",
    ],
  },
  {
    group: "Motion paths",
    properties: [
      "offsetPath",
      "offsetDistance",
      "offsetRotateMode",
      "offsetRotateAngle",
      "offsetAnchorX",
      "offsetAnchorY",
      "offsetPositionX",
      "offsetPositionY",
    ],
  },
  {
    group: "Scrolling and scroll markers",
    properties: [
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
      "initialScrollTarget",
      "scrollMarkerGroup",
      "scrollMarkers",
      "scrollEdgeEffect",
      "scrollEdgeEffectLength",
    ],
  },
  {
    group: "Anchor positioning",
    properties: [
      "anchorName",
      "anchorScope",
      "placementAnchor",
      "placementArea",
      "placementFallbacks",
      "placementFallbackOrder",
      "placementVisibility",
    ],
  },
  {
    group: "Text: native line boxes, glyph transforms, fitting, initial letters, math, ruby",
    properties: [
      "leadingDistribution",
      "minLineBoxHeight",
      "maxLineBoxHeight",
      "textWidthBasis",
      "paragraphSpacing",
      "glyphScaleX",
      "glyphSkewX",
      "firstBaselineOffset",
      "lastBaselineOffset",
      "lineThroughColor",
      "lineThroughStyle",
      "minLines",
      "textFit",
      "textFitMinimumSize",
      "textFitMaximumSize",
      "initialLetterSize",
      "initialLetterSink",
      "mathStyle",
      "mathShift",
      "rubyPosition",
      "rubyAlign",
      "rubyOverhang",
    ],
  },
  {
    group: "Line strut (the adapter writes it as the block's font and line height)",
    properties: [
      "lineStrutFontFamily",
      "lineStrutFontSize",
      "lineStrutFontWeight",
      "lineStrutFontStyle",
      "lineStrutLineHeight",
      "lineStrutLeading",
      "lineStrutLeadingDistribution",
      "lineStrutMode",
    ],
  },
  {
    group: "Strokes and edge cutouts",
    properties: [
      "pathTrimStart",
      "pathTrimEnd",
      "pathTrimOffset",
      "strokeAlignment",
      "strokeWaveAmplitude",
      "strokeWaveLength",
      "edgeCutoutEdge",
      "edgeCutoutCenter",
      "edgeCutoutRadius",
      "edgeCutoutMargin",
      "edgeCutoutFilletRadius",
      "edgeCutoutOffset",
    ],
  },
];

const pending = new Set(PENDING.flatMap((entry) => entry.properties));

/** Whether a property's table is still to be written. */
export function isPendingRow(property: string): boolean {
  return pending.has(property);
}
