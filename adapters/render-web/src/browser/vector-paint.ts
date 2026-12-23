import {
  Json,
  keywordCss,
  lengthCss,
  RenderInput,
  scalarCss,
  StyleValues,
  UnresolvedIssue,
} from "./values.js";

// The model's clip list is an intersection; one CSS clip-path value is a single shape.
// A single entry serializes directly, with its reference box when the model names a
// non-default one. Several entries have no CSS equivalent: report the intersection as
// unsupported instead of dropping every clip but one or drawing the element unclipped.
// SVG 2 section 13 vector paint is written from the model's cascade winners only.
// A raw markup attribute or React inline-style entry never reaches the reconstructed
// element: the winner may be a stylesheet value that overrides the attribute, and an
// unproven winner must stay unpainted instead of guessing the raw text. The inline
// styles written here outrank every presentation attribute by construction, exactly
// like the real cascade treats the winner the model computed.
export const VECTOR_PAINT_CSS_PROPERTIES = new Set([
  "fill",
  "fill-opacity",
  "stroke",
  "stroke-width",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-opacity",
]);

export const VECTOR_PAINT_MODEL_PROPERTIES = new Map([
  ["fill", "fillPaint"],
  ["fill-opacity", "fillOpacity"],
  ["stroke", "strokePaint"],
  ["stroke-width", "strokeWidth"],
  ["stroke-linecap", "strokeLineCap"],
  ["stroke-linejoin", "strokeLineJoin"],
  ["stroke-miterlimit", "strokeMiterlimit"],
  ["stroke-dasharray", "strokeDashArray"],
  ["stroke-dashoffset", "strokeDashOffset"],
  ["stroke-opacity", "strokeOpacity"],
]);

// The model knows one element's paint cascade for one property when a typed
// declaration, an unmodeled winner or an unresolved winner names it. Only then may a
// raw source attribute or inline-style entry for that property be dropped: it is input
// to the cascade the model already decided, and copying it could paint a cascade loser
// or a value the cascade deliberately left unresolved. Without any evidence for the
// property the model is silent about it, and the validated copy is the only paint fact
// the element has; dropping it would erase paint nobody contradicted.
export function vectorPaintEvidence(node: Json, cssProperty: string): boolean {
  const property = VECTOR_PAINT_MODEL_PROPERTIES.get(cssProperty);
  if (!property) return false;
  for (const declaration of (node.style ?? []) as Json[])
    if (declaration?.property === property) return true;
  for (const key of ["unmodeledStyle", "unresolvedStyle"] as const)
    for (const entry of (node[key] ?? []) as Json[])
      if (String(entry?.cssProperty ?? "").toLowerCase() === cssProperty) return true;
  return false;
}

export function paintCss(value: Json | undefined): string | undefined {
  if (!value) return undefined;
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind !== "keyword") return undefined;
  const keyword = String(value.value).toLowerCase();
  // `none` and `currentcolor` are the only value keywords the union model emits for a
  // paint; the css-wide keywords are valid CSS for every property.
  if (
    keyword === "none" ||
    keyword === "currentcolor" ||
    keyword === "initial" ||
    keyword === "inherit" ||
    keyword === "unset" ||
    keyword === "revert" ||
    keyword === "revert-layer"
  )
    return keyword;
  return undefined;
}

export function dashPatternCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!value) return undefined;
  if (value.kind === "keyword") {
    const keyword = String(value.value).toLowerCase();
    if (keyword === "none") return "none";
    return undefined;
  }
  if (value.kind !== "dashPattern") return undefined;
  const dashes = (value.dashes ?? []) as Json[];
  if (!dashes.length) return undefined;
  const parts = dashes.map((dash) => lengthCss(dash, input));
  if (parts.some((part) => part === undefined)) return undefined;
  return parts.join(" ");
}

