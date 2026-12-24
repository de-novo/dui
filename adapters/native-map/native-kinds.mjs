// Value kinds and groups for inputs whose value is a structure of the SDK: matrices,
// gradients, shapes, filters measured on Apple's renderer, and layer properties that only
// have a meaning together. A function returns `undefined` when a member is missing, unknown
// or out of range, so the whole fact stays unresolved instead of converting partly.
import { hasOnly, hex, isColor } from "./native-shapes.mjs";
import { typeOf } from "./value-types.mjs";
import { replicatorStep } from "./repeated-copies.mjs";
import { unitRect } from "./unit-rect.mjs";
import { appleLineHeight, lineHeightFactor } from "./line-height.mjs";
import { popoverRoom, reservedMargin } from "./anchored-boxes.mjs";
import { extendedEdges, safeAreaIgnore, safeAreaRegions } from "./safe-area.mjs";
import { tabStopSet } from "./tab-stops.mjs";
import { givenOutline } from "./given-outline.mjs";
import { outlineBox, outlineClip, shapePath } from "./apple-outlines.mjs";
import { pathOutline, vectorViewport } from "./vector-outline.mjs";
import { composeForeground } from "./foreground-layers.mjs";
import { OPEN_FLUTTER_KINDS } from "./open-flutter-kinds.mjs";
import { OPEN_PROPERTY_KINDS } from "./open-property-kinds.mjs";
import { meshLayers } from "./mesh-gradient.mjs";
import { imagePaint } from "./image-paint.mjs";
import { glassUnion, presence } from "./one-word-kinds.mjs";
import { isPlacedElsewhere, PLACED_KINDS } from "./placed-frames.mjs";

const finite = (arg) =>
  arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined;
const points = (arg) => {
  if (!arg || !Number.isFinite(arg.value)) return;
  return arg.unit === "dp" || (arg.unit === undefined && arg.value === 0) ? arg.value : undefined;
};
const dp = (value) => ({ value, unit: "dp" });
const percent = (share) => ({ value: Number((share * 100).toFixed(6)), unit: "percent" });
const length = (value) => ({ kind: "length", ...value });
const keyword = (value) => ({ kind: "keyword", value });
const short = (n) => Number(n.toFixed(6)) + 0;

// --- Filters ---

const filters = (...operations) => ({ kind: "filters", operations });
// One filter function whose amount is the value itself, or its complement for `invert`.
function filterAmount(value, unit, { filter, min = 0, max = Infinity }) {
  if (unit !== undefined || !Number.isFinite(value) || value < min || value > max) return;
  return filters({ kind: filter, amount: value });
}
const filterHue = (value, unit) =>
  unit === undefined && Number.isFinite(value)
    ? filters({ kind: "hueRotate", degrees: value })
    : undefined;
// The SDK's blur radius is the standard deviation of the Gaussian, as is the model's.
const filterBlur = (value, unit) => {
  const radius = points({ value, unit });
  return radius === undefined || radius < 0
    ? undefined
    : filters({ kind: "blur", radius: dp(radius) });
};
// SwiftUI adds the amount to every channel, where the model's brightness multiplies. A
// contrast about the middle grey and a multiplication together add a constant `b`: with
// `m = 1 + 2b`, `m * ((x - 0.5) / m + 0.5) = x + b`. The order keeps every intermediate
// value inside the range that is clamped, so only the final clamp takes effect.
function filterAdd(value, unit) {
  if (unit !== undefined || !Number.isFinite(value) || value < -1 || value > 1) return;
  if (value === 0) return filters({ kind: "brightness", amount: 1 });
  if (value > 0)
    return filters(
      { kind: "contrast", amount: short(1 / (1 + 2 * value)) },
      { kind: "brightness", amount: short(1 + 2 * value) },
    );
  return filters(
    { kind: "brightness", amount: short(1 / (1 - 2 * value)) },
    { kind: "contrast", amount: short(1 - 2 * value) },
  );
}
// A shadow of the drawn content. `radius` is a standard deviation; the model's `blur`, as
// in CSS, is twice that. An offset left out is zero.
function dropShadow({ color, radius, x = { value: 0 }, y = { value: 0 }, opacity = { value: 1 } }) {
  const [dx, dy, sigma, share] = [points(x), points(y), points(radius), finite(opacity)];
  if (![dx, dy, sigma, share].every((n) => n !== undefined) || sigma < 0 || share < 0 || share > 1)
    return;
  if (!isColor(color?.value) || color.unit !== undefined) return;
  const ink = [...color.value.slice(0, 3), Math.round(color.value[3] * share)];
  return { kind: "dropShadow", x: dp(dx), y: dp(dy), blur: dp(2 * sigma), color: hex(ink) };
}
function filterShadow(value) {
  const shadow = dropShadow(value);
  return shadow && filters(shadow);
}

