// The shadow of a raised view in a layout, as far as it depends on the view's `Outline`.
//
// The background gives a view its outline: the outline is as opaque as a plain color is, and a
// view without a background has none. The shadow is as strong as the outline is opaque, and it
// shows through a background that is see-through.
// https://developer.android.com/reference/android/view/ViewOutlineProvider
const NAMES = "http://schemas.android.com/apk/res/android ";
const SHADOWS = ["elevationAmbientColor", "elevationSpotColor"];
const BLACK = "#000000ff";
const OPAQUE = 255;
/// Views that paint no background unless the layout gives one.
const BARE = new Set(["View", "FrameLayout", "LinearLayout", "RelativeLayout", "GridLayout", "TextView", "ImageView"]);

const alphaOf = (color) => Number.parseInt(color.slice(7, 9) || "ff", 16);
const faded = (color, alpha) =>
  color.slice(0, 7) + Math.round((alphaOf(color) * alpha) / OPAQUE).toString(16).padStart(2, "0");

/// How opaque the outline of a view is from 0 to 255, and what says so. Nothing when the layout
/// does not tell: a drawable of the application, a style, or a class with its own background.
function outlineOf({ tag, attributes }, { style, unresolvedStyle }) {
  const last = (property) => style.findLast((one) => one.property === property);
  const raised = last("elevation");
  const provider = attributes[NAMES + "outlineProvider"];
  if (provider === "none") return { alpha: 0, from: raised.from };
  if (provider === "bounds" || provider === "paddedBounds") return { alpha: OPAQUE, from: raised.from };
  const ground = last("background");
  if (ground?.value.kind === "color") return { alpha: alphaOf(ground.value.value), from: ground.from, clear: true };
  const unknown = attributes.style || unresolvedStyle.some(({ text }) => text.includes("background"));
  return !ground && BARE.has(tag) && !unknown ? { alpha: 0, from: raised.from } : undefined;
}

/// Adds to the style of a raised view what its outline does to its shadow.
export function outlined(element, converted) {
  const { style } = converted;
  if (!style.some(({ property, value }) => property === "elevation" && value.value > 0)) return converted;
  const outline = outlineOf(element, converted);
  if (!outline) return converted;
  const add = (property, kind, value) => style.push({ property, value: { kind, value }, from: outline.from });
  if (outline.alpha < OPAQUE) {
    for (const property of SHADOWS) {
      const own = style.findLast((one) => one.property === property)?.value;
      if (!own || own.kind === "color") add(property, "color", faded(own?.value ?? BLACK, outline.alpha));
    }
    if (outline.alpha > 0) add("elevationUnderBox", "keyword", "whole");
  } else if (!outline.clear) add("elevationUnderBox", "keyword", "band");
  return converted;
}
