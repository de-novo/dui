// Conversions of Android and Jetpack Compose value objects: corner shapes, brushes,
// drawables and tonal surfaces. Each returns a model value, `undefined` when
// the value is unknown or needs layout data, or `NOTHING` when the value is known and does
// not touch the property the write names.
import { hasOnly, hex, isColor } from "./native-shapes.mjs";
import { NOTHING, OPEN_ANDROID_KINDS } from "./open-android-kinds.mjs";
import { byteMatrix } from "./open-property-kinds.mjs";
import { polygonCorners, polygonPoints } from "./polygon-shape.mjs";

export { NOTHING };

const UNITS = ["dp", "px", "sp"];
const round = (n) => Number(n.toFixed(6));
const isLength = (arg, units = UNITS) =>
  hasOnly(arg, ["value", "unit"]) &&
  Number.isFinite(arg.value) &&
  arg.value >= 0 &&
  units.includes(arg.unit);
const length = (value, unit) => ({ kind: "length", value, unit });
const keyword = (value) => ({ kind: "keyword", value });

// ---- Compose corner shapes ----
//
// `{shape, corners}` holds the class name of `androidx.compose.foundation.shape` and its
// `CornerSize` values: a length, or `percent` of the shape's smaller side
// (`CornerSize(percent: Int)`: "The corner size in percent of the shape's smaller side").
const RELATIVE = {
  topLeft: "topStart",
  topRight: "topEnd",
  bottomRight: "bottomEnd",
  bottomLeft: "bottomStart",
};
const MIRROR = {
  topStart: "topEnd",
  topEnd: "topStart",
  bottomEnd: "bottomStart",
  bottomStart: "bottomEnd",
};
const SHAPES = {
  RoundedCornerShape: { cut: false, relative: true },
  AbsoluteRoundedCornerShape: { cut: false, relative: false },
  CutCornerShape: { cut: true, relative: true },
  AbsoluteCutCornerShape: { cut: true, relative: false },
};
// Half of the smaller side rounds the side completely. CSS and the model reach the same
// outline with a radius that no box side exceeds, because both scale radii that do not fit.
const FULL = { value: 9999, unit: "dp" };

// `CornerBasedShape` shrinks the two corners of the start side, and those of the end side,
// when together they exceed the smaller side. A share and a length only fit when the share
// leaves half of the side.
function fitted(given, relative) {
  const pairs = relative
    ? [["topStart", "bottomStart"], ["topEnd", "bottomEnd"]]
    : [["topLeft", "bottomLeft"], ["topRight", "bottomRight"]];
  const output = { ...given };
  for (const pair of pairs) {
    const shares = pair.map((name) => (given[name].unit === "percent" ? given[name].value : 0));
    const sum = shares[0] + shares[1];
    if (sum > 100)
      pair.forEach((name, at) => {
        output[name] = { value: round((shares[at] * 100) / sum), unit: "percent" };
      });
    else if (pair.some((name, at) => shares[at] > 50 && given[pair[1 - at]].unit !== "percent" && given[pair[1 - at]].value > 0))
      return;
  }
  return output;
}

// The four physical corners, or undefined. `RectangleShape` has square corners.
function corners(shape, direction) {
  shape = polygonCorners(shape) ?? shape;
  if (shape === "RectangleShape") return { cut: false, corners: undefined };
  if (shape === "CircleShape") shape = { shape: "RoundedCornerShape", corners: 50 };
  if (!hasOnly(shape, ["shape", "corners"]) || !Object.hasOwn(SHAPES, shape.shape)) return;
  const { cut, relative } = SHAPES[shape.shape];
  const names = Object.keys(relative ? MIRROR : RELATIVE);
  let given =
    shape.corners === 50
      ? Object.fromEntries(names.map((n) => [n, { value: 50, unit: "percent" }]))
      : shape.corners;
  if (
    !hasOnly(given, names) ||
    names.some((name) => !isLength(given[name], ["dp", "px", "percent"]))
  )
    return;
  given = fitted(given, relative);
  if (!given) return;
  const list = names.map((name) => given[name]);
  const output = {};
  const full = list.every(({ value, unit }) => unit === "percent" && value >= 50);
  for (const [physical, logical] of Object.entries(RELATIVE)) {
    let size = given[relative ? logical : physical];
    if (relative) {
      const other = given[MIRROR[logical]];
      if (direction === "rtl") size = other;
      else if (direction !== "ltr" && (other.value !== size.value || other.unit !== size.unit))
        return;
    }
    if (size.unit === "percent") {
      if (size.value === 0) size = { value: 0, unit: "dp" };
      else if (full && !cut) size = FULL;
    }
    output[physical] = { value: size.value, unit: size.unit };
  }
  const share = Object.values(output).some(({ unit }) => unit === "percent");
  return { cut, share, corners: output };
}

// Why a clip has no form in the model, for the shapes that need the laid-out size: a clip
// shape's own radii count from each side.
export function modelGap(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return;
  if (
    !Object.hasOwn(SHAPES, value.shape ?? "") ||
    value.corners === null ||
    typeof value.corners !== "object"
  ) {
    for (const inner of Object.values(value)) {
      const gap = modelGap(inner);
      if (gap) return gap;
    }
    return;
  }
  const list = Object.values(value.corners);
  const share = list.some((corner) => corner?.unit === "percent" && corner.value > 0);
  const full = list.every((corner) => corner?.unit === "percent" && corner.value >= 50);
  if (share && (!full || SHAPES[value.shape].cut))
    return "Not converted: a clip shape in the model has no corner size as a share of its smaller side";
}

// A `graphicsLayer` shape only outlines the shadow, so it matters when the layer has one.
// The value is then `{shape, elevation}`.
const outlined = (value) => (typeof value?.shape === "object" ? value.shape.value : value);
const flat = (value) =>
  value === null || (typeof value?.shape === "object" && value.elevation?.value === 0);

function composeCorner(value, unit, { corner, direction }) {
  if (unit !== undefined) return;
  if (flat(value)) return NOTHING;
  value = outlined(value);
  const shape = corners(value, direction);
  if (!shape) return;
  if (!shape.corners) return length(0, "dp");
  return length(shape.corners[corner].value, shape.corners[corner].unit);
}

