// Values of the properties that hold a structure as text or as one shape: marks, blurs that
// change across the box, list markers, lights, and the color matrices of filters.
import { hex, isColor } from "./native-shapes.mjs";
import { chainedMaterial, lightFromAngles } from "./open-android-kinds.mjs";
import { fontLeading } from "./text-style-gaps.mjs";
import { pathOutline } from "./vector-outline.mjs";

const word = (value) => ({ kind: "keyword", value });
const quoted = (text) => word(JSON.stringify(text));
const tidy = (n) => Number(n.toFixed(6)) + 0;
const plain = (field) => (field && typeof field === "object" && "value" in field ? field.value : field);
const number = (field) => (Number.isFinite(plain(field)) ? tidy(plain(field)) : undefined);
const whole = (parts) => (parts.includes(undefined) ? undefined : parts.join(" "));
const color = (field) => (isColor(plain(field)) ? hex(plain(field)) : undefined);

/** Places of the marks of a slider as shares of its range: a list of numbers, or of
 * `{ position }`. `from` and `to` are the ends of the range, 0 and 1 unless given. */
export function markPositions(value, unit) {
  const given = Array.isArray(value) ? { ticks: value } : (value ?? {});
  const { from = 0, to = 1 } = given;
  const ticks = plain(given.ticks);
  const [low, high] = [number(from), number(to)];
  if (unit !== undefined || !Array.isArray(ticks) || !(high > low)) return;
  const places = ticks.map((tick) => {
    const place = number(tick?.position ?? tick?.value ?? tick);
    return place === undefined ? undefined : tidy((place - low) / (high - low));
  });
  if (places.some((place) => place === undefined || place < 0 || place > 1)) return;
  return places.length ? quoted(places.join(" ")) : word("auto");
}

// --- Filters ---

const filters = (...operations) => ({ kind: "filters", operations });
const matrix = (values) => filters({ kind: "colorMatrix", values });

/** SwiftUI `colorMultiply(_:)`: each channel, the alpha included, times that of the color. */
export function multiplyFilter(value, unit) {
  if (unit !== undefined || !isColor(value)) return;
  const [r, g, b, a] = value.map((channel) => tidy(channel / 255));
  return matrix([r, 0, 0, 0, 0, 0, g, 0, 0, 0, 0, 0, b, 0, 0, 0, 0, 0, a, 0]);
}

// The weights that Core Animation gives the encoded channels, measured with SwiftUI's
// `ImageRenderer` on macOS 26: pure red, green and blue give 54, 182 and 18 of 255.
const LUMA = [0.2126, 0.7152, 0.0722];

/** SwiftUI `luminanceToAlpha()`: black, as opaque as the content is bright. */
export const luminanceFilter = (value, unit) =>
  unit === undefined && value === true
    ? matrix([...Array(15).fill(0), ...LUMA, 0, 0])
    : undefined;

const CELLS = [..."rgba"].flatMap((row) => [1, 2, 3, 4, 5].map((column) => row + column));
/** SwiftUI `ColorMatrix`, `r1` to `a5`, or `_ColorMatrix`, `m11` to `m45`. A field left out
 * keeps its default, that of the identity. */
export function matrixFields(value, unit) {
  if (unit !== undefined || !value || typeof value !== "object" || Array.isArray(value)) return;
  const names = Object.keys(value).map((name) => name.replace(/^m([1-4])([1-5])$/, (_, row, column) => "rgba"[row - 1] + column));
  if (!names.every((name) => CELLS.includes(name))) return;
  const given = new Map(names.map((name, at) => [name, number(Object.values(value)[at])]));
  const cells = CELLS.map((name, at) => (given.has(name) ? given.get(name) : at % 6 === 0 ? 1 : 0));
  return cells.includes(undefined) ? undefined : matrix(cells);
}

