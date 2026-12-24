// The facts of an image of Apple that need more of the image than their own value.
//
// The cap insets of an image are the parts at its sides that keep their size while the rest
// stretches or repeats (`UIImage.resizableImage(withCapInsets:)`, `NSImage.capInsets`, SwiftUI
// `Image.resizable(capInsets:)`). Measured with a numbered image on Mac Catalyst and macOS
// 26.5: UIKit and SwiftUI start their tiles at the left and the top, AppKit at the left and the
// bottom. The insets are in points of the image, so its size in points gives their share.
import { Missing } from "./missing-fact.mjs";

const share = (part, whole) => ({ value: (part / whole) * 100, unit: "percent" });
const MODES = { UIImageResizingModeTile: "tile", UIImageResizingModeStretch: "stretch", tile: "tile", stretch: "stretch" };

function lengthOf(number, what) {
  if (!Number.isFinite(number) || number < 0) throw new Missing(`${what} is no length`);
  return number;
}

// `leading` is the left and `trailing` the right, in a layout from right to left too (measured).
const insetsOf = ({ top = 0, bottom = 0, left, leading, right, trailing }) => ({ top, bottom, left: left ?? leading ?? 0, right: right ?? trailing ?? 0 });

// The mirrored form of an orientation of `UIImage`, and back (measured on Mac Catalyst 26.5).
const MIRRORED = Object.fromEntries(["up", "down", "left", "right"].flatMap((name) => [[name, `${name}Mirrored`], [`${name}Mirrored`, name]]));

/** The caps of `stretchableImage`: one point between them stretches; a cap of 0 has none. */
function capsAround(size, left, top) {
  const across = (cap, length) => (cap ? [cap, length - cap - 1] : [0, 0]);
  const [[l, r], [t, b]] = [across(left, size().width), across(top, size().height)];
  return { top: t, right: r, bottom: b, left: l };
}

/** Whether the image stands at its own size, where nothing stretches or repeats. */
function isUnscaled({ fills, unscaled }, mode) {
  if (fills === mode) return false;
  if (unscaled.includes(mode)) return true;
  throw new Missing("The caps of an image that keeps its ratio lie in the box of the image, which the model cuts at the box of the element");
}

export const appleImageRules = {
  capInsets({ rule, read, given, near, around, like }) {
    const size = () => {
      const { width, height } = around(rule.size, "the size of the image in points");
      if (!(width > 0 && height > 0)) throw new Missing("The size of the image is no size");
      return { width, height };
    };
    const scaling = () => near(rule.scaling.near) ?? rule.scaling.default ?? around(rule.scaling.around, "how the view scales its image");
    const own = read.at(-1).value;
    const calls = own !== null && typeof own === "object" ? own : {};
    const part = (...names) => names.map((name) => calls[name]?.value ?? calls[name] ?? given(name)).find((value) => value !== undefined);
    const [left, top] = [part("withLeftCapWidth", "leftCapWidth"), part("topCapHeight")];
    const isOld = left !== undefined || top !== undefined;
    const caps = isOld ? capsAround(size, lengthOf(left ?? 0, "The cap"), lengthOf(top ?? 0, "The cap")) : insetsOf(part("withCapInsets", "capInsets") ?? ("top" in calls ? calls : {}));
    for (const [side, cap] of Object.entries(caps)) lengthOf(cap, `The ${side} cap`);
    const mode = isOld ? "stretch" : MODES[part("resizingMode") ?? rule.mode];
    if (!mode) throw new Missing("The resizing mode is not a known one");
    const isPlain = mode === "stretch" && Object.values(caps).every((cap) => cap === 0);
    if (isPlain && rule.plain) return { gives: [like(rule.plain, { resizingMode: { value: "stretch" } })] };
    const imageSlice = (value) => ({ gives: [like("model", undefined, { model: { property: "imageSlice", value } })] });
    if (isPlain || (rule.scaling && isUnscaled(rule.scaling, scaling()))) return imageSlice({ kind: "keyword", value: "none" });
    const slice = Object.fromEntries(["top", "right", "bottom", "left"].map((side) => [side, caps[side] ? share(caps[side], side === "top" || side === "bottom" ? size().height : size().width) : 0]));
    return imageSlice({ kind: "imageSlice", slice, repeat: mode === "tile" ? rule.tiles : { x: "stretch", y: "stretch" } });
  },

  /** `withHorizontallyFlippedOrientation()` mirrors an image that has an orientation already. */
  flippedImage({ rule, around, like }) {
    const orientation = around(rule.gives, "the orientation of the image that it flips");
    if (!Object.hasOwn(MIRRORED, orientation)) throw new Missing("The orientation of the image is not a known one");
    return { gives: [like(rule.gives, MIRRORED[orientation])] };
  },

  /** The rectangle of an image that takes part in alignment, as the insets around it. Its y
   * axis runs up, as every one of `NSImage`. */
  alignmentRect({ rule, read, around, like }) {
    const { x, y, width, height } = read.at(-1).value ?? {};
    const size = around(rule.size, "the size of the image in points");
    const insets = { top: size.height - y - height, left: x, bottom: y, right: size.width - x - width };
    if (!Object.values(insets).every(Number.isFinite)) throw new Missing("The alignment rectangle is no rectangle");
    const inPoints = Object.fromEntries(Object.entries(insets).map(([side, value]) => [side, { value, unit: "dp" }]));
    return { gives: [like(rule.gives, inPoints)] };
  },
};