// --- Transforms ---

const operations = (...list) => ({ kind: "transforms", operations: list });
function matrixTransform(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || !value.every(Number.isFinite)) return;
  const items = value.map(short);
  if (items.length === 6)
    return operations({
      matrix: Object.fromEntries([..."abcdef"].map((name, i) => [name, items[i]])),
    });
  // `ProjectionTransform` is 3 by 3: it moves points of the plane, with a perspective.
  if (items.length === 9) {
    const [a, b, p, c, d, q, x, y, w] = items;
    return operations({ matrix3d: [a, b, 0, p, c, d, 0, q, 0, 0, 1, 0, x, y, 0, w] });
  }
  return items.length === 16 ? operations({ matrix3d: items }) : undefined;
}

// NSView.h: `frameRotation` and `frameCenterRotation` count degrees counterclockwise in a
// superview whose y axis points up, and clockwise in a flipped one.
const turn = (value, unit, { yAxis }) =>
  (unit === undefined || unit === "deg") && Number.isFinite(value)
    ? operations({ rotate: { degrees: short(yAxis === "down" ? value : -value) || 0 } })
    : undefined;
// The vertical place of the frame's origin: its lower edge, or its upper one when flipped.
const frameOriginY = (value, unit, { yAxis }) =>
  Number.isFinite(value) ? length(percent(yAxis === "down" ? 0 : 1)) : undefined;

// --- Lengths and numbers ---

// A share of the element's own box, such as a unit point coordinate.
const share = (value, unit) =>
  unit === undefined && Number.isFinite(value) ? length(percent(value)) : undefined;
// A value that is the negative of another length, such as a trailing indent.
const negativeDp = (value, unit) => {
  const given = points({ value, unit });
  return given === undefined || given > 0 ? undefined : length(dp(-given + 0));
};
// `NSAttributedString.Key.expansion` is the natural logarithm of the stretch.
const exponent = (value, unit) =>
  unit === undefined && Number.isFinite(value) && Math.abs(value) < 10
    ? { kind: "number", value: short(Math.exp(value)) }
    : undefined;
// `NSAttributedString.Key.superscript` counts steps up, or down when it is negative. Measured on macOS
// 26.5 in three families at 10 to 400 points: each is 0.4 of the line that the font has by itself.
const scriptSteps = (value, unit) =>
  unit === undefined && Number.isInteger(value) ? length(percent(value * 0.4)) : undefined;
// `NSAttributedString.Key.strokeWidth` is a percentage of the font size. A negative width
// strokes the outline of filled glyphs, a positive one draws only the outline.
const strokePercent = (value, unit) =>
  unit === undefined && Number.isFinite(value)
    ? length({ value: short(Math.abs(value) / 100), unit: "em" })
    : undefined;
const strokeOnly = (value, unit) =>
  unit === undefined && Number.isFinite(value)
    ? value > 0
      ? { kind: "color", value: "#00000000" }
      : keyword("currentcolor")
    : undefined;

// --- Text lines ---

// An `NSUnderlineStyle` option set: one line kind, an optional dash pattern. `line` names
// the decoration that a nonempty set draws.
const LINES = { single: "solid", thick: "solid", double: "double" };
const PATTERNS = { patternDot: "dotted", patternDash: "dashed" };
function underline(value, unit) {
  const given = value === 0 ? [] : Array.isArray(value) ? value : [value];
  // `byWord` says where a line is drawn, not how.
  const names = given.filter((name) => name !== "byWord");
  if (unit !== undefined || new Set(names).size !== names.length) return;
  const lines = names.filter((name) => Object.hasOwn(LINES, name));
  const patterns = names.filter((name) => Object.hasOwn(PATTERNS, name));
  if (lines.length + patterns.length !== names.length || lines.length > 1 || patterns.length > 1)
    return;
  // A pattern without a line draws nothing.
  if (!lines.length) return { none: true };
  if (patterns.length && lines[0] === "double") return;
  return {
    style: patterns.length ? PATTERNS[patterns[0]] : LINES[lines[0]],
    thick: lines[0] === "thick",
  };
}
const underlineLine = (value, unit, { line }) => {
  const set = underline(value, unit);
  return set && keyword(set.none ? "none" : line);
};
const underlineStyle = (value, unit) => {
  const set = underline(value, unit);
  return set && keyword(set.none ? "solid" : set.style);
};

