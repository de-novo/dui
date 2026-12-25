type Json = Record<string, any>;

/** One CSS declaration and the model property it comes from. */
export type SimpleDeclaration = { property: string; css: string; value: string | undefined };

/**
 * The CSS of the styles whose model value is one keyword, color, number or length. This is
 * the reverse of the CSS input table in `crates/dui-css/src/simple.rs`. A value CSS has no
 * spelling for gives `value: undefined`, so the caller can report it.
 *
 * The function is serialized into the page together with its caller, so it takes everything
 * it needs as arguments.
 */
export function simpleCss(
  values: Record<string, Json | undefined>,
  scalar: (value: Json) => string | undefined,
): SimpleDeclaration[] {
  /** Model keywords that CSS spells in another way; `null` marks one CSS does not have. */
  type Words = Record<string, string | null>;
  const nativeBlend: Words = Object.fromEntries(
    [
      "plus-darker",
      "plus",
      "modulate",
      "clear",
      "source",
      "destination",
      "source-in",
      "source-out",
      "source-atop",
      "destination-over",
      "destination-in",
      "destination-out",
      "destination-atop",
      "xor",
    ].map((word) => [word, null]),
  );
  const same: Words = {};
  // A quarter turn or a mirror shows the stored pixels, of which the page draws a turned copy
  // (src/browser/image-turn.ts).
  const storedPixels: Words = Object.fromEntries(
    [
      "rotate-90",
      "rotate-180",
      "rotate-270",
      "flip",
      "flip-rotate-90",
      "flip-rotate-180",
      "flip-rotate-270",
    ].map((word) => [word, "none"]),
  );
  // The SVG 1.1 names, which browsers know longer than those of CSS Inline 3 §4.2.3.
  const svgEdges: Words = { "text-bottom": "text-after-edge", "text-top": "text-before-edge" };
  const table: Record<string, [css: string, words: Words]> = {
    fillRule: ["fill-rule", same],
    clipFillRule: ["clip-rule", same],
    gradientStopColor: ["stop-color", same],
    gradientStopOpacity: ["stop-opacity", same],
    textAnchor: ["text-anchor", same],
    paintOrder: ["paint-order", same],
    pathData: ["d", same],
    edgeRendering: [
      "shape-rendering",
      { speed: "optimizeSpeed", crisp: "crispEdges", precise: "geometricPrecision" },
    ],
    strokeScaling: ["vector-effect", { scaled: "none", fixed: "non-scaling-stroke" }],
    textFillColor: ["-webkit-text-fill-color", same],
    glyphSmoothing: [
      "-webkit-font-smoothing",
      { grayscale: "antialiased", subpixel: "subpixel-antialiased" },
    ],
    dominantBaseline: ["dominant-baseline", svgEdges],
    alignmentBaseline: ["alignment-baseline", svgEdges],
    maskChannel: ["mask-type", same],
    vectorColorInterpolation: ["color-interpolation", { srgb: "sRGB", "linear-rgb": "linearRGB" }],
    filterColorSpace: ["color-interpolation-filters", { srgb: "sRGB", "linear-srgb": "linearRGB" }],
    filterFloodColor: ["flood-color", same],
    filterFloodOpacity: ["flood-opacity", same],
    filterLightingColor: ["lighting-color", same],
    shapeX: ["x", same],
    shapeY: ["y", same],
    shapeCenterX: ["cx", same],
    shapeCenterY: ["cy", same],
    shapeRadius: ["r", same],
    shapeRadiusX: ["rx", same],
    shapeRadiusY: ["ry", same],
    transformReferenceBox: [
      "transform-box",
      {
        contentBox: "content-box",
        borderBox: "border-box",
        fillBox: "fill-box",
        strokeBox: "stroke-box",
        viewBox: "view-box",
      },
    ],
    boxDecorationBreak: ["box-decoration-break", same],
    columnDividerWidth: ["column-rule-width", same],
    columnDividerStyle: ["column-rule-style", same],
    columnDividerColor: ["column-rule-color", same],
    columnDividerInsetCapStart: ["column-rule-inset-cap-start", same],
    columnDividerInsetCapEnd: ["column-rule-inset-cap-end", same],
    columnDividerInsetJunctionStart: ["column-rule-inset-junction-start", same],
    columnDividerInsetJunctionEnd: ["column-rule-inset-junction-end", same],
    columnDividerBreak: ["column-rule-break", same],
    columnDividerVisibility: ["column-rule-visibility-items", same],
    rowDividerWidth: ["row-rule-width", same],
    rowDividerStyle: ["row-rule-style", same],
    rowDividerColor: ["row-rule-color", same],
    rowDividerInsetCapStart: ["row-rule-inset-cap-start", same],
    rowDividerInsetCapEnd: ["row-rule-inset-cap-end", same],
    rowDividerInsetJunctionStart: ["row-rule-inset-junction-start", same],
    rowDividerInsetJunctionEnd: ["row-rule-inset-junction-end", same],
    rowDividerBreak: ["row-rule-break", same],
    rowDividerVisibility: ["row-rule-visibility-items", same],
    dividerOverlap: ["rule-overlap", same],
    emptyCells: ["empty-cells", same],
    resizeHandle: ["resize", same],
    perspectiveDistance: ["perspective", same],
    transformDepthMode: ["transform-style", { shared: "preserve-3d" }],
    backFaceVisibility: ["backface-visibility", same],
    verticalGlyphOrientation: ["text-orientation", same],
    combinedUprightText: ["text-combine-upright", same],
    hangingPunctuation: ["hanging-punctuation", same],
    lineGridSnap: ["line-snap", same],
    avoidLineBreakInside: ["wrap-inside", same],
    bidiMode: ["unicode-bidi", same],
    rubyPosition: ["ruby-position", same],
    rubyAlign: ["ruby-align", same],
    rubyOverhang: ["ruby-overhang", same],
    breakBefore: ["break-before", same],
    breakAfter: ["break-after", same],
    columnHeight: ["column-height", same],
    columnWrap: ["column-wrap", same],
    balancedLineCount: ["flex-line-count", same],
    containment: ["contain", same],
    containedIntrinsicWidth: ["contain-intrinsic-width", same],
    containedIntrinsicHeight: ["contain-intrinsic-height", same],
    contentVisibility: ["content-visibility", same],
    embeddedContentSizing: ["frame-sizing", same],
    marginTrim: ["margin-trim", same],
    wrapShapeMargin: ["shape-margin", same],
    wrapShapeImageThreshold: ["shape-image-threshold", same],
    placementVisibility: ["position-visibility", same],
    anchorName: ["anchor-name", same],
    anchorScope: ["anchor-scope", same],
    placementAnchor: ["position-anchor", same],
    // The model writes the vertical (or block) word first, which CSS reads the same way.
    placementArea: ["position-area", same],
    placementFallbackOrder: ["position-try-order", same],
    placementFallbacks: ["position-try-fallbacks", same],
    initialScrollTarget: ["scroll-initial-target", same],
    scrollMarkers: ["scroll-target-group", same],
    scrollMarkerGroup: ["scroll-marker-group", same],
    scrollSnapType: ["scroll-snap-type", same],
    scrollSnapAlign: ["scroll-snap-align", same],
    scrollPaddingTop: ["scroll-padding-top", same],
    scrollPaddingRight: ["scroll-padding-right", same],
    scrollPaddingBottom: ["scroll-padding-bottom", same],
    scrollPaddingLeft: ["scroll-padding-left", same],
    scrollMarginTop: ["scroll-margin-top", same],
    scrollMarginRight: ["scroll-margin-right", same],
    scrollMarginBottom: ["scroll-margin-bottom", same],
    scrollMarginLeft: ["scroll-margin-left", same],
    willChange: ["will-change", same],
    masonryTolerance: ["fit-tolerance", same],
    blendMode: ["mix-blend-mode", nativeBlend],
    imageSampling: ["image-rendering", same],
    imageOrientation: ["image-orientation", storedPixels],
    dynamicRangeLimit: ["dynamic-range-limit", same],
    systemColorOverride: ["forced-color-adjust", same],
    accentColor: ["accent-color", same],
    colorScheme: ["color-scheme", same],
    caretColor: ["caret-color", same],
    caretShape: ["caret-shape", same],
    textStrokeWidth: ["-webkit-text-stroke-width", same],
    textStrokeColor: ["-webkit-text-stroke-color", same],
    textMask: ["-webkit-text-security", same],
    hyphenation: ["hyphens", same],
    hyphenationCharacter: ["hyphenate-character", same],
    hyphenationLimits: ["hyphenate-limit-chars", same],
    lineBreakStrictness: ["line-break", same],
    contentLanguage: ["-webkit-locale", same],
    fontSynthesisWeight: ["font-synthesis-weight", same],
    fontSynthesisStyle: ["font-synthesis-style", same],
    fontSynthesisSmallCaps: ["font-synthesis-small-caps", same],
    fontVariantCaps: ["font-variant-caps", same],
    fontSynthesisPosition: ["font-synthesis-position", same],
    fontPalette: ["font-palette", same],
    textAlignLast: ["text-align-last", same],
    textJustify: ["text-justify", same],
    textBoxTrim: ["text-box-trim", { start: "trim-start", end: "trim-end", both: "trim-both" }],
    textBoxEdge: ["text-box-edge", same],
    textEmphasisMark: ["text-emphasis-style", same],
    textEmphasisColor: ["text-emphasis-color", same],
    textEmphasisPosition: ["text-emphasis-position", same],
    textAutospace: ["text-autospace", same],
    textSpacingTrim: ["text-spacing-trim", same],
    baselineSource: ["baseline-source", same],
    minimumLinesBeforeBreak: ["orphans", same],
    minimumLinesAfterBreak: ["widows", same],
    mathDepth: ["math-depth", same],
    mathStyle: ["math-style", same],
    mathShift: ["math-shift", same],
  };
  const out: SimpleDeclaration[] = [];
  const text = (value: Json): string | undefined => {
    if (value.kind !== "keyword") return scalar(value);
    // A quoted text is already a CSS string; only its escape character needs care.
    return String(value.value).replaceAll("\\", "\\\\");
  };
  for (const [property, [css, words]] of Object.entries(table)) {
    const value = values[property];
    if (!value) continue;
    const word = value.kind === "keyword" ? words[String(value.value)] : undefined;
    out.push({ property, css, value: word === null ? undefined : (word ?? text(value)) });
  }

  // CSS Borders 4: a corner shape is the exponent of a superellipse.
  for (const corner of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"]) {
    const property = `corner${corner}Shape`;
    const value = values[property];
    if (!value) continue;
    const css = `corner-${corner.replace(/(?!^)[A-Z]/g, "-$&").toLowerCase()}-shape`;
    const shape =
      value.kind === "number"
        ? `superellipse(${value.value})`
        : value.value === "continuous"
          ? undefined
          : text(value);
    out.push({ property, css, value: shape });
  }

  const size = values.textSizeAdjust;
  if (size)
    out.push({
      property: "textSizeAdjust",
      css: "text-size-adjust",
      value: size.kind === "number" ? `${Number(size.value) * 100}%` : text(size),
    });

  // CSS Text 5: one percentage limits the size, on the side the text changes to.
  const fit = values.textFit;
  if (fit) {
    const limit = fit.value?.startsWith("grow")
      ? values.textFitMaximumSize
      : values.textFitMinimumSize;
    const plain = !limit || limit.value === "none" || !/^(grow|shrink)\b/.test(fit.value ?? "");
    // The limit is a percentage of the font size; `1em` is that size (CSS Values 4 §6.1.1),
    // and another length is that percentage by typed arithmetic (§10.9).
    const length =
      !plain && (limit.kind === "length" || limit.kind === "clamp") ? text(limit) : undefined;
    const share = plain
      ? ""
      : limit.unit === "percent"
        ? text(limit)
        : limit.unit === "em"
          ? `${Number(limit.value) * 100}%`
          : length && `calc(100% * (${length} / 1em))`;
    out.push({
      property: "textFit",
      css: "text-fit",
      value:
        fit.value?.startsWith("grow-shrink") || share === undefined
          ? undefined
          : [text(fit), share].join(" ").trim(),
    });
  }

  // Longhands that hold two model styles. A missing half has its initial value.
  const pair = (css: string, first: string, second: string, initial: [string, string]) => {
    if (!values[first] && !values[second]) return;
    const half = (property: string, fallback: string) =>
      values[property] ? text(values[property]) : fallback;
    const parts = [half(first, initial[0]), half(second, initial[1])];
    const known = parts.every((part) => part !== undefined);
    out.push({
      property: values[first] ? first : second,
      css,
      value: known
        ? parts[0] === parts[1] && ["inherit", "auto"].includes(String(parts[0]))
          ? parts[0]
          : parts.join(" ")
        : undefined,
    });
  };
  pair("perspective-origin", "perspectiveOriginX", "perspectiveOriginY", ["50%", "50%"]);
  pair("overflow-clip-margin", "overflowClipBox", "overflowClipMargin", ["padding-box", "0px"]);
  pair("text-decoration-inset", "textDecorationInsetStart", "textDecorationInsetEnd", [
    "0px",
    "0px",
  ]);

  // The second part only means something next to a number.
  for (const [css, property, before, after] of [
    ["initial-letter", "initialLetterSize", undefined, values.initialLetterSink],
    ["font-size-adjust", "fontSizeAdjust", values.fontSizeAdjustMetric, undefined],
  ] as const) {
    const value = values[property];
    if (!value) continue;
    const parts =
      value.kind === "number" || value.value === "from-font" ? [before, value, after] : [value];
    out.push({
      property,
      css,
      value: parts
        .map((part) => (part ? text(part) : ""))
        .join(" ")
        .trim(),
    });
  }

  const shadows = values.textShadow;
  if (shadows) {
    // The model lists shadows from back to front, CSS from front to back.
    const layers = [...((shadows.layers ?? []) as Json[])]
      .reverse()
      .map((layer) =>
        [
          ...[layer.x, layer.y, layer.blur].map((length) => scalar({ kind: "length", ...length })),
          ...(layer.color ? [layer.color] : []),
        ].join(" "),
      );
    out.push({
      property: "textShadow",
      css: "text-shadow",
      value: shadows.kind === "textShadows" ? layers.join(", ") || "none" : text(shadows),
    });
  }
  return out;
}
