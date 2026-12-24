import {
  gradientCss,
  Json,
  keywordCss,
  lengthCss,
  RenderInput,
  scalarCss,
  StyleValues,
  UnresolvedIssue,
} from "./values.js";
import { clipBoxCss, clipShapeCss } from "./transforms-clips.js";

export function fillAxisCss(axis: Json | undefined, input: Required<RenderInput>): string {
  const alignment = Number(axis?.alignment ?? 0) * 100;
  const offset = axis?.offset ? lengthCss(axis.offset, input) : undefined;
  if (!offset) return `${alignment}%`;
  if (alignment === 0) return offset;
  if (alignment === 100 && offset.startsWith("-")) return `calc(100% - ${offset.slice(1)})`;
  return `calc(${alignment}% + ${offset})`;
}

export function fillPositionCss(position: Json | undefined, input: Required<RenderInput>): string {
  return `${fillAxisCss(position?.x, input)} ${fillAxisCss(position?.y, input)}`;
}

export function fillPaintCss(paint: Json, input: Required<RenderInput>): string | undefined {
  switch (paint.kind) {
    case "solid":
      return `linear-gradient(${paint.color}, ${paint.color})`;
    case "linearGradient":
    case "radialGradient":
    case "conicGradient":
      return gradientCss(
        paint,
        (value) => lengthCss(value, input),
        (value) => fillPositionCss(value, input),
      );
    case "image": {
      // CSS has no background that shows a part of its picture.
      if (paint.part) return undefined;
      const reference = paint.reference;
      if (reference?.kind === "external") return `url(${JSON.stringify(reference.url)})`;
      if (reference?.kind === "asset" && input.assetBaseUrl)
        return `url(${JSON.stringify(new URL(reference.asset, input.assetBaseUrl).href)})`;
      // Project references are intentionally not fetched from source paths here.
      return undefined;
    }
    default:
      return undefined;
  }
}

export function fillRepeatCss(repeat: Json | undefined): string {
  const mode = (value: string | undefined) =>
    String(value ?? "repeat").replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  if (!repeat) return "repeat";
  return `${mode(repeat.x)} ${mode(repeat.y)}`;
}

export function fillSizeCss(size: Json | undefined, input: Required<RenderInput>): string {
  if (!size) return "auto";
  switch (size.kind) {
    case "cover":
    case "contain":
      return size.kind;
    case "explicit": {
      const width = size.width ? lengthCss(size.width, input) : "auto";
      const height = size.height ? lengthCss(size.height, input) : "auto";
      return `${width} ${height}`;
    }
    default:
      return "auto";
  }
}