export function applyVectorPaint(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const unsupported = (property: string, value: Json | undefined, reason: string) =>
    unresolved.push({
      property,
      text: `${property}: ${JSON.stringify(value?.value ?? value?.kind ?? "value")}`,
      reason,
    });
  const paint = (cssProperty: "fill" | "stroke", property: "fillPaint" | "strokePaint") => {
    const value = values[property];
    if (value === undefined) return;
    const css = paintCss(value);
    if (css !== undefined) {
      style.setProperty(cssProperty, css);
    } else {
      unsupported(property, value, `render-web cannot serialize this ${cssProperty} paint as CSS`);
    }
  };
  paint("fill", "fillPaint");
  paint("stroke", "strokePaint");
  const opacity = (cssProperty: string, property: "fillOpacity" | "strokeOpacity") => {
    const value = values[property];
    if (value?.kind !== "number" || !Number.isFinite(Number(value.value))) return;
    style.setProperty(cssProperty, String(value.value));
  };
  opacity("fill-opacity", "fillOpacity");
  opacity("stroke-opacity", "strokeOpacity");
  const width = scalarCss(values.strokeWidth, input);
  if (width !== undefined) style.setProperty("stroke-width", width);
  for (const [cssProperty, property] of [
    ["stroke-linecap", "strokeLineCap"],
    ["stroke-linejoin", "strokeLineJoin"],
  ] as const) {
    const keyword = keywordCss(values[property]);
    if (keyword !== undefined) style.setProperty(cssProperty, keyword);
  }
  const miter = values.strokeMiterlimit;
  if (miter?.kind === "number" && Number.isFinite(Number(miter.value))) {
    style.setProperty("stroke-miterlimit", String(miter.value));
  }
  const dashArray = values.strokeDashArray;
  if (dashArray !== undefined) {
    const css = dashPatternCss(dashArray, input);
    if (css !== undefined) {
      style.setProperty("stroke-dasharray", css);
    } else {
      unsupported(
        "strokeDashArray",
        dashArray,
        "render-web cannot serialize this dash pattern as a CSS stroke-dasharray",
      );
    }
  }
  const dashOffset = scalarCss(values.strokeDashOffset, input);
  if (dashOffset !== undefined) style.setProperty("stroke-dashoffset", dashOffset);
  // A marker is `none` or a same-document reference `#id` (SVG 2 §13.7.2).
  for (const [cssProperty, property] of [
    ["marker-start", "pathMarkerStart"],
    ["marker-mid", "pathMarkerMid"],
    ["marker-end", "pathMarkerEnd"],
  ] as const) {
    const marker = keywordCss(values[property]);
    if (marker === "none") style.setProperty(cssProperty, "none");
    else if (marker && /^#[A-Za-z_][\w-]*$/.test(marker))
      style.setProperty(cssProperty, `url(${marker})`);
    else if (values[property] !== undefined)
      unsupported(property, values[property], "a marker reference outside this document");
  }
}

/**
 * Marks a stroke on one side of its outline or a wavy stroke for `drawStrokesApart`, which
 * writes it as plain SVG once the page has laid out.
 */
export function markStrokeApart(
  element: HTMLElement,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const data = element.dataset;
  delete data.duiStrokeAlign;
  delete data.duiWaveAmplitude;
  delete data.duiWaveLength;
  const side = values.strokeAlignment;
  if (side?.kind === "number") {
    const number = Number(side.value);
    if (number === -1) data.duiStrokeAlign = "inside";
    else if (number === 1) data.duiStrokeAlign = "outside";
    else if (number !== 0)
      unresolved.push({
        property: "strokeAlignment",
        text: `strokeAlignment: ${number}`,
        reason: "a stroke between centred and one side has no plain SVG equivalent",
      });
  }
  // The lengths stay CSS text: `drawStrokesApart` resolves them on the element in every unit.
  const amplitude = values.strokeWaveAmplitude;
  const wavelength = values.strokeWaveLength;
  if (amplitude === undefined || wavelength === undefined) return;
  const amplitudeCss = scalarCss(amplitude, input);
  const wavelengthCss = scalarCss(wavelength, input);
  for (const [property, value, css] of [
    ["strokeWaveAmplitude", amplitude, amplitudeCss],
    ["strokeWaveLength", wavelength, wavelengthCss],
  ] as const)
    if (css === undefined)
      unresolved.push({
        property,
        text: `${property}: ${JSON.stringify(value.value ?? value.kind)}`,
        reason: "render-web cannot serialize this length as CSS",
      });
  if (amplitudeCss !== undefined && wavelengthCss !== undefined) {
    data.duiWaveAmplitude = amplitudeCss;
    data.duiWaveLength = wavelengthCss;
  }
}

/**
 * `pathTrimStart`, `pathTrimEnd` and `pathTrimOffset` (Core Animation `strokeStart` and
 * `strokeEnd`, Android `trimPath*`): only the part of the outline between the two fractions
 * of its length, moved by the offset, is stroked. With a path length of 1 (SVG 2 §9.4) one
 * dash covers that part, and its gap is longer than the whole outline. An offset moves the
 * part around the outline, so it may go on from its start (Android `VectorDrawable`, Compose
 * `PathComponent`). Platforms agree only where nothing fills the outline, no dash pattern is
 * set and the outline is one subpath; anything else is reported.
 */
export function applyPathTrim(
  element: HTMLElement,
  values: StyleValues,
  unresolved: UnresolvedIssue[],
) {
  if (element.dataset.duiTrim !== undefined) {
    element.removeAttribute("pathLength");
    delete element.dataset.duiTrim;
  }
  const properties = ["pathTrimStart", "pathTrimEnd", "pathTrimOffset"] as const;
  const declared = properties.find((property) => values[property] !== undefined);
  if (!declared || !(element instanceof SVGGeometryElement)) return;
  const fraction = (property: (typeof properties)[number], absent: number) => {
    const value = values[property];
    if (value === undefined) return absent;
    return value.kind === "number" ? Number(value.value) : Number.NaN;
  };
  const start = fraction("pathTrimStart", 0);
  const end = fraction("pathTrimEnd", 1);
  const offset = fraction("pathTrimOffset", 0);
  if (start <= 0 && end >= 1) return;
  const report = (reason: string) =>
    unresolved.push({
      property: declared,
      text: `${declared}: ${JSON.stringify(values[declared]?.value)}`,
      reason,
    });
  const fill = values.fillPaint;
  const dashes = values.strokeDashArray;
  const data = element.style.getPropertyValue("d") || element.getAttribute("d") || "";
  if (![start, end, offset].every(Number.isFinite)) report("the outline trim is unresolved");
  else if (!(fill?.kind === "keyword" && fill.value === "none"))
    report("platforms trim a filled outline differently");
  else if (dashes !== undefined && !(dashes.kind === "keyword" && dashes.value === "none"))
    report("a trim cannot combine with a dash pattern");
  else if (element.hasAttribute("pathLength")) report("the outline has a path length of its own");
  else if ((data.match(/[Mm]/g)?.length ?? 0) > 1)
    report("a dash pattern restarts on every subpath");
  else {
    const parts = shownParts(start, end, offset);
    if (parts.length === 0) {
      element.style.setProperty("stroke", "none");
      return;
    }
    const dashes = parts.map(([first, last], index) => {
      const next = parts[index + 1];
      return `${last - first} ${next ? next[0] - last : 2}`;
    });
    element.setAttribute("pathLength", "1");
    element.dataset.duiTrim = "";
    element.style.setProperty("stroke-dasharray", dashes.join(" "));
    element.style.setProperty("stroke-dashoffset", String(-parts[0][0]));
  }
}

/** The parts of an outline a trim leaves, as shares of its length from its start on. */
function shownParts(start: number, end: number, offset: number): [number, number][] {
  // The remainder keeps the sign, and what lies before the start is not drawn.
  const [from, to] = offset === 0 ? [start, end] : [(start + offset) % 1, (end + offset) % 1];
  const wraps = offset !== 0 && start !== end && from > to;
  const parts: [number, number][] = wraps
    ? [
        [0, to],
        [from, 1],
      ]
    : [[from, to]];
  return parts
    .map(([first, last]): [number, number] => [Math.max(first, 0), Math.min(last, 1)])
    .filter(([first, last]) => first < last);
}