// --- Gradients ---

function stopsAlong(line, at) {
  const { colors, stops } = line;
  if (
    !Array.isArray(colors) ||
    colors.length < 2 ||
    !colors.every((c) => isColor(c) && c[3] === 255)
  )
    return;
  if (stops !== null && (!Array.isArray(stops) || stops.length !== colors.length)) return;
  const places = stops ?? colors.map((_, k) => k / (colors.length - 1));
  if (!places.every((t, k) => Number.isFinite(t) && t >= 0 && t <= 1 && (!k || t >= places[k - 1])))
    return;
  return colors.map((color, k) => ({ color: hex(color), start: at(places[k]) }));
}
const centerOf = ({ x, y }) => ({ x: { alignment: x }, y: { alignment: y } });
const layer = (paint) => ({ kind: "fillLayers", layers: [{ paint }] });
const GRADIENTS = {
  radialGradient: (g) => {
    const { startRadius, endRadius } = g;
    if (!(startRadius >= 0) || !(endRadius > startRadius)) return;
    const stops = stopsAlong(g, (t) => dp(short(startRadius + t * (endRadius - startRadius))));
    const radius = { x: dp(endRadius), y: dp(endRadius) };
    return (
      stops &&
      layer({
        kind: "radialGradient",
        shape: "circle",
        extent: "farthestSide",
        radius,
        center: centerOf(g.center),
        stops,
      })
    );
  },
  ellipticalGradient: (g) => {
    const { startFraction, endFraction } = g;
    if (!(startFraction >= 0) || !(endFraction > startFraction)) return;
    const stops = stopsAlong(g, (t) =>
      percent((startFraction + t * (endFraction - startFraction)) / endFraction),
    );
    const radius = { x: percent(endFraction), y: percent(endFraction) };
    return (
      stops &&
      layer({
        kind: "radialGradient",
        shape: "ellipse",
        extent: "farthestSide",
        radius,
        center: centerOf(g.center),
        stops,
      })
    );
  },
  // Angles count clockwise from the right edge; the model counts from the top. Only a full
  // turn has one meaning for the colors outside the given angles.
  angularGradient: (g) => {
    if (Math.abs(g.endAngle - g.startAngle - 360) > 1e-6) return;
    const stops = stopsAlong(g, percent);
    return (
      stops &&
      layer({
        kind: "conicGradient",
        fromAngle: short(g.startAngle + 90),
        center: centerOf(g.center),
        stops,
      })
    );
  },
  meshGradient: meshLayers,
};
const PAINTS = { ...GRADIENTS, imagePaint };
const gradientFill = (value, unit) => {
  const type = typeOf(value);
  return unit === undefined && Object.hasOwn(PAINTS, type ?? "") ? PAINTS[type](value) : undefined;
};

// `[GridItem]`: a fixed size, or a flexible one between two bounds.
function gridItems(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || !value.length || value.length > 1000) return;
  const tracks = value.map((item) => {
    const size = item?.size?.value;
    if (size?.fixed) {
      const width = points(size.fixed);
      return width === undefined || width < 0 ? undefined : dp(width);
    }
    if (!size?.flexible || size.flexible.maximum?.value !== "infinity") return;
    const least = points(size.flexible.minimum);
    return least === undefined || least < 0 ? undefined : { min: dp(least), max: { fr: 1 } };
  });
  return tracks.includes(undefined) ? undefined : { kind: "tracks", tracks };
}
// The space after each column. The model has one gap, so every item must agree.
function gridItemGap(value, unit) {
  if (unit !== undefined || !Array.isArray(value) || !value.length) return;
  const gaps = value.slice(0, Math.max(1, value.length - 1)).map((item) => points(item?.spacing));
  return gaps.includes(undefined) || new Set(gaps).size > 1 || gaps[0] < 0
    ? undefined
    : length(dp(gaps[0]));
}

// --- Shapes ---