export function fillBoxCss(box: Json | string | undefined, fallback: string): string {
  return String(box ?? fallback).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

export type LayerListCss = Record<
  | "images"
  | "sizes"
  | "positions"
  | "repeats"
  | "origins"
  | "clips"
  | "blends"
  | "modes"
  | "composites",
  string[]
>;

/** The parts of a fill layer that CSS has no value for in any browser. */
function reportLayerPictures(property: string, value: Json, unresolved: UnresolvedIssue[]) {
  const layers: Json[] = value?.layers ?? [];
  const parts: [string, boolean][] = [
    ["resolution", layers.some((layer) => (layer.resolution ?? 1) !== 1)],
    ["filter", layers.some((layer) => layer.filter?.length)],
    ["mesh gradient", layers.some((layer) => layer.paint?.kind === "meshGradient")],
    ["scaleDown", layers.some((layer) => layer.size?.kind === "scaleDown")],
  ];
  for (const [part] of parts.filter(([, given]) => given))
    unresolved.push({
      property,
      text: `the ${part} of a layer`,
      reason: "a CSS background layer has no such value",
    });
  // It computes the color of each pixel.
  if (layers.some((layer) => layer.paint?.kind === "ripple"))
    unresolved.push({ property, text: "ripple", reason: "CSS has no image like a ripple" });
  if (layers.some((layer) => layer.paint?.part))
    unresolved.push({ property, text: "part", reason: "CSS has no part of a background picture" });
}

/** One CSS list per part of the layers, all of the same length. */
export function layerListCss(value: Json, input: Required<RenderInput>): LayerListCss {
  const list: LayerListCss = {
    images: [],
    sizes: [],
    positions: [],
    repeats: [],
    origins: [],
    clips: [],
    blends: [],
    modes: [],
    composites: [],
  };
  // CSS uses front-most first; the neutral value is painter order (back to front).
  for (const layer of [...(value.layers ?? [])].reverse()) {
    const image = fillPaintCss(layer.paint, input);
    if (!image) continue;
    list.images.push(image);
    list.sizes.push(fillSizeCss(layer.size, input));
    list.positions.push(fillPositionCss(layer.position, input));
    list.repeats.push(fillRepeatCss(layer.repeat));
    list.origins.push(
      fillBoxCss(layer.origin, value.kind === "fillLayers" ? "padding-box" : "border-box"),
    );
    list.clips.push(fillBoxCss(layer.clip, "border-box"));
    list.blends.push(fillBoxCss(layer.blendMode, "normal"));
    list.modes.push(fillBoxCss(layer.mode, "match-source"));
    list.composites.push(layer.composite ?? "add");
  }
  return list;
}

export function applyFillLayers(
  style: CSSStyleDeclaration,
  property: "fillLayers" | "foregroundLayers",
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
) {
  if (value?.kind !== "fillLayers") return;
  reportLayerPictures(property, value, unresolved);
  const list = layerListCss(value, input);
  style.backgroundImage = list.images.length ? list.images.join(", ") : "none";
  style.backgroundSize = list.sizes.join(", ") || "auto";
  style.backgroundPosition = list.positions.join(", ") || "0% 0%";
  style.backgroundRepeat = list.repeats.join(", ") || "repeat";
  style.backgroundOrigin = list.origins.join(", ") || "padding-box";
  style.backgroundClip = list.clips.join(", ") || "border-box";
  style.backgroundBlendMode = list.blends.join(", ") || "normal";
}

/** Whether a model node has an absolutely positioned descendant. */
export function hasAbsoluteDescendant(node: Json): boolean {
  return (node.children ?? []).some(
    (child: Json) =>
      (child.style ?? []).some(
        (declaration: Json) =>
          declaration.property === "position" && declaration.value?.value === "absolute",
      ) || hasAbsoluteDescendant(child),
  );
}

/**
 * Fill layers over the content of a box (`foregroundLayers`). The web has no such property;
 * the reference draws them on an absolutely positioned last child that covers the border box
 * and repeats the box's border widths, padding and corners, so each layer has the same origin
 * and clip boxes as on the box itself. A static box becomes `position: relative` for it,
 * unless that would move an absolutely positioned descendant, which is reported instead.
 */
export function foregroundOverlay(
  element: HTMLElement,
  node: Json,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): HTMLElement | undefined {
  const layers = values.foregroundLayers;
  if (layers?.kind !== "fillLayers") return undefined;
  const style = element.style;
  if (!style.position || style.position === "static") {
    if (hasAbsoluteDescendant(node)) {
      unresolved.push({
        property: "foregroundLayers",
        text: "foreground layers",
        reason:
          "the reference overlay needs the box as containing block, which would move its absolutely positioned descendants",
      });
      return undefined;
    }
    style.position = "relative";
  }
  const overlay = document.createElement("div");
  overlay.dataset.duiForeground = "";
  const sides = ["Top", "Right", "Bottom", "Left"] as const;
  for (const side of sides) {
    const lineStyle = style.getPropertyValue(`border-${side.toLowerCase()}-style`);
    const width =
      !lineStyle || lineStyle === "none" || lineStyle === "hidden"
        ? "0px"
        : style.getPropertyValue(`border-${side.toLowerCase()}-width`) || "medium";
    overlay.style.setProperty(side.toLowerCase(), `calc(-1 * ${width})`);
    // Not `inherit`: a computed border width keeps its length under `border-style: none`.
    overlay.style.setProperty(`border-${side.toLowerCase()}-width`, width);
  }
  // `inherit` takes the box's computed edges, whichever properties set them.
  overlay.style.padding = "inherit";
  overlay.style.position = "absolute";
  overlay.style.borderStyle = "solid";
  overlay.style.borderColor = "transparent";
  overlay.style.borderRadius = "inherit";
  overlay.style.pointerEvents = "none";
  applyFillLayers(overlay.style, "foregroundLayers", layers, input, unresolved);
  return overlay;
}

export function applyMaskLayers(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "fillLayers") return;
  const list = layerListCss({ ...value, kind: "maskLayers" }, input);
  // A layer that cannot be loaded would hide the element or show it whole.
  if (list.images.length < (value.layers ?? []).length) {
    unresolved.push({
      property: "maskLayers",
      text: "mask image",
      reason: "a mask image is not available to this renderer",
    });
    return;
  }
  style.maskImage = list.images.join(", ") || "none";
  style.maskSize = list.sizes.join(", ") || "auto";
  style.maskPosition = list.positions.join(", ") || "0% 0%";
  style.maskRepeat = list.repeats.join(", ") || "repeat";
  style.maskOrigin = list.origins.join(", ") || "border-box";
  style.maskClip = list.clips.join(", ") || "border-box";
  style.setProperty("mask-mode", list.modes.join(", ") || "match-source");
  style.maskComposite = list.composites.join(", ") || "add";
}

