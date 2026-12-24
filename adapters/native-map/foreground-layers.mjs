// What a view paints over its content, as the model's `foregroundLayers`.
//
// - Android `foreground` with its tint, tint mode and gravity. View.java draws the drawable
//   with `Gravity.apply` at its intrinsic size, so an axis whose gravity is not `fill` takes
//   that size; a color or a gradient has none, and then nothing is drawn. The tint mode is
//   `src_in` unless set (android.view.View#setForegroundTintMode).
//   https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/view/View.java
// - Compose `AppearanceScope.foreground`: a color or a brush over the content.
// - Flutter `Container.foregroundDecoration`: "The decoration to paint in front of the child".
//   A gradient is painted instead of the color.
import { convertAndroid } from "./android-kinds.mjs";
import { hasOnly, hex, isColor } from "./native-shapes.mjs";

const NONE = { kind: "keyword", value: "none" };
const layers = (...paints) => ({ kind: "fillLayers", layers: paints.map((paint) => ({ paint })) });

// --- Android ---

const byte = (n) => Math.round(Math.min(1, Math.max(0, n)) * 255);
const unhex = (color) => [1, 3, 5, 7].map((k) => parseInt(color.slice(k, k + 2) || "ff", 16) / 255);
// PorterDuff modes on premultiplied channels: `s` is the tint and `d` the drawable.
const MODES = {
  src_in: (s, d, sa, da) => [s * da, sa * da],
  src_atop: (s, d, sa, da) => [s * da + d * (1 - sa), da],
  src_over: (s, d, sa, da) => [s + d * (1 - sa), sa + da * (1 - sa)],
  multiply: (s, d, sa, da) => [s * d, sa * da],
  screen: (s, d, sa, da) => [s + d - s * d, sa + da - sa * da],
  add: (s, d, sa, da) => [Math.min(1, s + d), Math.min(1, sa + da)],
};
function tinted(color, tint, mode) {
  const [from, over] = [unhex(color), tint.map((n) => n / 255)];
  const alpha = MODES[mode](0, 0, over[3], from[3])[1];
  const channel = (k) => {
    const [mixed] = MODES[mode](over[k] * over[3], from[k] * from[3], over[3], from[3]);
    return alpha === 0 ? 0 : byte(mixed / alpha);
  };
  return hex([channel(0), channel(1), channel(2), byte(alpha)]);
}
function tintedPaint(paint, tint, mode) {
  if (paint.kind === "solid") return { ...paint, color: tinted(paint.color, tint, mode) };
  // Along a gradient only `src_in` keeps the colors between two stops on their line.
  if (mode !== "src_in" || !paint.stops) return;
  return { ...paint, stops: paint.stops.map((stop) => ({ ...stop, color: tinted(stop.color, tint, mode) })) };
}

const AXES = {
  x: { fill: "fill_horizontal", center: "center_horizontal", left: 0, right: 1, start: { ltr: 0, rtl: 1 }, end: { ltr: 1, rtl: 0 } },
  y: { fill: "fill_vertical", center: "center_vertical", top: 0, bottom: 1 },
};
const KNOWN = new Set(["fill", "center", ...Object.values(AXES).flatMap((a) => [a.fill, a.center, ...Object.keys(a)])]);
// Where one axis of the drawable goes: `fill`, or a share of the room beside it. An axis
// that the gravity does not name is centered (Gravity.apply).
function placed(words, axis, direction) {
  const { fill, center, ...sides } = AXES[axis];
  if (words.includes("fill") || words.includes(fill)) return "fill";
  for (const word of words) {
    if (word === center || !Object.hasOwn(sides, word)) continue;
    const at = sides[word];
    return typeof at === "number" ? at : at[direction];
  }
  return 0.5;
}
function atGravity(value, words, direction) {
  if (!words.every((word) => KNOWN.has(word))) return;
  const [x, y] = [placed(words, "x", direction), placed(words, "y", direction)];
  if (x === undefined || y === undefined) return;
  if (x === "fill" && y === "fill") return value;
  if (value.layers.some((layer) => layer.paint.kind !== "image")) return NONE;
  // The natural size of an inset drawable is that of the picture and its insets.
  if (value.layers.some((layer) => layer.position)) return;
  const full = { value: 100, unit: "percent" };
  const size = { kind: "explicit", ...(x === "fill" ? { width: full } : {}), ...(y === "fill" ? { height: full } : {}) };
  const position = { x: { alignment: x === "fill" ? 0 : x }, y: { alignment: y === "fill" ? 0 : y } };
  const repeat = { x: "noRepeat", y: "noRepeat" };
  const natural = x !== "fill" && y !== "fill";
  return {
    ...value,
    layers: value.layers.map((layer) => ({ ...layer, size: natural ? { kind: "auto" } : size, position, repeat })),
  };
}

function androidForeground(entries) {
  const parts = {};
  for (const { fact, rule } of entries) {
    if (fact.unit !== undefined) return;
    parts[rule.part] = fact;
  }
  if (!parts.drawable) return;
  let value = convertAndroid("androidDrawable", parts.drawable.value, undefined, { aspect: "foreground" });
  if (!value || value.kind === "keyword") return value && [{ property: "foregroundLayers", value }];
  const tint = parts.tint?.value ?? null;
  if (tint !== null) {
    const mode = parts.mode?.value ?? "src_in";
    if (!isColor(tint) || !Object.hasOwn(MODES, mode)) return;
    const paints = value.layers.map((layer) => tintedPaint(layer.paint, tint, mode));
    if (paints.includes(undefined)) return;
    value = { ...value, layers: value.layers.map((layer, k) => ({ ...layer, paint: paints[k] })) };
  }
  const words = String(parts.gravity?.value ?? "fill").split("|");
  value = atGravity(value, words, parts.gravity?.direction);
  return value && [{ property: "foregroundLayers", value }];
}

// --- Compose and Flutter ---

export function composeForeground(value, unit) {
  if (unit !== undefined) return;
  if (value === null) return NONE;
  if (isColor(value)) return layers({ kind: "solid", color: hex(value) });
  return convertAndroid("composeBrush", value, undefined, {});
}

function flutterForeground(entries, axisGradient) {
  const { value, unit } = entries.at(-1).fact;
  const done = (result) => result && [{ property: "foregroundLayers", value: result }];
  if (unit !== undefined) return;
  if (value === null) return done(NONE);
  if (!hasOnly(value, ["color", "gradient"])) return;
  const [color, gradient] = [value.color?.value ?? null, value.gradient?.value ?? null];
  if (gradient !== null) return done(axisGradient(gradient, "alignment"));
  if (color === null) return done(NONE);
  return isColor(color) ? done(layers({ kind: "solid", color: hex(color) })) : undefined;
}

export const FOREGROUND_GROUPS = {
  androidForeground: [
    androidForeground,
    "The foreground is missing or not resolved, or its tint or gravity has no form in the model",
  ],
  flutterForeground: [
    flutterForeground,
    "A foreground decoration with a border, an image, corners or shadows has no form in the model",
  ],
};