// The model writes a cut corner as a superellipse exponent of 0 (CSS `bevel`).
function composeCornerStyle(value, unit, { direction }) {
  if (unit !== undefined) return;
  if (flat(value)) return NOTHING;
  value = outlined(value);
  const shape = corners(value, direction);
  if (!shape) return;
  return shape.cut ? { kind: "number", value: 0 } : NOTHING;
}

// A share counts from the smaller side of the shape, not from the side the radius lies on.
function composeCornerBasis(value, unit, { direction }) {
  if (unit !== undefined) return;
  if (flat(value)) return NOTHING;
  const shape = corners(outlined(value), direction);
  if (!shape) return;
  return shape.share ? keyword("short-side") : NOTHING;
}

function composeClip(value, unit, { direction }) {
  if (unit !== undefined) return;
  const polygon = polygonPoints(value);
  if (polygon) return { kind: "clipShape", clips: [{ shape: polygon }] };
  const shape = corners(value, direction);
  if (!shape || shape.cut || shape.share) return;
  const zero = { value: 0, unit: "dp" };
  const inset = { top: zero, right: zero, bottom: zero, left: zero };
  if (shape.corners)
    inset.round = Object.fromEntries(
      Object.entries(shape.corners).map(([name, r]) => [name, { x: r, y: r }]),
    );
  return { kind: "clipShape", clips: [{ shape: { inset } }] };
}

// ---- Compose brushes ----
//
// `{brush, colors | colorStops, ...}` holds a `Brush.Companion` function name and its resolved
// arguments, with offsets in pixels and `null` for Compose's infinite or unspecified default.
// Both Skia (`kInterpolateColorsInPremul_Flag` in libs/hwui/jni/Shader.cpp) and CSS
// interpolate premultiplied colors, so translucent stops convert too.
// The tile mode says what lies outside the two ends: the end colors, the gradient again,
// the gradient forwards and backwards, or nothing.
function stops({ colors, colorStops, tileMode = "Clamp" }, at) {
  const list = colorStops ?? colors?.map((color, k) => [k / (colors.length - 1), color]);
  if (!Array.isArray(list) || list.length < 2 || list.length > 256) return;
  const output = [];
  let last = -Infinity;
  for (const stop of list) {
    if (!Array.isArray(stop) || stop.length !== 2) return;
    const [offset, color] = stop;
    if (!Number.isFinite(offset) || offset < 0 || offset > 1 || offset < last || !isColor(color))
      return;
    last = offset;
    output.push([offset, hex(color)]);
  }
  if (tileMode !== "Clamp") {
    if (output[0][0] > 0) output.unshift([0, output[0][1]]);
    if (last < 1) output.push([1, output.at(-1)[1]]);
  }
  if (tileMode === "Mirror")
    output.push(...output.map(([offset, color]) => [2 - offset, color]).reverse());
  if (tileMode === "Decal") {
    output.unshift([0, "#00000000"]);
    output.push([1, "#00000000"]);
  }
  return output.map(([offset, color]) => ({ color, start: at(offset) }));
}
const percent = (offset) => ({ value: round(offset * 100), unit: "percent" });
const isPixels = (n) => n === null || Number.isFinite(n);
const REPEATS = { Clamp: false, Repeated: true, Mirror: true, Decal: false };

function axisBrush(brush, angle, start, end) {
  const { tileMode = "Clamp" } = brush;
  if (!Object.hasOwn(REPEATS, tileMode) || !isPixels(start) || !isPixels(end)) return;
  // The default end is infinite and stands for the far edge of the drawn area.
  if (end === null && start !== 0) return;
  // A gradient over the whole area leaves nothing for the tile mode.
  if (end === null) brush = { ...brush, tileMode: "Clamp" };
  const at =
    end === null ? percent : (t) => ({ value: round(start + t * (end - start)), unit: "px" });
  if (end !== null && end <= start) return;
  const list = stops(brush, at);
  return (
    list && {
      kind: "linearGradient",
      angle,
      stops: list,
      ...(end !== null && REPEATS[tileMode] ? { repeating: true } : {}),
    }
  );
}

const isPoint = (p) => hasOnly(p, ["x", "y"]) && isPixels(p.x) && isPixels(p.y);
const MIDDLE = { x: { alignment: 0.5 }, y: { alignment: 0.5 } };
const centre = (point) => {
  if (point === undefined || point === null) return MIDDLE;
  if (!isPoint(point) || point.x === null || point.y === null) return;
  const axis = (value) => ({ alignment: 0, offset: { value, unit: "px" } });
  return { x: axis(point.x), y: axis(point.y) };
};

const BRUSHES = {
  solidColor: (b) =>
    hasOnly(b, ["brush", "color"]) && isColor(b.color)
      ? { kind: "solid", color: hex(b.color) }
      : undefined,
  horizontalGradient: (b) =>
    hasOnly(b, ["brush", "colors", "colorStops", "startX", "endX", "tileMode"])
      ? axisBrush(b, 90, b.startX ?? 0, b.endX ?? null)
      : undefined,
  verticalGradient: (b) =>
    hasOnly(b, ["brush", "colors", "colorStops", "startY", "endY", "tileMode"])
      ? axisBrush(b, 180, b.startY ?? 0, b.endY ?? null)
      : undefined,
  // Only a line along one axis is independent of the drawn size.
  linearGradient: (b) => {
    if (!hasOnly(b, ["brush", "colors", "colorStops", "start", "end", "tileMode"])) return;
    const start = b.start ?? { x: 0, y: 0 };
    const end = b.end ?? { x: null, y: null };
    if (!isPoint(start) || !isPoint(end)) return;
    if (start.x === end.x && start.x !== null) return axisBrush(b, 180, start.y, end.y);
    if (start.y === end.y && start.y !== null) return axisBrush(b, 90, start.x, end.x);
  },
  // The default radius reaches the nearest side: `ShaderBrush` replaces an infinite radius
  // with half the smaller side of the drawn size.
  radialGradient: (b) => {
    if (!hasOnly(b, ["brush", "colors", "colorStops", "center", "radius", "tileMode"])) return;
    const { radius = null, tileMode = "Clamp" } = b;
    const center = centre(b.center);
    if (
      !center ||
      !Object.hasOwn(REPEATS, tileMode) ||
      !isPixels(radius) ||
      (radius !== null && radius <= 0)
    )
      return;
    if (radius === null && center !== MIDDLE) return;
    const list = stops(b, percent);
    const size = { value: radius, unit: "px" };
    return (
      list && {
        kind: "radialGradient",
        shape: "circle",
        extent: "closestSide",
        center,
        stops: list,
        ...(radius === null ? {} : { radius: { x: size, y: size } }),
        ...(REPEATS[tileMode] ? { repeating: true } : {}),
      }
    );
  },
  // A sweep starts at three o'clock and runs clockwise. The model's 0 is twelve o'clock.
  sweepGradient: (b) => {
    if (!hasOnly(b, ["brush", "colors", "colorStops", "center"])) return;
    const center = centre(b.center);
    const list = stops(b, percent);
    return center && list && { kind: "conicGradient", fromAngle: 90, center, stops: list };
  },
};