/** Filter functions of the model that CSS has none for. */
export const FILTERS_BEYOND_CSS: Record<string, string> = {
  colorMatrix: "a color matrix",
  alphaThreshold: "an alpha threshold",
  edgeStretch: "a stretch of a box from its edge",
  edgeExtend: "the edge of a box repeated past it",
};

/** Filter functions in the order they apply (Filter Effects 1 §6); reports those CSS lacks. */
export function filterCss(
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
  property: string,
): string | undefined {
  if (value?.kind !== "filters") return undefined;
  const beyond = value.operations?.find(({ kind }: Json) => FILTERS_BEYOND_CSS[kind as string]);
  if (beyond) {
    unresolved.push({
      property,
      text: `${property}: ${beyond.kind}`,
      reason: `CSS has no filter function for ${FILTERS_BEYOND_CSS[beyond.kind as string]}`,
    });
    return undefined;
  }
  const operations = (value.operations ?? []).map((operation: Json) => {
    switch (operation.kind) {
      case "blur":
        return `blur(${lengthCss(operation.radius, input)})`;
      case "hueRotate":
        return `hue-rotate(${operation.degrees}deg)`;
      case "dropShadow":
        return `drop-shadow(${[operation.x, operation.y, operation.blur]
          .map((length: Json) => lengthCss(length, input))
          .join(" ")}${operation.color ? ` ${operation.color}` : ""})`;
      default:
        return `${operation.kind}(${operation.amount})`;
    }
  });
  return operations.join(" ") || "none";
}

/** The parts of a nine-slice image as CSS writes them; `undefined` without a source. */
export function nineSliceParts(
  value: Json,
  input: Required<RenderInput>,
): { source: string; slice: string; width: string; outset: string; repeat: string } | undefined {
  const source = fillPaintCss(value.source, input);
  if (!source) return undefined;
  const edges = (amounts: Json) =>
    ["top", "right", "bottom", "left"]
      .map((side) =>
        typeof amounts[side] === "object" ? lengthCss(amounts[side], input) : amounts[side],
      )
      .join(" ");
  return {
    source,
    slice: `${edges(value.slice)}${value.fill ? " fill" : ""}`,
    width: edges(value.width),
    outset: edges(value.outset),
    repeat: `${value.repeat.x} ${value.repeat.y}`,
  };
}

