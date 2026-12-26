// Style properties whose cells the web column cannot prove, each group with the reason.
// Their cells are `unsupported` with `no-official-renderer-proof` and get no fixture; the
// `unresolved` cell keeps its placeholder fixture like every other property. A property
// that is neither here nor in the tables of `index.ts` stops the generator.

import { unparsedReason } from "./unparsed.js";

type Group = { reason: string; properties: string[] };

export const WITHOUT_PROOF: Group[] = [
  {
    reason:
      "Chrome 161 rejects font-synthesis-position. Neither subscript nor superscript changed the reference pixels with synthesis disabled.",
    properties: ["fontSynthesisPosition"],
  },
  {
    reason:
      "a strut draws nothing: it only sizes lines by its font's metrics, and a weight or slant of one family keeps the same line metrics, so no line box changes",
    properties: ["lineStrutFontWeight", "lineStrutFontStyle"],
  },
  {
    reason:
      "scroll markers draw nothing of their own: the model has no ::scroll-marker boxes and no :target-current styles, so a marker group is an empty box and a marker link looks the same current or not",
    properties: ["scrollMarkerGroup", "scrollMarkers"],
  },
  {
    reason:
      "fading the content at the edges it can scroll past (SwiftUI scrollEdgeEffectStyle, Android fading edges) has no CSS property",
    properties: ["scrollEdgeEffect", "scrollEdgeEffectLength"],
  },
  {
    reason:
      "native materials, tints and shading: CSS has no property and no construction of the same meaning",
    properties: [
      "contentTintColor",
      "contentTintMode",
      "surfaceMaterial",
      "surfaceMaterialTint",
      "contentVibrancy",
      "materialUnion",
      "surfaceReflection",
      "surfaceRelief",
      "surfaceLightingBlend",
      "materialUnionDistance",
      "dynamicRangeHeadroom",
      "toneMapping",
      "materialActivity",
      "materialEmphasis",
      "surfaceMaterialSystem",
      "imageMinification",
      "imageMinificationBias",
      "edgeAntialiasing",
      "lensFocusOffsetX",
      "lensFocusOffsetY",
      "shadowOutline",
      "cornerRadiusBasis",
      "cornerFillColor",
      "borderDashLength",
      "borderDashGap",
      "blurRamp",
      "surfaceLighting",
      "shaderEffect",
      "grainTexture",
      "shadowBlurStyle",
      "backgroundExtension",
      "textLetterpress",
      "concentricCornerMinimum",
      "contentRedaction",
      "contentPrivacy",
    ],
  },
  {
    reason: "CSS cuts overflow along the round corners of the box itself",
    properties: ["overflowClipRadius"],
  },
  {
    reason: "replicated copies of a layer (Core Animation replicator) have no CSS counterpart",
    properties: [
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
      "repeatedCopyDelay",
    ],
  },
  {
    reason: "system symbol images and their rendering modes have no CSS counterpart",
    properties: [
      "symbolRenderingMode",
      "symbolVariableValue",
      "symbolVariant",
      "symbolSecondaryColor",
      "symbolTertiaryColor",
      "symbolScale",
      "symbolColorRenderingMode",
      "symbolVariableValueMode",
    ],
  },
  {
    reason: "parts of native controls that HTML controls do not have",
    properties: [
      "controlTrackColor",
      "controlThumbColor",
      "controlSize",
      "tickMarks",
      "tickMarkSide",
      "wheelCurvature",
      "wheelOffAxis",
      "wheelCompactness",
      "wheelPerspective",
      "popoverArrowEdge",
      "popoverArrowWidth",
      "popoverArrowHeight",
      "popoverArrowOffset",
      "tickMarkPositions",
      "majorTickMarks",
      "trackGap",
    ],
  },
  {
    reason:
      "the caret and the selection are drawn only in focused, edited text, which a still capture never shows, and CSS has no caret size or selection geometry",
    properties: [
      "caretColor",
      "caretShape",
      "caretWidth",
      "caretHeight",
      "caretCornerRadius",
      "selectionHighlightHeight",
      "selectionHighlightWidth",
      "selectionHandles",
      "selectionHandleColor",
      "caretLayer",
      "caretOffsetX",
      "caretOffsetY",
      "caretAspectRatio",
    ],
  },
  {
    reason: "native container placement and insets that CSS layout has no counterpart for",
    properties: [
      "anchorPlacement",
      "edgeConstraint",
      "safeAreaInsets",
      "slotPlacement",
      "depthAlignment",
      "fittingAlternative",
      "maxItemsPerLine",
      "spacePriority",
      "scrollbarPlacement",
      "scrollbarInsetTop",
      "scrollbarInsetBottom",
      "scrollbarInsetStart",
      "scrollbarInsetEnd",
      "opticalInsetTop",
      "opticalInsetBottom",
      "opticalInsetStart",
      "opticalInsetEnd",
      "pixelSnapping",
      "initialScrollPosition",
      "initialScrollOffsetX",
      "initialScrollOffsetY",
      "contentHuggingX",
      "contentHuggingY",
      "contentResistanceX",
      "contentResistanceY",
      "layoutQuarterTurns",
      "baselineGroupPosition",
      "baselineChild",
      "flexShareRounding",
      "widthStep",
      "heightStep",
      "rowStripeColor",
      "scrollEdgeLine",
      "scrollbarThickness",
    ],
  },
  {
    reason: "native text layout rules that CSS has no property or construction for",
    properties: [
      "fontExtentPadding",
      "truncationPosition",
      "overlongLineAlign",
      "truncationTightening",
      "listMarkerFormat",
      "fontLeading",
      "glyphHinting",
      "glyphPlacement",
      "truncationTighteningLimit",
      "textWidthMeasure",
      "textBackgroundSpreadTop",
      "textBackgroundSpreadBottom",
      "textBackgroundSpreadStart",
      "textBackgroundSpreadEnd",
      "textBackgroundJoin",
      "textBackgroundHeight",
      "textFitStep",
      "textFitSizes",
      "fontFallback",
      "fallbackFontSpacing",
      "textScale",
      "paragraphSpacingBefore",
      "textExclusion",
      "lineHeightMode",
      "fontMetricsRounding",
      "fontAscentOverride",
      "fontDescentOverride",
      "fontTracking",
      "listMarkerGap",
      "listMarkerSize",
      "tabStops",
      "invisibleCharacterMarks",
      "fixedGlyphAdvance",
      "tallScriptGlyphVariant",
    ],
  },
  {
    reason:
      "drafts Chrome does not implement: the reference engine ignores the CSS property or parses it without drawing it, so nothing can prove a drawing",
    properties: [
      "hangingPunctuation",
      "lineGridSnap",
      "avoidLineBreakInside",
      "textDecorationSkipSpaces",
      "masonryTolerance",
      "imageResolution",
    ],
  },
  {
    reason:
      "the drawing depends on the fonts or dictionaries of the capture machine (one-face families, color-font palettes, CJK punctuation metrics, automatic hyphenation), which differ between the macOS and Linux captures",
    properties: ["fontPalette", "textSpacingTrim", "hyphenationLimits"],
  },
  {
    reason:
      "CSS has no line height relative to the font's normal line height (NSParagraphStyle.lineHeightMultiple)",
    properties: ["lineHeightMultiple"],
  },
  {
    reason:
      "CSS anchor positioning keeps an overflowing box inside its original containing block, whose edges no property moves in, and the room to them also decides the fallback and the size from the area, which only a second placement could follow",
    properties: [
      "placementMarginTop",
      "placementMarginBottom",
      "placementMarginLeft",
      "placementMarginRight",
    ],
  },
  {
    reason:
      "a CSS box shadow is never drawn under its box, and CSS has no shadow of a light source, which this part of it belongs to",
    properties: ["elevationUnderBox"],
  },
  {
    reason:
      "the block of a progress bar without a value follows the clock of the page, and no property puts it at a place",
    properties: ["activityOffset"],
  },
  {
    reason:
      "-webkit-font-smoothing changes the glyphs only in macOS Chrome, so the Linux capture cannot show it",
    properties: ["glyphSmoothing"],
  },
  {
    reason:
      "no visible effect in a still, standard-dynamic-range capture without forced colors or text autosizing",
    properties: ["dynamicRangeLimit", "systemColorOverride", "textSizeAdjust", "topLayer"],
  },
];