const paint = (brush) =>
  brush !== null && typeof brush === "object" && Object.hasOwn(BRUSHES, brush.brush ?? "")
    ? BRUSHES[brush.brush](brush)
    : undefined;

function composeBrush(value, unit) {
  if (unit !== undefined) return;
  if (value?.brush === "composite") {
    // `Brush.composite(dst, src, blendMode)` draws `src` over `dst`.
    if (!hasOnly(value, ["brush", "dst", "src", "blendMode"]) || value.blendMode !== "SrcOver")
      return;
    const layers = [paint(value.src), paint(value.dst)];
    return layers.every(Boolean)
      ? { kind: "fillLayers", layers: layers.map((p) => ({ paint: p })) }
      : undefined;
  }
  const only = paint(value);
  return only && { kind: "fillLayers", layers: [{ paint: only }] };
}

// A line or text color. A gradient along a stroke or through glyphs has no single color.
function composeBrushColor(value, unit) {
  if (unit !== undefined) return;
  if (isColor(value)) return { kind: "color", value: hex(value) };
  const only = paint(value);
  return only?.kind === "solid" ? { kind: "color", value: only.color } : undefined;
}

// ---- Compose shadows ----
//
// Arguments of `androidx.compose.ui.graphics.shadow.Shadow`, with lengths in dp. Android
// blurs with a Gaussian of `radius * 0.57735 + 0.5` (Skia `ConvertRadiusToSigma`), and the
// CSS radius of the model is twice the sigma.
const sigma = (radius) => (radius > 0 ? radius * 0.57735 + 0.5 : 0);
const numberOf = (arg) =>
  arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined;
const ZERO = { value: 0, unit: "dp" };
function composeBoxShadow(
  { radius, spread = ZERO, x = ZERO, y = ZERO, color, alpha = { value: 1 }, blendMode },
  unit,
  { inset },
) {
  const lengths = [x, y, radius, spread];
  if (!lengths.every((n) => n?.unit === "dp" && Number.isFinite(n.value)) || radius.value < 0)
    return;
  const opacity = numberOf(alpha);
  if (!(opacity >= 0 && opacity <= 1) || !isColor(color?.value)) return;
  if (blendMode && blendMode.value !== "SrcOver") return;
  const [dx, dy, blur, grow] = [x.value, y.value, 2 * sigma(radius.value), spread.value];
  const ink = [...color.value.slice(0, 3), Math.round(color.value[3] * opacity)];
  const text = [dx, dy, blur, grow].map((n) => Number(n.toFixed(4)) + "px").join(" ");
  return keyword((inset ? "inset " : "") + text + " " + hex(ink));
}

// `BlurEffect` and `Modifier.blur` take a radius that Android turns into a sigma, which is
// what the model's blur filter stores. Different radii per axis have no model value.
function composeBlur(value, unit) {
  if (value === null && unit === undefined) return NOTHING;
  // A ramp and an offset have properties of their own.
  if (unit === undefined && (value?.type || value?.offset)) return NOTHING;
  if (unit === undefined && hasOnly(value, ["x", "y", "edge"])) {
    // The model's blur fades out at the edge of the layer, as `TileMode.Decal` does.
    if (value.edge !== undefined && value.edge !== "Decal") return;
    if (value.x?.value !== value.y?.value || value.x?.unit !== value.y?.unit) return;
    ({ value, unit } = value.x);
  }
  if (!Number.isFinite(value) || value < 0 || !["dp", "px"].includes(unit)) return;
  return {
    kind: "filters",
    operations: [{ kind: "blur", radius: { value: round(sigma(value)), unit } }],
  };
}

// Grid cells of `androidx.compose.foundation.lazy.grid.GridCells`. `Fixed` divides the space
// evenly. The other two repeat as often as the laid-out width allows.
function composeCells(value, unit) {
  if (unit !== undefined || !hasOnly(value, ["cells", "count"]) || value.cells !== "Fixed") return;
  if (!Number.isInteger(value.count) || value.count < 1 || value.count > 1000) return;
  const track = { min: { value: 0, unit: "px" }, max: { fr: 1 } };
  return {
    kind: "tracks",
    tracks: Array.from({ length: value.count }, () => structuredClone(track)),
  };
}

// `androidx.compose.foundation.layout.GridTrackSize` values, or one of them: a length,
// `{fr}`, `{min, max: {fr}}` or a keyword. `Flex` starts at the minimum content size like a
// CSS `fr` track, and `Auto` runs from the minimum to the maximum content size.
function composeTracks(value, unit) {
  const items =
    Array.isArray(value) && unit === undefined
      ? value
      : [unit === undefined ? value : { value, unit }];
  const tracks = items.map((item) => {
    if (["auto", "min-content", "max-content"].includes(item)) return item;
    if (hasOnly(item, ["fr"]))
      return Number.isFinite(item.fr) && item.fr >= 0 ? { fr: item.fr } : undefined;
    if (hasOnly(item, ["min", "max"])) {
      const fr = item.max?.fr;
      return isLength(item.min, ["dp", "px"]) && fr >= 0
        ? { min: item.min, max: { fr } }
        : undefined;
    }
    return isLength(item, ["dp", "px"]) ? { value: item.value, unit: item.unit } : undefined;
  });
  return tracks.length && tracks.every(Boolean) ? { kind: "tracks", tracks } : undefined;
}

