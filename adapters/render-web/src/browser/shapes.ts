import { Json, RenderInput, UnresolvedIssue } from "./values.js";
import { clipBoxCss, clipShapeCss } from "./transforms-clips.js";
import { fillPaintCss } from "./fills.js";

/** The generated boxes the browser draws as pseudo-elements of their element. */
export const PSEUDO_BOXES = [
  ["firstLetter", "first-letter"],
  ["firstLine", "first-line"],
] as const;

export function applyClipShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  const css = shapeCss(value, "clipShape", "clip-path", input, unresolved);
  if (css !== undefined) style.clipPath = css;
}

/**
 * `wrapShape` as `shape-outside` (CSS Shapes 1 §6.1): the same shape grammar as a clip, or
 * an image or a gradient whose alpha the browser reads.
 */
export function applyWrapShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("shape-outside", String(value.value));
    return;
  }
  if (value?.kind === "image") {
    const image = value.paint ? fillPaintCss(value.paint, input) : undefined;
    if (image === undefined)
      unresolved.push({
        property: "wrapShape",
        text: "image",
        reason: "the image of the float area has no archived asset to load",
      });
    else style.setProperty("shape-outside", image);
    return;
  }
  const css = shapeCss(value, "wrapShape", "shape-outside", input, unresolved);
  if (css !== undefined) style.setProperty("shape-outside", css);
}

/** `imageCrop` as `object-view-box` (CSS Images 5), a rectangle shape with no box. */
export function applyImageCrop(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("object-view-box", String(value.value));
    return;
  }
  const css = shapeCss(value, "imageCrop", "object-view-box", input, unresolved);
  if (css !== undefined) style.setProperty("object-view-box", css);
}

/** `boxShape` as CSS Borders 4 `border-shape`: one or two shapes, each with its box. */
export function applyBoxShape(
  style: CSSStyleDeclaration,
  value: Json,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): void {
  if (value?.kind === "keyword") {
    style.setProperty("border-shape", String(value.value));
    return;
  }
  if (value?.kind !== "clipShape") return;
  const parts = (value.clips ?? []).map((clip: Json) => {
    const shape = clipShapeCss(clip.shape ?? {}, input);
    const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : "";
    return shape === undefined ? undefined : `${shape}${box ? ` ${box}` : ""}`;
  });
  if (parts.length === 0 || parts.some((part: string | undefined) => part === undefined)) {
    unresolved.push({
      property: "boxShape",
      text: "box shape",
      reason: "the shape cannot be written as a CSS border-shape value",
    });
    return;
  }
  style.setProperty("border-shape", parts.join(" "));
}

/** One clip shape with its reference box in CSS, or `undefined` with the reason recorded. */
export function shapeCss(
  value: Json,
  property: string,
  cssProperty: string,
  input: Required<RenderInput>,
  unresolved: UnresolvedIssue[],
): string | undefined {
  if (value?.kind !== "clipShape") return undefined;
  const clips = value.clips ?? [];
  if (clips.length === 0) return undefined;
  if (clips.length > 1) {
    unresolved.push({
      property,
      text: `${clips.length} clip shapes`,
      reason: `the intersection of several clip shapes is not expressible as one CSS ${cssProperty}`,
    });
    return undefined;
  }
  const clip = clips[0];
  const css = clipShapeCss(clip.shape ?? {}, input);
  const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : undefined;
  if (css === undefined || (typeof clip.shape?.box === "string" && box)) {
    unresolved.push({
      property,
      text: "clip shape",
      reason: `clip shape cannot be serialized as a CSS ${cssProperty} value`,
    });
    return undefined;
  }
  return typeof clip.shape?.box === "string" ? css : [css, box].filter(Boolean).join(" ");
}