const partsOf = (entries) => Object.fromEntries(entries.map(({ fact, rule }) => [rule.part, fact]));
const filterResult = (value) => value && [{ property: "filter", value }];

/** SwiftUI `_ColorMonochromeEffect`, measured: `(luma + bias) * color`, mixed with the
 * content by `amount`. */
function monochrome(entries) {
  const { color: ink, amount = { value: 1 }, bias = { value: 0 } } = partsOf(entries);
  const [share, lift] = [number(amount), number(bias)];
  if (!isColor(ink?.value) || ink.value[3] !== 255 || lift === undefined || !(share >= 0 && share <= 1)) return;
  const rows = [0, 1, 2].flatMap((row) => {
    const tint = (share * ink.value[row]) / 255;
    return [...LUMA.map((weight, column) => tidy(tint * weight + (row === column ? 1 - share : 0))), 0, tidy(tint * lift)];
  });
  return filterResult(matrix([...rows, 0, 0, 0, 1, 0]));
}

/** SwiftUI `_AlphaThresholdEffect`, measured: `color` where the content is at least as opaque
 * as `amount`, and nothing elsewhere. */
function threshold(entries) {
  const { color: ink = { value: [0, 0, 0, 255] }, amount = { value: 0.5 } } = partsOf(entries);
  const least = number(amount);
  if (!isColor(ink.value) || !(least >= 0 && least <= 1)) return;
  return filterResult(filters({ kind: "alphaThreshold", min: least, max: 1, color: hex(ink.value) }));
}

/** Compose `ColorFilter.colorMatrix`: 20 numbers whose last column counts in 0…255. */
export function byteMatrix(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || value.length !== 20 || !value.every(Number.isFinite)) return;
  return matrix(value.map((n, at) => tidy(at % 5 === 4 ? n / 255 : n)));
}

/** `CALayer.backgroundFilters`: the model holds a blur of the backdrop, so one
 * `CIGaussianBlur` converts and any other chain stays open. */
export function backdropBlur(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || value.length > 1) return;
  const [{ name, inputRadius = 10 } = { name: "CIGaussianBlur", inputRadius: 0 }] = value;
  if (name !== "CIGaussianBlur" || !(inputRadius >= 0)) return;
  return { kind: "length", value: inputRadius, unit: "px" };
}

// --- Layers ---

/** `CALayer.sublayerTransform` that only sets the distance of the viewer: `m34 = -1 / d`. */
export function layerPerspective(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || value.length !== 16 || !value.every(Number.isFinite)) return;
  if (!value.every((cell, at) => at === 11 || cell === (at % 5 === 0 ? 1 : 0)) || value[11] > 0) return;
  return value[11] === 0 ? word("none") : { kind: "length", value: tidy(-1 / value[11]), unit: "dp" };
}

/** SwiftUI `rotation3DEffect`, measured with `ImageRenderer` on macOS 26: the view turns about
 * `axis` through a point `anchorZ` in front of it, which then lies in the plane of the screen,
 * and is seen from the longer side of its box divided by `perspective`. */
export function depthTurn(value, unit) {
  const { angle, x = { value: 0 }, y = { value: 0 }, z = { value: 0 }, anchorZ = { value: 0 }, perspective = { value: 1 } } = value;
  const axis = [x, y, z].map(number);
  const [degrees, front, depth] = [angle, anchorZ, perspective].map(number);
  if (unit !== undefined || axis.includes(undefined) || [degrees, front, depth].includes(undefined) || depth < 0) return;
  const zero = { value: 0, unit: "px" };
  return {
    kind: "transforms",
    operations: [
      ...(front ? [{ translate: { x: zero, y: zero, z: { value: tidy(-front), unit: "dp" } } }] : []),
      { rotate3d: { x: axis[0], y: axis[1], z: axis[2], degrees } },
      ...(depth ? [{ perspective: { longerSides: tidy(1 / depth) } }] : []),
    ],
  };
}