// ---- Compose alignment ----
//
// Constants of `androidx.compose.ui.Alignment`, `AbsoluteAlignment` and `Arrangement`, or a
// bias from -1 to 1. Only the ends and the middle of a bias have a model keyword.
const ALONG = {
  Start: "start",
  CenterHorizontally: "center",
  End: "end",
  Left: "left",
  Right: "right",
};
const ACROSS = { Top: "start", CenterVertically: "center", Bottom: "end" };
const BOTH = /^(Top|Center|Bottom)(Start|Center|End|Left|Right)$/;
const SPREAD = {
  Center: "center",
  SpaceBetween: "spaceBetween",
  SpaceAround: "spaceAround",
  SpaceEvenly: "spaceEvenly",
};
const BIAS = { "-1": "start", 0: "center", 1: "end" };

// A physical edge as a logical one. It needs the text direction.
function logical(edge, direction) {
  if (edge !== "left" && edge !== "right") return edge;
  if (direction !== "ltr" && direction !== "rtl") return;
  return (edge === "left") === (direction === "ltr") ? "start" : "end";
}
function placeOf(value, axis, direction) {
  if (hasOnly(value, ["bias", "horizontalBias", "verticalBias", "absolute"])) {
    const bias = value.bias ?? value[axis + "Bias"];
    const edge = Number.isFinite(bias) && Object.hasOwn(BIAS, bias) ? BIAS[bias] : undefined;
    if (axis === "vertical" || !value.absolute || edge === "center") return edge;
    return edge && logical(edge === "start" ? "left" : "right", direction);
  }
  if (typeof value !== "string") return;
  const names = axis === "horizontal" ? ALONG : ACROSS;
  const [, vertical, horizontal] =
    value === "Center" ? [value, "Center", "Center"] : (BOTH.exec(value) ?? []);
  const name = axis === "horizontal" ? horizontal : vertical;
  if (name === "Center") return "center";
  if (name) return logical(names[name], direction);
  return Object.hasOwn(names, value) ? logical(names[value], direction) : undefined;
}
function composeAlign(value, unit, { axis, direction }) {
  const edge = unit === undefined ? placeOf(value, axis, direction) : undefined;
  return edge && keyword(edge);
}
function composeArrange(value, unit, { axis, direction }) {
  if (unit !== undefined) return;
  const name = typeof value === "string" && value.startsWith("Absolute.") ? value.slice(9) : value;
  if (Object.hasOwn(SPREAD, name)) return keyword(SPREAD[name]);
  return composeAlign(name, unit, { axis, direction });
}

// ---- Compose layers ----
//
// `graphicsLayer` draws `translate, perspective, rotateX, rotateY, rotateZ, scale` about one
// pivot (libs/hwui/RenderProperties.cpp). The camera distance counts in units of 72 pixels.
function composeLayer(roles) {
  const plain = (name, fallback) => (roles[name] === undefined ? fallback : numberOf(roles[name]));
  const [rx, ry, rz] = ["rotationX", "rotationY", "rotationZ"].map((name) => plain(name, 0));
  const [sx, sy, camera] = [plain("scaleX", 1), plain("scaleY", 1), plain("cameraDistance", 8)];
  const none = { value: 0, unit: "px" };
  const [x, y] = [roles.translationX ?? none, roles.translationY ?? none];
  if ([rx, ry, rz, sx, sy, camera].includes(undefined) || camera <= 0) return;
  if (![x, y].every((n) => Number.isFinite(n?.value) && ["dp", "px"].includes(n.unit))) return;
  const operations = layerOperations({ x, y, rx, ry, rz, sx, sy, camera });
  return operations.length ? { kind: "transforms", operations } : NOTHING;
}
/** A layer scales first and moves last. */
export function layerOperations({ x, y, rx, ry, rz, sx, sy, camera }) {
  const operations = [];
  if (sx !== 1 || sy !== 1) operations.push({ scale: { x: sx, y: sy } });
  if (rz) operations.push({ rotate: { degrees: rz } });
  if (rx || ry) {
    if (ry) operations.push({ rotate3d: { x: 0, y: 1, z: 0, degrees: ry } });
    if (rx) operations.push({ rotate3d: { x: 1, y: 0, z: 0, degrees: rx } });
    operations.push({ perspective: { distance: { value: camera * 72, unit: "px" } } });
  }
  if (x.value || y.value) operations.push({ translate: { x: { ...x }, y: { ...y } } });
  return operations;
}

// ---- Compose text ----
//
// A solid brush is a text color. Any other brush paints the text bounds and shows through the
// glyphs, which the model writes as a fill clipped to the text.
function composeTextBrush(value, unit, { aspect }) {
  if (unit !== undefined) return;
  let alpha = 1;
  if (typeof value?.brush === "object") {
    alpha = numberOf(value.alpha);
    if (!(alpha >= 0 && alpha <= 1)) return;
    value = value.brush.value;
  }
  if (value === null) return NOTHING;
  const fill = composeBrush(isColor(value) ? { brush: "solidColor", color: value } : value, unit);
  if (!fill) return;
  if (alpha !== 1) for (const layer of fill.layers) fade(layer.paint, alpha);
  const [layer] = fill.layers;
  const solid = fill.layers.length === 1 && layer.paint.kind === "solid";
  if (aspect === "color") return solid ? { kind: "color", value: layer.paint.color } : NOTHING;
  if (solid) return NOTHING;
  return { fill, clip: keyword("text"), ink: { kind: "color", value: "#00000000" } }[aspect];
}

// The alpha of a brush multiplies that of every color in it.
function fade(paint, alpha) {
  const faded = (color) => {
    const bytes = color
      .slice(1)
      .match(/../g)
      .map((part) => parseInt(part, 16));
    return hex([...bytes.slice(0, 3), Math.round((bytes[3] ?? 255) * alpha)]);
  };
  if (paint.color) paint.color = faded(paint.color);
  for (const stop of paint.stops ?? []) stop.color = faded(stop.color);
}