/** A nine-slice image is CSS `border-image` (CSS Backgrounds 3 §6). */
export function applyBorderImage(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") style.borderImage = String(value.value);
  if (value?.kind !== "nineSlice") return;
  const parts = nineSliceParts(value, input);
  if (!parts) {
    unresolved.push({
      property: "borderImage",
      text: "border image",
      reason: "the border image is not available to this renderer",
    });
    return;
  }
  style.borderImageSource = parts.source;
  style.borderImageSlice = parts.slice;
  style.borderImageWidth = parts.width;
  style.borderImageOutset = parts.outset;
  style.borderImageRepeat = parts.repeat;
}

/** A nine-slice mask is `-webkit-mask-box-image`, the mask border syntax Chromium parses. */
export function applyMaskBorder(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "nineSlice") return;
  const parts = nineSliceParts(value, input);
  if (!parts) {
    unresolved.push({
      property: "maskBorder",
      text: "mask border",
      reason: "the mask border image is not available to this renderer",
    });
    return;
  }
  style.setProperty("-webkit-mask-box-image-source", parts.source);
  style.setProperty("-webkit-mask-box-image-slice", parts.slice);
  style.setProperty("-webkit-mask-box-image-width", parts.width);
  style.setProperty("-webkit-mask-box-image-outset", parts.outset);
  style.setProperty("-webkit-mask-box-image-repeat", parts.repeat);
}

/** A reflection is `-webkit-box-reflect`, with its mask in the mask box image syntax. */
export function applyReflection(
  style: CSSStyleDeclaration,
  value: Json | undefined,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind !== "reflection") return;
  let css = `${value.direction} ${lengthCss(value.offset, input)}`;
  if (value.mask?.kind === "nineSlice") {
    const parts = nineSliceParts(value.mask, input);
    if (!parts) {
      unresolved.push({
        property: "reflection",
        text: "reflection mask",
        reason: "the reflection mask image is not available to this renderer",
      });
      return;
    }
    css += ` ${parts.source} ${parts.slice} / ${parts.width} / ${parts.outset} ${parts.repeat}`;
  }
  style.setProperty("-webkit-box-reflect", css);
}

/**
 * A content image cut into nine parts (`imageSlice`). The web has no such property; the
 * reference draws the image as the img's own border image with `fill`, `auto` widths and no
 * outset, and moves the content image out of the content box. A border image covers the
 * border box, so an img with padding or a border, or with an `imageResolution` (Chrome
 * reads slice numbers of an `image-set()` in its natural size), is reported instead.
 */
export function applyImageSlice(
  element: HTMLElement,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const value = values.imageSlice;
  if (value?.kind !== "imageSlice" || !(element instanceof HTMLImageElement)) return;
  const url = element.getAttribute("src") ?? element.srcset.split(" ")[0];
  const boxEdge = Object.entries(values).some(
    ([property, edge]) =>
      /^(padding|border(Top|Right|Bottom|Left)?Width)/.test(property) &&
      edge?.kind === "length" &&
      edge.value !== 0,
  );
  const resolution = values.imageResolution;
  const scaled = resolution?.kind === "number" && resolution.value !== 1;
  const fromSide = [value.repeat.x, value.repeat.y].some((repeat) => /^repeat[SE]/.test(repeat));
  if (!url || boxEdge || scaled || fromSide) {
    unresolved.push({
      property: "imageSlice",
      text: "image slice",
      reason: !url
        ? "the image is not available to this renderer"
        : fromSide
          ? "a border image tiles from the middle of a side, not from one end"
          : "the reference draws an image slice as a border image over the border box at the image's own resolution",
    });
    return;
  }
  const slice = ["top", "right", "bottom", "left"]
    .map((side) =>
      typeof value.slice[side] === "object"
        ? lengthCss(value.slice[side], input)
        : value.slice[side],
    )
    .join(" ");
  element.style.borderImage = `url("${url}") ${slice} fill / auto / 0 ${value.repeat.x} ${value.repeat.y}`;
  element.style.objectFit = "none";
  element.style.objectPosition = "100000px 0";
}