const EDGES = ["top", "right", "bottom", "left"];
/** `CALayer.edgeAntialiasingMask` of a layer that `allowsEdgeAntialiasing`; one that does not
 * smooths none, whatever its mask says, and UIKit's layers do not unless they are told to. Its bottom edge is the one of the least y, which is
 * drawn at the top where y grows downwards. */
function layerEdges(entries) {
  const { allows, mask } = Object.fromEntries(entries.map(({ fact, rule }) => [rule.part, fact]));
  if (allows && typeof allows.value !== "boolean") return;
  const sides = mask ? mask.value : ["layerLeftEdge", "layerRightEdge", "layerBottomEdge", "layerTopEdge"];
  if (!Array.isArray(sides)) return;
  const phone = (allows ?? mask).platform === "iOS";
  const [low, high] = phone || mask?.yAxis === "down" ? ["top", "bottom"] : ["bottom", "top"];
  const names = { layerLeftEdge: "left", layerRightEdge: "right", layerBottomEdge: low, layerTopEdge: high };
  if (!sides.every((name) => Object.hasOwn(names, name))) return;
  const edges = new Set((allows?.value ?? !phone) ? sides.map((name) => names[name]) : []);
  return [{ property: "edgeAntialiasing", value: word(EDGES.filter((edge) => edges.has(edge)).join(" ") || "none") }];
}

const dp = (field, least = -Infinity) => {
  const given = number(field);
  return given !== undefined && given >= least && (field.unit === "dp" || given === 0) ? { value: given, unit: "dp" } : undefined;
};
/** SwiftUI `ShapeStyle.shadow(_:)`: `ShadowStyle.drop` under the shape or `inner` inside it.
 * Its radius is a standard deviation; the model's blur is twice that. */
export function styleShadow(value) {
  const inset = plain(value.type) === "inner";
  const ink = value.color ?? { value: [0, 0, 0, inset ? 140 : 84] };
  const [x, y, radius] = [dp(value.x ?? { value: 0 }), dp(value.y ?? { value: 0 }), dp(value.radius ?? {}, 0)];
  if (!["drop", "inner"].includes(plain(value.type)) || !color(ink) || !x || !y || !radius) return;
  const shadow = { x, y, blur: { ...radius, value: 2 * radius.value }, color: color(ink) };
  if (!inset) return filters({ kind: "dropShadow", ...shadow });
  return word(["inset", ...[x.value, y.value, shadow.blur.value, 0].map((n) => n + "px"), shadow.color].join(" "));
}

/** `NSLayoutManager.showsInvisibleCharacters` and `showsControlCharacters`. */
function invisibleMarks(entries) {
  const { blanks = { value: false }, controls = { value: false } } = partsOf(entries);
  if (typeof blanks.value !== "boolean" || typeof controls.value !== "boolean") return;
  // TextKit draws a space as an open box, and nothing for a tab or a line break.
  const marks = [blanks.value && "spaces", controls.value && "controls"].filter(Boolean).join(" ");
  return [{ property: "invisibleCharacterMarks", value: word(marks || "none") }];
}

/** The insets of the vertical and of the horizontal scroll indicator. The model keeps one
 * distance for each edge of the area, so where both name an edge they must agree. */
function indicatorInsets(entries) {
  const parts = partsOf(entries);
  const sides = {};
  for (const [bar, names] of [["vertical", ["top", "bottom", "right"]], ["horizontal", ["left", "bottom", "right"]]]) {
    if (!parts[bar]) continue;
    for (const name of names) {
      const given = dp({ unit: parts[bar].unit, ...parts[bar].value?.[name] });
      if (!given || (sides[name] && sides[name].value !== given.value)) return;
      sides[name] = given;
    }
  }
  const direction = entries.findLast(({ fact }) => fact.direction)?.fact.direction;
  if (!direction && sides.left?.value !== sides.right?.value) return;
  const ends = direction === "rtl" ? { left: "End", right: "Start" } : { left: "Start", right: "End" };
  return Object.entries(sides).map(([name, side]) => ({
    property: "scrollbarInset" + (ends[name] ?? name[0].toUpperCase() + name.slice(1)),
    value: { kind: "length", ...side },
  }));
}