// `Fill`, or a `Stroke` that draws only the glyph outlines. The stroke is centered on the
// outline, with butt caps and miter joins as the model's text stroke.
const STROKE = { cap: "Butt", join: "Miter", miter: 4, pathEffect: null };
function composeDrawStyle(value, unit, { aspect }) {
  if (unit !== undefined) return;
  if (value === "Fill" || value === null) return NOTHING;
  if (!hasOnly(value, ["width", ...Object.keys(STROKE)])) return;
  if (
    !Object.entries(STROKE).every(
      ([name, plain]) => value[name] === undefined || value[name].value === plain,
    )
  )
    return;
  if (!isLength(value.width, ["px", "dp"]) || value.width.value === 0) return;
  return aspect === "width"
    ? length(value.width.value, value.width.unit)
    : { kind: "color", value: "#00000000" };
}

// `TextIndent(firstLine, restLine)`: every line after the first starts at `restLine`. The
// model indents the whole paragraph by that amount and the first line by the difference.
function composeIndent({ first, rest }, unit, { aspect }) {
  if (![first, rest].every((n) => Number.isFinite(n?.value) && ["sp", "em"].includes(n.unit)))
    return;
  if (rest.value === 0) return aspect === "rest" ? NOTHING : length(first.value, first.unit);
  if (first.unit !== rest.unit && first.value !== 0) return;
  if (rest.value < 0) return;
  return length(aspect === "rest" ? rest.value : round(first.value - rest.value), rest.unit);
}

// ---- Compose color filters ----
//
// `{filter: "tint", color, blendMode}` recolors an image, and `lighting(multiply, add)` with
// one gray factor and nothing added is a brightness.
const TINTS = {
  SrcIn: "source-in",
  SrcAtop: "source-atop",
  SrcOver: "source-over",
  Modulate: "multiply",
  Screen: "screen",
  Plus: "plus",
};
function composeTint(value, unit, { aspect }) {
  if (unit !== undefined) return;
  if (value === null) return NOTHING;
  if (value?.filter !== "tint") return composeFilter(value, unit) && NOTHING;
  const { color, blendMode = "SrcIn" } = value;
  if (
    !hasOnly(value, ["filter", "color", "blendMode"]) ||
    !isColor(color) ||
    !Object.hasOwn(TINTS, blendMode)
  )
    return;
  return aspect === "mode" ? keyword(TINTS[blendMode]) : { kind: "color", value: hex(color) };
}
function composeFilter(value, unit, { tint } = {}) {
  if (unit !== undefined) return;
  if (value === null || (tint && value?.filter === "tint")) return NOTHING;
  if (value?.filter === "matrix") return byteMatrix(value.values);
  if (!hasOnly(value, ["filter", "multiply", "add"]) || value.filter !== "lighting") return;
  const { multiply, add } = value;
  if (!isColor(multiply) || !isColor(add) || add.slice(0, 3).some(Boolean)) return;
  if (multiply[0] !== multiply[1] || multiply[1] !== multiply[2]) return;
  return {
    kind: "filters",
    operations: [{ kind: "brightness", amount: round(multiply[0] / 255) }],
  };
}

// ---- Android drawables ----
//
// A resolved drawable resource is `{drawable, ...}`: `color`, `image` with the
// project path of a vector or bitmap file, or `shape` with the resolved
// `<solid>`, `<gradient>`, `<corners>`, `<stroke>`, `<padding>` and `<size>` elements.
// `GradientDrawable` insets the outline by half the stroke width and centers the stroke on
// it, so the stroke lies inside the bounds and its outer radius is the corner radius plus
// half the width.
const SHAPE = ["drawable", "shape", "solid", "gradient", "corners", "stroke"];
const LAYOUT = ["padding", "size"];
const CORNERS = {
  topLeft: "topLeftRadius",
  topRight: "topRightRadius",
  bottomRight: "bottomRightRadius",
  bottomLeft: "bottomLeftRadius",
};

function drawableShape(value) {
  if (!hasOnly(value, [...SHAPE, ...LAYOUT]) || value.drawable !== "shape") return;
  const { shape = "rectangle", solid, gradient, corners: given = {}, stroke } = value;
  if (!["rectangle", "oval"].includes(shape) || (solid !== undefined && !isColor(solid))) return;
  if (!hasOnly(given, ["radius", ...Object.values(CORNERS)])) return;
  if (!Object.values(given).every((n) => isLength(n))) return;
  if (stroke !== undefined) {
    if (!hasOnly(stroke, ["width", "color"]) || !isLength(stroke.width) || !isColor(stroke.color))
      return;
  }
  // The gradient replaces the solid color in the same paint.
  return {
    shape,
    solid,
    gradient,
    corners: given,
    stroke: stroke?.width.value ? stroke : undefined,
  };
}

// Angles are multiples of 45, counterclockwise from left to right. A diagonal runs between
// two corners, which is another line than the CSS corner gradient unless the box is square.
function drawableGradient(gradient) {
  if (
    !hasOnly(gradient, [
      "type",
      "angle",
      "startColor",
      "centerColor",
      "endColor",
      "centerX",
      "centerY",
      "gradientRadius",
      "useLevel",
    ])
  )
    return;
  const {
    type = "linear",
    angle = 0,
    startColor,
    centerColor,
    endColor,
    centerX = 0.5,
    centerY = 0.5,
    useLevel = false,
  } = gradient;
  if (useLevel || !Number.isFinite(angle) || ![centerX, centerY].every(Number.isFinite)) return;
  const colors = [startColor, ...(centerColor === undefined ? [] : [centerColor]), endColor];
  if (!colors.every(isColor)) return;
  const turn = ((angle % 360) + 360) % 360;
  if (type === "linear") {
    if (turn % 90 !== 0) return;
    // With a center color the middle stop follows `centerX`, or `centerY` when that is set.
    if (centerColor !== undefined && (centerX !== 0.5 || centerY !== 0.5)) return;
    return {
      kind: "linearGradient",
      angle: (450 - turn) % 360,
      stops: colors.map((color) => ({ color: hex(color) })),
    };
  }
  if (type === "radial") {
    const radius = gradient.gradientRadius;
    if (!isLength(radius, ["dp", "px"]) || radius.value === 0) return;
    const size = { value: radius.value, unit: radius.unit };
    return {
      kind: "radialGradient",
      shape: "circle",
      extent: "closestSide",
      radius: { x: size, y: size },
      center: { x: { alignment: centerX }, y: { alignment: centerY } },
      stops: colors.map((color) => ({ color: hex(color) })),
    };
  }
  if (type === "sweep")
    return {
      kind: "conicGradient",
      fromAngle: 90,
      center: { x: { alignment: centerX }, y: { alignment: centerY } },
      stops: colors.map((color) => ({ color: hex(color) })),
    };
}