/** The place on a path (CSS Motion Path 1). */
export function applyOffsetPath(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const path = values.offsetPath;
  if (path?.kind === "keyword") style.offsetPath = String(path.value);
  if (path?.kind === "clipShape") {
    const clip = path.clips?.[0] ?? {};
    const shape = clipShapeCss(clip.shape ?? {}, input);
    const box = clip.referenceBox ? ` ${clipBoxCss(String(clip.referenceBox))}` : "";
    if (shape) style.offsetPath = `${shape}${box}`;
    else
      unresolved.push({
        property: "offsetPath",
        text: "offset path",
        reason: "the shape cannot be written as a CSS offset-path value",
      });
  }
  const distance = scalarCss(values.offsetDistance, input);
  if (distance) style.offsetDistance = distance;
  if (values.offsetRotateMode || values.offsetRotateAngle) {
    const mode = keywordCss(values.offsetRotateMode) ?? "auto";
    style.offsetRotate = `${mode === "fixed" ? "" : mode} ${values.offsetRotateAngle?.value ?? 0}deg`;
  }
  applyOffsetPoints(style, values, input, unresolved);
}

/**
 * `offset-anchor` and `offset-position` from their axes. CSS has their keywords only for both
 * axes at once: an axis left unset takes its initial keyword, an `auto` anchor axis is the
 * transform origin's axis, a `normal` position axis is the centre (Motion Path 1 §2.1, §2.4),
 * and a position with one `auto` axis has no CSS value.
 */
export function applyOffsetPoints(
  style: CSSStyleDeclaration,
  values: StyleValues,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const origin = (axis: Json | undefined) => (axis ? scalarCss(axis, input) : "50%");
  const points = [
    ["offset-anchor", "offsetAnchor", "auto", [values.transformOriginX, values.transformOriginY]],
    ["offset-position", "offsetPosition", "normal", [undefined, undefined]],
  ] as const;
  for (const [css, property, initial, origins] of points) {
    const set = [values[`${property}X`], values[`${property}Y`]];
    if (!set[0] && !set[1]) continue;
    const axes = set.map((axis) => keywordCss(axis) ?? (axis ? undefined : initial));
    if (axes[0] !== undefined && axes[0] === axes[1]) {
      style.setProperty(css, axes[0]);
      continue;
    }
    if (axes.includes("auto") && property === "offsetPosition") {
      unresolved.push({
        property: set[0] && axes[0] === "auto" ? "offsetPositionX" : "offsetPositionY",
        text: "offset position",
        reason: "CSS offset-position has auto only for both axes",
      });
      continue;
    }
    const parts = set.map((axis, index) => {
      const keyword = axes[index];
      if (keyword === "auto") return origin(origins[index]);
      if (keyword === "normal") return "50%";
      return scalarCss(axis, input);
    });
    if (parts.every(Boolean)) style.setProperty(css, parts.join(" "));
  }
}

/** The segments of a path as SVG path data. */
export function pathDataCss(segments: Json[]): string {
  return segments
    .map((segment) => {
      const { kind, x1, y1, x2, y2, x, y } = segment;
      switch (kind) {
        case "move":
          return `M${x} ${y}`;
        case "line":
          return `L${x} ${y}`;
        case "cubic":
          return `C${x1} ${y1} ${x2} ${y2} ${x} ${y}`;
        case "quadratic":
          return `Q${x1} ${y1} ${x} ${y}`;
        case "arc": {
          // `largeArc` is the schema name; models written before 2026-12-23 say `large_arc`.
          const flags = [segment.largeArc ?? segment.large_arc, segment.sweep].map(Number);
          return `A${segment.rx} ${segment.ry} ${segment.rotation} ${flags.join(" ")} ${x} ${y}`;
        }
        default:
          return "Z";
      }
    })
    .join(" ");
}