/** A number that counts hundredths of the containing block, such as a text block's width. */
export const hundredths = (value, unit) =>
  unit === undefined && Number.isFinite(value) && value >= 0 ? { kind: "length", value, unit: "percent" } : undefined;

// --- Shapes ---

/** `NSTextContainer.exclusionPaths`: every path as one outline. */
export function mergedOutline(value, unit, options) {
  if (unit !== undefined || !Array.isArray(value)) return;
  if (!value.length) return word("none");
  const outlines = value.map((path) => pathOutline(path, undefined, options));
  if (outlines.some((outline) => outline?.kind !== "clipShape")) return;
  const segments = outlines.flatMap(({ clips }) => clips[0].shape.path.segments);
  return { kind: "clipShape", clips: [{ shape: { path: { segments } } }] };
}

// --- Lists ---

/** The background colors of an AppKit collection view. One color fills it. More make a
 * checkerboard of its items, and none may stand for the system's rows, so those stay open. */
export function gridColor(value, unit, { empty = "#00000000" }) {
  if (unit !== undefined || !Array.isArray(value) || value.length > 1) return;
  const fill = value.length ? color(value[0]) : empty;
  return fill ? { kind: "color", value: fill } : undefined;
}

const LETTER_CASE = /^(lower|upper)case([A-Z])/;
const COUNTERS = new Set([
  "decimal", "octal", "lower-alpha", "upper-alpha", "lower-latin", "upper-latin", "lower-roman", "upper-roman",
  "lower-hexadecimal", "upper-hexadecimal", "disc", "circle", "square", "box", "check", "diamond", "hyphen",
]);
/** The number the first item of the innermost list has. TextKit takes the start of the list
 * around it (measured on macOS 26), and counts from 1 when that is not above 0. */
function firstNumber(lists) {
  const list = lists.at(-2) ?? lists[0];
  const start = plain(list?.startingItemNumber ?? list?.args?.startingItemNumber);
  return Number.isInteger(start) && start > 1 ? start : 1;
}

/** `NSParagraphStyle.textLists`, outermost first, or one `NSTextList`: the marker of the
 * innermost. Its format writes the number as `{decimal}` and the like (NSTextList.h). */
export function listMarker(value, unit) {
  if (unit !== undefined || !value) return;
  const lists = [value].flat();
  const list = lists.at(-1);
  if (!list) return word("auto");
  const given = plain(list.markerFormat ?? list.args?.markerFormat);
  const options = [plain(list.listOptions ?? list.options ?? list.args?.options) ?? []].flat();
  if (typeof given !== "string") return;
  // `NSTextList.MarkerFormat.lowercaseAlpha` stands for `{lower-alpha}`.
  const named = given.replace(LETTER_CASE, (_, size, letter) => size + "-" + letter.toLowerCase());
  const format = COUNTERS.has(named) ? `{${named}}` : given;
  const names = [...format.matchAll(/\{([^}]*)\}/g)].map((match) => match[1]);
  if (!names.every((name) => COUNTERS.has(name))) return;
  const marker = quoted((options.includes("prependEnclosingMarker") ? "{enclosing}" : "") + format);
  const first = firstNumber(lists);
  return first === 1 ? marker : word(`${marker.value} ${first}`);
}

// --- Lights ---