// The rounded shapes keep their box, so a clip to one is a corner radius and a clipped
// overflow. Circles and ellipses are inscribed in the box and are clip shapes.
const RADII = {
  rectangle: () => dp(0),
  capsule: () => dp(9999),
  roundedRectangle: ({ cornerRadius }) =>
    points(cornerRadius) >= 0 ? dp(points(cornerRadius)) : undefined,
};
const CORNERS = {
  topLeft: "topLeading",
  topRight: "topTrailing",
  bottomRight: "bottomTrailing",
  bottomLeft: "bottomLeading",
};
function cornerRadii(shape, direction) {
  if (typeOf(shape) !== "box") return;
  const kind = shape.kind.value;
  if (Object.hasOwn(RADII, kind)) {
    const radius = RADII[kind](shape);
    return radius && Object.fromEntries(Object.keys(CORNERS).map((corner) => [corner, radius]));
  }
  if (kind !== "unevenRoundedRectangle") return;
  const read = (name) => points(shape[name + "Radius"] ?? { value: 0 });
  const physical = shape.physical?.value === true;
  const output = {};
  for (const [corner, name] of Object.entries(CORNERS)) {
    // The leading side is the left one from left to right. Equal sides need no direction.
    const other = name.replace(/Leading|Trailing/, (side) =>
      side === "Leading" ? "Trailing" : "Leading",
    );
    if (!physical && !["ltr", "rtl"].includes(direction) && read(name) !== read(other)) return;
    const radius = read(physical ? corner : direction === "rtl" ? other : name);
    if (radius === undefined || radius < 0) return;
    output[corner] = dp(radius);
  }
  return output;
}
const shapeRadius = (value, unit, { corner, direction }) => {
  const radii = unit === undefined ? cornerRadii(value, direction) : undefined;
  return radii && length(radii[corner]);
};
const shapeCorner = (value, unit) => {
  if (unit !== undefined || !cornerRadii(value, "ltr")) return;
  const style =
    value.style?.value ?? (value.kind.value === "rectangle" ? "circular" : "continuous");
  return { circular: { kind: "number", value: 1 }, continuous: keyword("continuous") }[style];
};
const shapeOverflow = (value, unit) =>
  unit === undefined && cornerRadii(value, "ltr") ? keyword("clip") : undefined;
const concentricMinimum = (value, unit) =>
  unit === undefined && typeOf(value) === "concentricShape"
    ? length(dp(points(value.minimum)))
    : undefined;
const clip = (shape) => ({ kind: "clipShape", clips: [{ shape }] });
const shapeClip = (value, unit) => {
  if (unit !== undefined || typeOf(value) !== "inscribed") return;
  if (value.kind.value === "circle") return clip({ circle: { radius: "closestSide" } });
  if (value.kind.value === "ellipse")
    return clip({ ellipse: { radiusX: "closestSide", radiusY: "closestSide" } });
};
const shapeSquare = (value, unit) =>
  unit === undefined && typeOf(value) === "inscribed" && value.kind.value === "circle"
    ? { kind: "length", ...percent(0.5) }
    : undefined;

// CALayer.h: `maskedCorners` names the corners that receive the corner radius. The names
// count along the layer's axes, whose y axis points down in UIKit.
const MASKED = {
  TopLeft: "MinXMinY",
  TopRight: "MaxXMinY",
  BottomLeft: "MinXMaxY",
  BottomRight: "MaxXMaxY",
};
function maskedRadius(value, unit, { corner, radius, siblings, yAxis }) {
  const names = Array.isArray(value) ? value : [value];
  const known = Object.values(MASKED).map((name) => "layer" + name + "Corner");
  if (unit !== undefined || yAxis !== "down" || !names.every((name) => known.includes(name)))
    return;
  const set = names.includes("layer" + MASKED[corner] + "Corner");
  const given = [radius, radius.replace(/^iOS/, "macOS")]
    .map((input) => siblings?.(input))
    .find(Boolean);
  if (!set || !given) return length(dp(0));
  const own = points(given);
  return own === undefined || own < 0 ? undefined : length(dp(own));
}

const KINDS = {
  givenOutline,
  filterAmount,
  filterHue,
  filterBlur,
  filterAdd,
  filterShadow,
  matrixTransform,
  turn,
  frameOriginY,
  share,
  negativeDp,
  exponent,
  scriptSteps,
  strokePercent,
  strokeOnly,
  underlineLine,
  underlineStyle,
  gradientFill,
  gridItems,
  gridItemGap,
  shapeRadius,
  shapeCorner,
  concentricMinimum,
  shapeOverflow,
  shapeClip,
  shapeSquare,
  outlineBox,
  outlineClip,
  shapePath,
  maskedRadius,
  replicatorStep,
  safeAreaIgnore,
  safeAreaRegions,
  extendedEdges,
  reservedMargin,
  popoverRoom,
  pathOutline,
  ...OPEN_PROPERTY_KINDS,
  ...PLACED_KINDS,
  ...OPEN_FLUTTER_KINDS,
  presence,
  glassUnion,
  composeForeground,
  unitRect,
  appleLineHeight,
  lineHeightFactor,
};
export const NATIVE_KINDS = new Set(Object.keys(KINDS));
export const convertKind = (kind, value, unit, options) => KINDS[kind](value, unit, options);