// A vector or bitmap file. Android stretches it over the bounds, as the default bitmap
// gravity `fill` does.
const FULL_SIZE = {
  kind: "explicit",
  width: { value: 100, unit: "percent" },
  height: { value: 100, unit: "percent" },
};
function drawableImage(value) {
  if (
    !hasOnly(value, ["drawable", "path", "tileMode", "tileModeX", "tileModeY"]) ||
    typeof value.path !== "string"
  )
    return;
  if (!value.path || value.path.startsWith("/") || value.path.split("/").includes("..")) return;
  const { tileMode = "disabled", tileModeX = tileMode, tileModeY = tileMode } = value;
  const tiled = [tileModeX, tileModeY].map(
    (mode) => ({ disabled: "noRepeat", repeat: "repeat" })[mode],
  );
  // `clamp` smears the last row of pixels and `mirror` turns every other tile. A bitmap that
  // tiles along one axis only is stretched along the other.
  if (tiled.includes(undefined) || tiled[0] !== tiled[1]) return;
  const [repeat] = tiled;
  return {
    kind: "fillLayers",
    layers: [
      {
        paint: { kind: "image", reference: { kind: "project", path: value.path } },
        ...(repeat === "repeat" ? {} : { size: FULL_SIZE }),
        repeat: { x: repeat, y: repeat },
      },
    ],
  };
}

const DRAWABLE = {
  // Every other aspect rejects an unknown drawable too, so nothing converts in part.
  color: (d) => (d.gradient ? NOTHING : { kind: "color", value: hex(d.solid ?? [0, 0, 0, 0]) }),
  fill: (d) => {
    if (!d.gradient) return NOTHING;
    const paint = drawableGradient(d.gradient);
    return paint && { kind: "fillLayers", layers: [{ paint }] };
  },
  corner: (d, { corner }) => {
    if (d.shape === "oval") return { kind: "length", value: 50, unit: "percent" };
    const { value, unit } = d.corners[CORNERS[corner]] ??
      d.corners.radius ?? { value: 0, unit: "dp" };
    if (!value || !d.stroke) return length(value, unit);
    return d.stroke.width.unit === unit
      ? length(value + d.stroke.width.value / 2, unit)
      : undefined;
  },
  stroke: (d) => {
    if (!d.stroke) return NOTHING;
    const { width, color } = d.stroke;
    return ["dp", "px"].includes(width.unit)
      ? keyword("inset 0px 0px 0px " + width.value + "px " + hex(color))
      : undefined;
  },
};

// R.attr.foreground: "the drawable to draw over the content", as one fill layer. Only a
// drawable that fills the whole box converts: a color, a gradient or a plain rectangle.
// Corners and a stroke would cut or frame the layer, which a fill layer does not hold.
function foregroundLayer(value) {
  if (value === null) return { kind: "keyword", value: "none" };
  if (isColor(value)) value = { drawable: "color", color: value };
  if (hasOnly(value, ["drawable", "color"]) && value.drawable === "color")
    return isColor(value.color)
      ? { kind: "fillLayers", layers: [{ paint: { kind: "solid", color: hex(value.color) } }] }
      : undefined;
  if (value?.drawable === "image") return drawableImage(value);
  const shape = drawableShape(value);
  if (!shape || shape.shape !== "rectangle" || shape.stroke) return;
  if (Object.values(shape.corners).some((corner) => corner.value !== 0)) return;
  const paint = shape.gradient
    ? drawableGradient(shape.gradient)
    : { kind: "solid", color: hex(shape.solid ?? [0, 0, 0, 0]) };
  return paint && { kind: "fillLayers", layers: [{ paint }] };
}

function androidDrawable(value, unit, options) {
  if (unit !== undefined) return;
  if (options.aspect === "foreground") return foregroundLayer(value);
  if (isColor(value)) value = { drawable: "color", color: value };
  // `@null` and `@android:color/transparent` draw nothing.
  if (value === null) value = { drawable: "color", color: [0, 0, 0, 0] };
  if (hasOnly(value, ["drawable", "color"]) && value.drawable === "color") {
    if (!isColor(value.color)) return;
    return options.aspect === "color" ? { kind: "color", value: hex(value.color) } : NOTHING;
  }
  if (value?.drawable === "image") {
    const image = drawableImage(value);
    return image && (options.aspect === "fill" ? image : NOTHING);
  }
  const shape = drawableShape(value);
  if (
    !shape ||
    Object.values(DRAWABLE).some((read) => read(shape, { corner: "topLeft" }) === undefined)
  )
    return;
  return DRAWABLE[options.aspect](shape, options);
}