const BLENDS = {
  Plus: "plus", SrcOver: "normal", Multiply: "multiply", Screen: "screen", Overlay: "overlay", Darken: "darken",
  Lighten: "lighten", ColorDodge: "color-dodge", ColorBurn: "color-burn", Hardlight: "hard-light", Softlight: "soft-light",
};
const placed = (position, height) => {
  const from = { local: "local", global: "global" }[position?.space] ?? (position?.anchor && "#" + position.anchor);
  return whole(["at", from, number(position?.offset?.x ?? 0), number(position?.offset?.y ?? 0), number(height)]);
};
const LIGHTS = {
  distant: (light) => [whole(["distant", number(light.directionX), number(light.directionY), number(light.directionZ)])],
  point: (light) => ["point", placed(light.position, light.elevation), whole(["falloff", number(light.falloffRadius)])],
  spot: (light) => [
    "spot",
    placed(light.position, light.elevation),
    whole(["falloff", number(light.falloffRadius)]),
    whole(["to", number(light.targetOffset?.x), number(light.targetOffset?.y)]),
    whole(["cone", number(light.coneAngleDegrees)]),
    whole(["penumbra", number(light.penumbra)]),
  ],
};
/** Compose `IlluminationScope.lights`, in the grammar of `surfaceLighting`. */
export function surfaceLights(value, unit) {
  if (unit !== undefined || !Array.isArray(value)) return;
  if (!value.length) return word("none");
  const lights = value.map((given) => {
    const light = given && lightFromAngles(given);
    if (!Object.hasOwn(LIGHTS, light?.type ?? "")) return;
    const [kind, ...rest] = LIGHTS[light.type](light);
    return whole([kind, whole(["color", color(light.color)]), whole(["intensity", number(light.intensity)]), ...rest]);
  });
  return lights.includes(undefined) ? undefined : quoted(lights.join(", "));
}

/** Compose `SurfaceMaterial`: its reflections that are on. */
export function surfaceReflection(value, unit) {
  if (unit !== undefined || !value || typeof value !== "object") return;
  const { diffuse, specular, fresnel } = chainedMaterial(value);
  const parts = [
    diffuse && whole(["diffuse", color(diffuse.color ?? diffuse)]),
    specular && whole(["specular", color(specular.color), number(specular.shininess)]),
    fresnel && whole(["fresnel", number(fresnel.reflectivity), number(fresnel.intensity ?? 1)]),
  ];
  const set = parts.filter((part, at) => part || [diffuse, specular, fresnel][at]);
  if (set.includes(undefined)) return;
  return set.length ? quoted(set.join(", ")) : word("none");
}

/** Compose `SurfaceGeometrySpec`: `{ relief, thickness, bevelWidth }` in dp. */
export function surfaceRelief(value) {
  const relief = plain(value.relief);
  if (!["flat", "convex", "concave"].includes(relief)) return;
  const text = whole([relief, number(value.thickness ?? 0), number(value.bevelWidth ?? 0)]);
  return text && quoted(text);
}

/** The blend mode of reflected light. */
export const lightBlend = (value, unit) =>
  unit === undefined && Object.hasOwn(BLENDS, value) ? word(BLENDS[value]) : undefined;

export const OPEN_PROPERTY_GROUPS = {
  layerEdges: [layerEdges, "The edges that a layer smooths are a list of its four, for a layer that may smooth them"],
  monochrome: [monochrome, "A monochrome effect needs an opaque color, its amount and its bias"],
  threshold: [threshold, "An alpha threshold needs its color and its amount"],
  invisibleMarks: [invisibleMarks, "The marks of invisible characters are switched on or off"],
  indicatorInsets: [indicatorInsets, "The insets of the two scroll indicators need equal shared edges and the text direction"],
};

export const OPEN_PROPERTY_KINDS = {
  markPositions,
  fontLeading,
  hundredths,
  multiplyFilter,
  luminanceFilter,
  matrixFields,
  layerPerspective,
  styleShadow,
  depthTurn,
  gridColor,
  byteMatrix,
  backdropBlur,
  mergedOutline,
  listMarker,
  surfaceLights,
  surfaceReflection,
  surfaceRelief,
  lightBlend,
};