// --- Groups: properties of one view or layer that only have a meaning together ---

const lastParts = (entries) => {
  const parts = new Map();
  for (const { fact, rule } of entries) parts.set(rule.part, fact);
  return parts;
};
const absent = Symbol("absent");
const part = (parts, name, read, fallback) => {
  const fact = parts.get(name);
  return fact === undefined ? fallback : (read(fact) ?? absent);
};

// CALayer.h: the shadow color defaults to opaque black, the opacity to 0, the offset to
// (0, -3) and the radius to 3. The layer's own drawing casts it, and a layer that masks to
// its bounds hides it. The offset's axis points down in UIKit; elsewhere the fact says so.
function layerShadow(entries) {
  const parts = lastParts(entries);
  const flipped = [...parts.values()].every(
    (fact) => fact.platform === "iOS" || fact.yAxis === "down",
  );
  const size = (fact) =>
    hasOnly(fact.value, ["width", "height"]) && fact.unit === undefined ? fact.value : undefined;
  const opacity = part(
    parts,
    "opacity",
    (f) => (finite(f) === undefined ? undefined : { value: f.value }),
    { value: 0 },
  );
  const radius = part(
    parts,
    "radius",
    (f) => (points(f) === undefined ? undefined : dp(f.value)),
    dp(3),
  );
  const offset = part(parts, "offset", size, { width: dp(0), height: dp(-3) });
  const color = part(parts, "color", (f) => (isColor(f.value) ? { value: f.value } : undefined), {
    value: [0, 0, 0, 255],
  });
  const clips = part(parts, "clips", (f) => (typeof f.value === "boolean" ? f : undefined), {
    value: false,
  });
  if ([opacity, radius, offset, color, clips].includes(absent)) return;
  if (clips.value || opacity.value === 0) return [{ property: "filter", value: filters() }];
  if (!flipped && points(offset.height) !== 0) return;
  const shadow = dropShadow({ color, radius, opacity, x: offset.width, y: offset.height });
  if (!shadow) return;
  // A path casts the shadow in place of what the layer draws (`shadowOutline`).
  const path = entries[0].fact.siblings?.(`${entries[0].fact.platform}/QuartzCore.CALayer.shadowPath`)?.value;
  return path ? outlinedShadow(shadow) : [{ property: "filter", value: filters(shadow) }];
}

function outlinedShadow({ x, y, blur, color }) {
  const lengths = { shadowX: x, shadowY: y, shadowBlur: blur, shadowSpread: dp(0) };
  return [
    ...Object.entries(lengths).map(([property, length]) => ({ property, value: { kind: "length", ...length } })),
    { property: "shadowColor", value: { kind: "color", value: color } },
  ];
}