// ---- Font settings ----
//
// The text form that Android shares with CSS: `'tag' value` pairs joined by commas. A feature
// value may be left out, `on` or `off`.
const TAGGED = /^\s*(['"])([\x20-\x7e]{4})\1\s*(on|off|[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+))?\s*$/;
function fontSettings(value, unit, { axes }) {
  if (unit !== undefined || typeof value !== "string") return;
  if (!value.trim()) return keyword("normal");
  const settings = [];
  for (const part of value.split(",")) {
    const [, , tag, text] = TAGGED.exec(part) ?? [];
    if (!tag || (axes && (text === undefined || text === "on" || text === "off"))) return;
    const number = text === undefined || text === "on" ? 1 : text === "off" ? 0 : Number(text);
    if (!axes && (!Number.isInteger(number) || number < 0)) return;
    settings.push(axes ? { tag, value: number, origin: "explicit" } : { tag, value: number });
  }
  return axes ? { kind: "fontVariationAxes", axes: settings } : { kind: "fontFeatures", settings };
}

// ---- More Compose values ----

// A `Fill` of the style API: a color or a brush.
function composeFill(value, unit, { aspect }) {
  if (unit !== undefined) return;
  if (value === null) return NOTHING;
  if (isColor(value)) return aspect === "color" ? { kind: "color", value: hex(value) } : NOTHING;
  return aspect === "color"
    ? composeTextBrush(value, unit, { aspect })
    : composeTextBrush(value, unit, { aspect: "fill" });
}

// `Modifier.offset` moves towards the end of the line, `absoluteOffset` to the right.
function composeOffset({ x, y }, unit, { direction }) {
  if (![x, y].every((n) => Number.isFinite(n?.value) && ["dp", "px"].includes(n.unit))) return;
  if (x.value !== 0 && direction !== "ltr" && direction !== "rtl") return;
  const across = direction === "rtl" && x.value !== 0 ? -x.value : x.value;
  return {
    kind: "transforms",
    operations: [
      { translate: { x: { value: across, unit: x.unit }, y: { value: y.value, unit: y.unit } } },
    ],
  };
}

// One corner of a shape, and what its percentage is of.
function composeCornerSize(value, unit) {
  if (unit === "percent" && value === 0) return length(0, "dp");
  // Larger shares shrink with the corner next to them, which one corner alone does not tell.
  const known = ["dp", "px"].includes(unit) || (unit === "percent" && value <= 50);
  return known && value >= 0 ? length(value, unit) : undefined;
}
function composeShareBasis(value, unit) {
  return unit === "percent" && value > 0 && value <= 50 ? keyword("short-side") : NOTHING;
}

// Where a scaled image lies in its box. A bias of -1 is the start and 1 the end.
const PART = { start: 0, center: 0.5, end: 1 };
function composePosition(value, unit, { direction }) {
  if (unit !== undefined) return;
  if (hasOnly(value, ["horizontalBias", "verticalBias"])) {
    const { horizontalBias: x, verticalBias: y } = value;
    if (![x, y].every(Number.isFinite) || (x !== 0 && direction !== "ltr" && direction !== "rtl"))
      return;
    return {
      kind: "position",
      x: { alignment: ((direction === "rtl" ? -x : x) + 1) / 2 },
      y: { alignment: (y + 1) / 2 },
    };
  }
  const y = placeOf(value, "vertical", direction);
  let x = placeOf(value, "horizontal", direction);
  if (!x || !y) return;
  if (x !== "center" && direction !== "ltr" && direction !== "rtl") return;
  if (direction === "rtl") x = { start: "end", center: "center", end: "start" }[x];
  return { kind: "position", x: { alignment: PART[x] }, y: { alignment: PART[y] } };
}

// A painter drawn behind the content, scaled to the box as `contentScale` says.
const SCALES = { Fit: { kind: "contain" }, Crop: { kind: "cover" }, FillBounds: FULL_SIZE };
function composePainter({ painter, scale, alignment }, unit, { direction }) {
  const image = drawableImage(painter?.value);
  const position = composePosition(alignment?.value, undefined, { direction });
  if (!image || !position || !Object.hasOwn(SCALES, scale?.value)) return;
  const [layer] = image.layers;
  const { x, y } = position;
  return {
    kind: "fillLayers",
    layers: [{ ...layer, size: SCALES[scale.value], position: { x, y } }],
  };
}

// The inset at one end of the line, which is a physical side of the window insets.
function composeInset({ left, right }, unit, { side, direction }) {
  if (!isLength(left) || !isLength(right)) return;
  if (left.value !== right.value && direction !== "ltr" && direction !== "rtl") return;
  const { value, unit: of } = (side === "start") === (direction !== "rtl") ? left : right;
  return length(value, of);
}

// The Gaussian of a blur radius, for the model's backdrop blur.
function composeSigma(value, unit) {
  if (unit === undefined && (value === null || value?.type)) return NOTHING;
  if (unit === undefined && hasOnly(value, ["x", "y", "edge"])) {
    if (value.x?.value !== value.y?.value || value.x?.unit !== value.y?.unit) return;
    ({ value, unit } = value.x ?? {});
  }
  return Number.isFinite(value) && value >= 0 && ["dp", "px"].includes(unit)
    ? length(round(sigma(value)), unit)
    : undefined;
}

// A list of `Shadow` values. Each is drawn over the ones before it, and CSS lists the front
// one first.
function composeShadowList(value, unit, { inset }) {
  if (unit !== undefined) return;
  if (value === null) return NOTHING;
  const list = Array.isArray(value) ? value : [value];
  const layers = list.map((shadow) => {
    if (!hasOnly(shadow, ["radius", "spread", "offset", "color", "alpha", "blendMode"])) return;
    const { offset, ...rest } = shadow;
    if (offset !== undefined && !hasOnly(offset.value ?? offset, ["x", "y"])) return;
    const { x, y } = offset?.value ?? offset ?? {};
    return composeBoxShadow({ ...rest, x, y }, undefined, { inset });
  });
  if (!layers.length) return keyword("none");
  return layers.every(Boolean)
    ? keyword(
        layers
          .map((layer) => layer.value)
          .reverse()
          .join(", "),
      )
    : undefined;
}

// A tint color of a vector, which `SrcIn` applies unless the vector names another mode.
function composeInk(value, unit, { mode }) {
  if (value === null) return NOTHING;
  if (unit !== undefined || !isColor(value)) return;
  return mode ? keyword("source-in") : { kind: "color", value: hex(value) };
}

// `fillMaxWidth(fraction)` takes a share of the largest size that the parent offers. Across
// the parent's direction that is a share of the parent, and along it the part that the
// siblings before it leave.
function composeFraction(value, unit, { axis, parent }) {
  if (unit !== undefined || !Number.isFinite(value) || value < 0 || value > 1) return;
  if (value === 1) return keyword("fill");
  return parent !== undefined && parent !== axis
    ? { kind: "length", ...percent(value) }
    : undefined;
}

// `gap(all)` or `gap(row, column)`.
function composeGap(value, unit, { axis }) {
  const arg =
    unit === undefined && hasOnly(value, ["all", "row", "column"])
      ? (value.all ?? value[axis])
      : { value, unit };
  return isLength(arg, ["dp"]) ? length(arg.value, arg.unit) : undefined;
}

// `LineHeightStyle.Alignment.topRatio`: the share of the extra space above the glyphs, or -1
// for a split by ascent and descent.
const RATIOS = { Top: 0, Center: 0.5, Bottom: 1 };
function composeRatio(value, unit) {
  if (unit !== undefined) return;
  if (value === "Proportional" || value === -1) return keyword("proportional");
  const ratio = Object.hasOwn(RATIOS, value) ? RATIOS[value] : value;
  return Number.isFinite(ratio) && ratio >= 0 && ratio <= 1
    ? { kind: "number", value: ratio }
    : undefined;
}

// `LineHeightStyle.Mode.Fixed` sets the height of every line, and `Minimum` lets taller
// glyphs grow it.
function composeLineHeight(value, unit, { aspect, siblings }) {
  let mode;
  if (unit === undefined && hasOnly(value, ["height", "mode"])) {
    mode = value.mode.value;
    ({ value, unit } = value.height);
  } else
    mode =
      siblings?.("Compose/androidx.compose.ui.text.TextStyle.lineHeightStyle")?.value?.mode
        ?.value ?? "Fixed";
  if (!Number.isFinite(value) || value < 0 || !["sp", "em"].includes(unit)) return;
  if (mode !== "Fixed" && mode !== "Minimum") return;
  return (mode === "Fixed") === (aspect === "exact") ? length(value, unit) : NOTHING;
}

// One BCP 47 language tag. The model holds one language, and a list may hold more.
function composeLocale(value, unit) {
  if (unit !== undefined) return;
  if (value === null) return NOTHING;
  const tag = Array.isArray(value) && value.length === 1 ? value[0] : value;
  return typeof tag === "string" && /^[A-Za-z]{2,8}(-[A-Za-z0-9]{1,8})*$/.test(tag)
    ? keyword('"' + tag + '"')
    : undefined;
}

// `skewX`: "A pixel at (x, y), where y is the distance above baseline, will be drawn at
// (x + y * skewX, y)", so a positive value leans to the right.
function composeSkew(value, unit, { direction }) {
  if (unit !== undefined || !Number.isFinite(value)) return;
  return { kind: "number", value: direction === "rtl" ? -value + 0 : value };
}

// `FontVariation.Setting` values, one level of lists deep. A later value of an axis wins.
function composeAxes(value, unit) {
  if (unit !== undefined || !Array.isArray(value)) return;
  const axes = new Map();
  for (const item of value.flat()) {
    if (
      !hasOnly(item, ["axis", "value"]) ||
      !/^[\x20-\x7e]{4}$/.test(item.axis) ||
      !Number.isFinite(item.value)
    )
      return;
    axes.set(item.axis, item.value);
  }
  if (!axes.size) return keyword("normal");
  return {
    kind: "fontVariationAxes",
    axes: [...axes].map(([tag, value]) => ({ tag, value, origin: "explicit" })),
  };
}

// The character that hides a password. `RevealLastTyped` shows the last typed character for a
// moment, which is a runtime state of the same mask.
function composeMask(value, unit) {
  if (unit !== undefined) return;
  let mask = value;
  if (hasOnly(value, ["mode", "mask"])) {
    if (value.mode.value === "Visible") return keyword("none");
    if (!["Hidden", "RevealLastTyped"].includes(value.mode.value)) return;
    mask = value.mask.value;
  }
  if (typeof mask !== "string" || [...mask].length !== 1 || /["\\\p{Cc}]/u.test(mask)) return;
  return keyword(mask === "\u2022" ? "disc" : '"' + mask + '"');
}

// Coordinates of a vector drawing, whose user units the model writes as px.
const pixels = (value, unit) =>
  unit === undefined && Number.isFinite(value) ? length(value, "px") : undefined;

// A length measured inwards, such as the offset that puts an outline inside its box.
const inward = (value, unit) => (isLength({ value, unit }) ? length(0 - value, unit) : undefined);

// The transform parts that a view or layer sets one by one. They act about one pivot in the
// fixed order of `layerOperations`, whatever the order of the calls. A later value of a part
// replaces the earlier one.
const LAYER_PARTS = {
  rotateX: "rx",
  rotateY: "ry",
  rotate: "rz",
  scaleX: "sx",
  scaleY: "sy",
  cameraDistance: "camera",
};
function layerTransform(entries) {
  const none = { value: 0, unit: "px" };
  const parts = { x: none, y: none, rx: 0, ry: 0, rz: 0, sx: 1, sy: 1, camera: 8 };
  for (const { fact, rule } of entries) {
    const { value, unit = rule.unit } = fact;
    if (!Number.isFinite(value)) return;
    if (rule.part === "translateX" || rule.part === "translateY") {
      if (!["dp", "px"].includes(unit)) return;
      parts[rule.part === "translateX" ? "x" : "y"] = { value, unit };
    } else {
      if (fact.unit !== undefined) return;
      parts[LAYER_PARTS[rule.part]] = value;
    }
  }
  if (parts.camera <= 0) return;
  const operations = layerOperations(parts);
  if (!operations.length) operations.push({ rotate: { degrees: 0 } });
  return [{ property: "transform", value: { kind: "transforms", operations } }];
}
export const ANDROID_GROUPS = {
  layerTransform: [
    layerTransform,
    "Native transform parts are invalid or compose in an undocumented order",
  ],
};

const KINDS = {
  composeCorner,
  composeCornerStyle,
  composeClip,
  composeBrush,
  composeBrushColor,
  composeBoxShadow,
  composeBlur,
  composeCells,
  composeTracks,
  composeAlign,
  composeArrange,
  composeLayer,
  composeTextBrush,
  composeDrawStyle,
  composeIndent,
  composeFilter,
  composeTint,
  androidDrawable,
  fontSettings,
  composeFill,
  composeOffset,
  ...OPEN_ANDROID_KINDS,
  composeCornerSize,
  composeShareBasis,
  composeCornerBasis,
  composePosition,
  composePainter,
  composeInset,
  composeSigma,
  composeShadowList,
  composeInk,
  composeFraction,
  composeGap,
  composeRatio,
  composeLineHeight,
  composeLocale,
  composeSkew,
  composeAxes,
  composeMask,
  pixels,
  inward,
};
export const ANDROID_KINDS = new Set(Object.keys(KINDS));
export const convertAndroid = (kind, value, unit, options) => KINDS[kind](value, unit, options);
