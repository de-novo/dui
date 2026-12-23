// What a Flutter decoration fills its box with: a gradient and, over it, a picture.
//
// Facts (BSD-3-Clause):
// - https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/painting/decoration_image.dart
//   (`paintImage`): the fit is `scaleDown` and the place the center unless set; `scale` and
//   the scale of the provider multiply; the opacity is the alpha of the paint, which the
//   color filter then takes in.
// - https://github.com/flutter/flutter/blob/master/engine/src/flutter/display_list/skia/dl_sk_conversions.cc
//   (`kInvertColorMatrix`): the inversion follows the color filter.
//
// The provider of the picture resolves to `{path, scale}`, a file of the project, and the
// color filter to `{matrix}` with the 20 numbers of `ColorFilter.matrix` or to
// `{color, blendMode}` of `ColorFilter.mode`.
import { FULL_SIZE } from "./android-drawables.mjs";
import { hasOnly, isColor } from "./native-shapes.mjs";
import { byteMatrix } from "./open-property-kinds.mjs";

const PERCENT = { value: 100, unit: "percent" };
const SIZES = {
  scaleDown: { kind: "scaleDown" },
  contain: { kind: "contain" },
  cover: { kind: "cover" },
  fill: FULL_SIZE,
  fitWidth: { kind: "explicit", width: PERCENT },
  fitHeight: { kind: "explicit", height: PERCENT },
  none: { kind: "auto" },
};
const REPEATS = {
  noRepeat: ["noRepeat", "noRepeat"],
  repeat: ["repeat", "repeat"],
  repeatX: ["repeat", "noRepeat"],
  repeatY: ["noRepeat", "repeat"],
};

const tidy = (n) => Number(n.toFixed(6)) + 0;
const colorMatrix = (rows) => ({ kind: "colorMatrix", values: rows.flat().map(tidy) });
const INVERSION = colorMatrix([
  [-1, 0, 0, 1, 0],
  [0, -1, 0, 1, 0],
  [0, 0, -1, 1, 0],
  [1, 1, 1, 1, 0],
]);

/** Rows that keep `share` of each channel of the picture and add an `offset` to it. */
const channels = (share, offset, alpha) => [
  ...[0, 1, 2].map((row) => [0, 1, 2].map((at) => (at === row ? share[row] : 0)).concat(0, offset[row])),
  [0, 0, 0, ...alpha],
];
const NONE = [0, 0, 0];
// One color over the picture, as a function of the picture's own straight color alone: `c` is
// the color and `a` its opacity. The other modes also mix by the opacity of the pixel, which
// no matrix does.
const MODES = {
  clear: () => channels(NONE, NONE, [0, 0]),
  src: (c, a) => channels(NONE, c, [0, a]),
  dst: () => channels([1, 1, 1], NONE, [1, 0]),
  srcIn: (c, a) => channels(NONE, c, [a, 0]),
  dstIn: (c, a) => channels([1, 1, 1], NONE, [a, 0]),
  srcOut: (c, a) => channels(NONE, c, [-a, a]),
  dstOut: (c, a) => channels([1, 1, 1], NONE, [1 - a, 0]),
  srcATop: (c, a) => channels([1 - a, 1 - a, 1 - a], c.map((n) => n * a), [1, 0]),
  modulate: (c, a) => channels(c, NONE, [a, 0]),
};

/** The operations of a `ColorFilter`, or nothing when no matrix draws it. */
function colorFilter(value) {
  if (value === null) return [];
  if (hasOnly(value, ["matrix"])) return byteMatrix(value.matrix)?.operations;
  if (!hasOnly(value, ["color", "blendMode"]) || !isColor(value.color)) return;
  if (!Object.hasOwn(MODES, value.blendMode)) return;
  const [red, green, blue, alpha] = value.color.map((n) => n / 255);
  return [colorMatrix(MODES[value.blendMode]([red, green, blue], alpha))];
}

/** Where the picture stands: `Alignment` from -1 to 1, or `AlignmentDirectional`. */
function placeOf(value, direction) {
  const { x, y, start } = value ?? {};
  const known = direction === "ltr" || direction === "rtl";
  if (hasOnly(value, ["start", "y"]) && start !== 0 && !known) return;
  const across = start === undefined ? x : direction === "rtl" ? -start : start;
  if (!hasOnly(value, ["x", "start", "y"]) || (x !== undefined && start !== undefined)) return;
  if (![across, y].every(Number.isFinite)) return;
  return { x: { alignment: tidy((across + 1) / 2) }, y: { alignment: tidy((y + 1) / 2) } };
}

function pathOf(image) {
  const { path } = image ?? {};
  if (!hasOnly(image, ["path", "scale"]) || typeof path !== "string" || !path) return;
  return path.startsWith("/") || path.split("/").includes("..") ? undefined : path;
}

/** The fill layer of the resolved members of a `DecorationImage`. */
function pictureLayer(members, direction) {
  const { image, fit = "scaleDown", alignment = { x: 0, y: 0 }, repeat = "noRepeat" } = members;
  const { scale = 1, opacity = 1, invertColors = false } = members;
  const [path, position] = [pathOf(image), placeOf(alignment, direction)];
  const tint = colorFilter(members.colorFilter ?? null);
  const resolution = scale * (image?.scale ?? 1);
  if (!path || !position || !tint || !(resolution > 0) || !Number.isFinite(opacity)) return;
  if (!Object.hasOwn(SIZES, fit) || !Object.hasOwn(REPEATS, repeat) || typeof invertColors !== "boolean") return;
  const [x, y] = REPEATS[repeat];
  const shown = Math.min(1, Math.max(0, opacity));
  const filter = [
    ...(shown < 1 ? [{ kind: "opacity", amount: shown }] : []),
    ...tint,
    ...(invertColors ? [INVERSION] : []),
  ];
  return {
    paint: { kind: "image", reference: { kind: "project", path } },
    size: SIZES[fit],
    position,
    repeat: { x, y },
    ...(resolution === 1 ? {} : { resolution: tidy(resolution) }),
    ...(filter.length ? { filter } : {}),
  };
}

function decorationFill(entries, axisGradient) {
  if (entries.some(({ fact }) => fact.unit !== undefined)) return;
  const { gradient, ...members } = Object.fromEntries(entries.map(({ fact, rule }) => [rule.part, fact.value]));
  const layers = [];
  if (gradient !== undefined) {
    const fill = axisGradient(gradient, "alignment");
    if (!fill) return;
    layers.push(...(fill.layers ?? []));
    if (!Object.keys(members).length) return [{ property: "fillLayers", value: fill }];
  }
  const picture = pictureLayer(members, entries[0].fact.direction);
  return picture && [{ property: "fillLayers", value: { kind: "fillLayers", layers: [...layers, picture] } }];
}

export const DECORATION_GROUPS = {
  decorationFill: [
    decorationFill,
    "The gradient or the picture of the decoration is not resolved, or its color filter mixes by the opacity of a pixel",
  ],
};