// The geometry properties of a layer-backed view: its size is `bounds`, its place is the
// `position` of its anchor point in the superview, and `frame` is computed from both and
// sets both (CALayer.h). They apply in assignment order.
function layerFrame(entries) {
  const anchor = { x: 0.5, y: 0.5 };
  let size,
    position,
    moved,
    anchored,
    flipped = true;
  const point = (value) =>
    hasOnly(value, ["x", "y"]) && points(value.x) !== undefined && points(value.y) !== undefined
      ? { x: points(value.x), y: points(value.y) }
      : undefined;
  const extent = (value) =>
    points(value?.width) >= 0 && points(value?.height) >= 0
      ? { width: points(value.width), height: points(value.height) }
      : undefined;
  for (const { fact, rule } of entries) {
    const { value, unit } = fact;
    if (unit !== undefined) return;
    if (rule.part === "frame") {
      if (!hasOnly(value, ["x", "y", "width", "height"])) return;
      const origin = point({ x: value.x, y: value.y });
      size = extent(value);
      if (!origin || !size) return;
      position = { x: origin.x + anchor.x * size.width, y: origin.y + anchor.y * size.height };
      flipped &&= fact.platform === "iOS" || fact.yAxis === "down";
    } else if (rule.part === "bounds") {
      // A moved bounds origin scrolls the content, which is not a size.
      if (!hasOnly(value, ["x", "y", "width", "height"])) return;
      if ((value.x && points(value.x) !== 0) || (value.y && points(value.y) !== 0)) return;
      size = extent(value);
      if (!size) return;
    } else if (rule.part === "size") {
      size = hasOnly(value, ["width", "height"]) ? extent(value) : undefined;
      if (!size) return;
    } else if (rule.part === "center") {
      position = point(value);
      if (!position) return;
      moved = true;
      flipped &&= fact.platform === "iOS" || fact.yAxis === "down";
    } else if (rule.part === "anchor") {
      if (
        !hasOnly(value, ["x", "y"]) ||
        finite(value.x) === undefined ||
        finite(value.y) === undefined
      )
        return;
      anchor.x = value.x.value;
      anchor.y = value.y.value;
      anchored = true;
    } else return;
  }
  const output = [];
  // Constraints and an autoresizing mask start from the frame, or take its place.
  const placed = isPlacedElsewhere(entries[0].fact);
  if (placed) [size, position] = [];
  // A center alone does not place an edge.
  if (position && (!size || !flipped)) return;
  const add = (property, value) => output.push({ property, value });
  if (position) {
    add("position", keyword("absolute"));
    add("left", length(dp(short(position.x - anchor.x * size.width))));
    add("top", length(dp(short(position.y - anchor.y * size.height))));
  }
  if (size) {
    add("width", length(dp(size.width)));
    add("height", length(dp(size.height)));
    add("boxSizing", keyword("border-box"));
  }
  if (anchored) {
    add("transformOriginX", length(percent(anchor.x)));
    add("transformOriginY", length(percent(anchor.y)));
  }
  return moved || placed || output.length ? output : undefined;
}

// NSParagraphStyle.h: the first line starts at `firstLineHeadIndent` and the other lines at
// `headIndent`, both from the leading margin. A trailing indent of 0 or less counts from
// the trailing margin; a positive one is a line width, which needs the container.
function paragraphIndent(entries) {
  const parts = lastParts(entries);
  const [first, head, tail] = ["first", "head", "tail"].map((name) => part(parts, name, points, 0));
  if ([first, head, tail].includes(absent) || first < 0 || head < 0 || tail > 0) return;
  return [
    { property: "textIndent", value: length(dp(first - head)) },
    { property: "paddingStart", value: length(dp(head)) },
    { property: "paddingEnd", value: length(dp(-tail + 0)) },
  ];
}

// CAGradientLayer.h: an axial gradient from (0.5, 0) to (0.5, 1) unless the points say
// otherwise, with evenly spread colors unless `locations` places them.
function layerGradient(entries, axisGradient) {
  const parts = lastParts(entries);
  const point = (f) =>
    hasOnly(f.value, ["x", "y"]) &&
    finite(f.value.x) !== undefined &&
    finite(f.value.y) !== undefined
      ? { x: f.value.x.value, y: f.value.y.value }
      : undefined;
  const colors = part(
    parts,
    "colors",
    (f) => (Array.isArray(f.value) ? f.value : undefined),
    absent,
  );
  const stops = part(
    parts,
    "locations",
    (f) => (f.value === null || Array.isArray(f.value) ? { list: f.value } : undefined),
    { list: null },
  );
  const begin = part(parts, "startPoint", point, { x: 0.5, y: 0 });
  const end = part(parts, "endPoint", point, { x: 0.5, y: 1 });
  const type = part(parts, "type", (f) => (f.value === "axial" ? f : undefined), {});
  if ([colors, stops, begin, end, type].includes(absent)) return;
  const value = axisGradient({ colors, stops: stops.list, begin, end }, "unit");
  return value && [{ property: "fillLayers", value }];
}

export const NATIVE_GROUPS = {
  layerShadow: [
    layerShadow,
    "Layer shadow properties are invalid, or the direction of the y axis is not known",
  ],
  layerFrame: [
    layerFrame,
    "A view position needs its size, and the direction of the superview's y axis",
  ],
  paragraphIndent: [
    paragraphIndent,
    "A paragraph indent is invalid or needs the width of the text container",
  ],
  layerGradient: [layerGradient, "The layer gradient is incomplete, slanted or not opaque"],
  tabStopSet: [
    tabStopSet,
    "A tab stop is invalid, two share a place, or its side needs the text direction",
  ],
  vectorViewport: [vectorViewport, "A vector viewport needs its width and its height"],
};