const byProperty = new Map(
  WITHOUT_PROOF.flatMap((group) => group.properties.map((property) => [property, group] as const)),
);

/** The reason a property's cells have no proof, if they have none. */
export function withoutProofReason(property: string): string | undefined {
  return byProperty.get(property)?.reason;
}

/** Single values of a property whose other values are proved. */
const WITHOUT_PROOF_CELLS: { reason: string; cells: string[] }[] = [
  {
    reason:
      "The test fonts have no petite capitals. Chrome draws the small-caps fallback, so these pictures cannot distinguish a petite request from the corresponding small capitals.",
    cells: ["style.fontVariantCaps=petite-caps", "style.fontVariantCaps=all-petite-caps"],
  },
  {
    reason:
      "Neither test font has titling alternates. Chrome accepts titling-caps but paints the same glyphs as normal.",
    cells: ["style.fontVariantCaps=titling-caps"],
  },
  {
    reason: "Chrome 161 rejects oblique-only and paints the same italic and oblique text as auto.",
    cells: ["style.fontSynthesisStyle=oblique-only"],
  },
  {
    reason:
      "CSS paints the border below the content. The web adapter's foreground overlay draws fill layers only.",
    cells: ["style.foregroundLayers=border"],
  },
  {
    reason:
      "Chrome's -webkit-text-security takes only none, disc, circle and square, so a mask of a character the model names has no CSS to draw it",
    cells: ["style.textMask=text"],
  },
  {
    reason:
      "CSS scroll-initial-target takes only none and nearest, so browsers drop the target that scrolls no further than it takes to show the box",
    cells: ["style.initialScrollTarget=into-view"],
  },
];

const byCell = new Map(
  WITHOUT_PROOF_CELLS.flatMap((group) => group.cells.map((cell) => [cell, group] as const)),
);

/** The reason one cell has no proof while other values of its property have. */
export function withoutProofCellReason(cell: string): string | undefined {
  return byCell.get(cell)?.reason ?? unparsedReason(cell);
}
