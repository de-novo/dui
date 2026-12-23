// Model values built from a structured native value: shadow lists, transform lists,
// filters, font settings, grid tracks and background layers. Every function returns
// `undefined` when a member is missing, unknown or out of range, so the whole fact stays
// unresolved instead of converting partly.

export function hasOnly(record, keys) {
  return (
    record !== null &&
    typeof record === "object" &&
    !Array.isArray(record) &&
    Object.keys(record).every((key) => keys.includes(key))
  );
}

export const isColor = (value) =>
  Array.isArray(value) &&
  value.length === 4 &&
  Array.from(value).every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
export const hex = (value) => "#" + value.map((n) => n.toString(16).padStart(2, "0")).join("");

const LENGTH_UNITS = ["dp", "px", "rem", "em"];
const list = (value, max = 64) => (Array.isArray(value) && value.length <= max ? value : undefined);

// `{value, unit}` with a model unit. A bare zero needs no unit.
export function length(arg, { signed = true, percent = false } = {}) {
  if (!hasOnly(arg, ["value", "unit"]) || !Number.isFinite(arg.value)) return;
  if (!signed && arg.value < 0) return;
  if (arg.unit === undefined && arg.value === 0) return { value: 0, unit: "px" };
  if (LENGTH_UNITS.includes(arg.unit) || (percent && arg.unit === "percent"))
    return { value: arg.value, unit: arg.unit };
}

// Maps every item, or gives up when one item does not convert.
function every(items, convert) {
  const output = [];
  for (const item of items ?? []) {
    const converted = convert(item);
    if (converted === undefined) return;
    output.push(converted);
  }
  return items && output;
}

// The model writes a box shadow list as pixel lengths and hex colors, first layer on top.
// `order: "paint"` marks toolkits that list the bottom layer first. `blur` states what the
// platform's number means: the CSS blur radius (twice the Gaussian sigma), a sigma, or the
// Flutter radius that `Shadow.convertRadiusToSigma` turns into `radius * 0.57735 + 0.5`.
const BLUR = {
  css: (radius) => radius,
  sigma: (sigma) => 2 * sigma,
  flutter: (radius) => (radius > 0 ? 2 * (radius * 0.57735 + 0.5) : 0),
};
function boxShadows(value, unit, { order, blur = "css", spread = true }) {
  if (unit !== undefined) return;
  const layers = every(list(value, 32), (shadow) => {
    if (!hasOnly(shadow, ["x", "y", "blur", "spread", "color", "inset"])) return;
    const { x, y, blur: radius = 0, spread: grow = 0, color, inset = false } = shadow;
    if (![x, y, radius, grow].every(Number.isFinite) || radius < 0) return;
    if (!isColor(color) || typeof inset !== "boolean" || (!spread && grow !== 0)) return;
    const pixels = [x, y, BLUR[blur](radius), grow].map((n) => Number(n.toFixed(4)) + "px");
    return (inset ? "inset " : "") + pixels.join(" ") + " " + hex(color);
  });
  if (!layers) return;
  if (order === "paint") layers.reverse();
  return { kind: "keyword", value: layers.length ? layers.join(", ") : "none" };
}

const degrees = (arg) => {
  if (!hasOnly(arg, ["value", "unit"]) || !Number.isFinite(arg.value)) return;
  if (arg.unit === "deg") return arg.value;
  if (arg.unit === "rad") return Number(((arg.value * 180) / Math.PI).toFixed(6));
};

// Transform functions in application order. Each item is `{name: argument}`.
const TRANSFORMS = {
  translate: (v) => {
    if (!hasOnly(v, ["x", "y", "z"])) return;
    const zero = { value: 0, unit: "px" };
    const [x, y] = [v.x ?? zero, v.y ?? zero].map((n) => length(n, { percent: true }));
    const z = v.z === undefined ? undefined : length(v.z);
    if (!x || !y || (v.z !== undefined && !z)) return;
    return { translate: { x, y, ...(z ? { z } : {}) } };
  },
  scale: (v) => {
    if (Number.isFinite(v)) return { scale: { x: v, y: v } };
    if (!hasOnly(v, ["x", "y", "z"]) || !Object.values(v).every(Number.isFinite)) return;
    return { scale: { x: v.x ?? 1, y: v.y ?? 1, ...(v.z === undefined ? {} : { z: v.z }) } };
  },
  rotate: (v) => (degrees(v) === undefined ? undefined : { rotate: { degrees: degrees(v) } }),
  rotateX: (v) => rotate3d({ x: 1, y: 0, z: 0 }, v),
  rotateY: (v) => rotate3d({ x: 0, y: 1, z: 0 }, v),
  rotateZ: (v) => TRANSFORMS.rotate(v),
  rotate3d: (v) =>
    hasOnly(v, ["x", "y", "z", "angle"]) && [v.x, v.y, v.z].every(Number.isFinite)
      ? rotate3d({ x: v.x, y: v.y, z: v.z }, v.angle)
      : undefined,
  skew: (v) => {
    if (!hasOnly(v, ["x", "y"])) return;
    const [x, y] = [v.x, v.y].map((n) => (n === undefined ? 0 : degrees(n)));
    return x === undefined || y === undefined ? undefined : { skew: { x, y } };
  },
  perspective: (v) => {
    const distance = length(v, { signed: false });
    return distance && distance.value > 0 ? { perspective: { distance } } : undefined;
  },
  // Column-major, the order of CSS `matrix3d()`, React Native and Flutter `Matrix4.storage`.
  matrix: (v) => {
    if (!Array.isArray(v) || !v.every(Number.isFinite)) return;
    if (v.length === 6) return { matrix: Object.fromEntries("abcdef".split("").map((k, i) => [k, v[i]])) };
    if (v.length === 16) return { matrix3d: v };
  },
};
// One axis at a time, as React Native and SVG write them.
for (const axis of ["X", "Y"]) {
  const name = axis.toLowerCase();
  TRANSFORMS["translate" + axis] = (v) => TRANSFORMS.translate({ [name]: v });
  TRANSFORMS["scale" + axis] = (v) => TRANSFORMS.scale({ [name]: v });
  TRANSFORMS["skew" + axis] = (v) => TRANSFORMS.skew({ [name]: v });
}
const rotate3d = (axis, angle) =>
  degrees(angle) === undefined ? undefined : { rotate3d: { ...axis, degrees: degrees(angle) } };

// The toolkits write the outermost transform first, as CSS does. The model lists the first one
// to apply first.
function transforms(value, unit) {
  if (unit !== undefined) return;
  const operations = every(list(value), (item) => {
    const names = item && typeof item === "object" && !Array.isArray(item) ? Object.keys(item) : [];
    if (names.length !== 1 || !Object.hasOwn(TRANSFORMS, names[0])) return;
    return TRANSFORMS[names[0]](item[names[0]]);
  });
  // An empty list draws like the identity, which the model writes as a zero translation.
  const zero = { value: 0, unit: "px" };
  return (
    operations && {
      kind: "transforms",
      operations: operations.length ? operations.reverse() : [{ translate: { x: zero, y: zero } }],
    }
  );
}

// Transform objects that carry their own pivot, in units of the layout. The toolkits apply
// the first object of a list first, as the model does. Qt:
// `QQuickItemPrivate::itemToParentTransform`; XAML: `TransformGroup.Children`, and
// `CompositeTransform` scales, skews, rotates and then moves.
const px = (value) => ({ value, unit: "dp" });
const all = (v, names, defaults = {}) => {
  if (!v || typeof v !== "object" || !hasOnly(v, names)) return;
  const values = names.map((name) => v[name] ?? defaults[name] ?? 0);
  return values.every(Number.isFinite) ? values : undefined;
};
const about = (x, y, operations) =>
  x === 0 && y === 0
    ? operations
    : [{ translate: { x: px(-x), y: px(-y) } }, ...operations, { translate: { x: px(x), y: px(y) } }];
const OBJECTS = {
  qt: {
    Translate: (v) => {
      const at = all(v, ["x", "y"]);
      return at && [{ translate: { x: px(at[0]), y: px(at[1]) } }];
    },
    // A turn about another axis projects from a fixed distance, which is left unresolved.
    Rotation: ({ origin = {}, axis = { x: 0, y: 0, z: 1 }, ...v }) => {
      const [o, a, n] = [all(origin, ["x", "y"]), all(axis, ["x", "y", "z"]), all(v, ["angle"])];
      if (!o || !a || !n || a[0] !== 0 || a[1] !== 0 || a[2] === 0) return;
      return about(...o, [{ rotate: { degrees: a[2] > 0 ? n[0] : -n[0] } }]);
    },
    Scale: ({ origin = {}, ...v }) => {
      const [o, n] = [all(origin, ["x", "y"]), all(v, ["xScale", "yScale"], { xScale: 1, yScale: 1 })];
      return o && n && about(...o, [{ scale: { x: n[0], y: n[1] } }]);
    },
  },
  xaml: {
    TranslateTransform: (v) => OBJECTS.xaml.CompositeTransform(rename(v, { X: "TranslateX", Y: "TranslateY" })),
    ScaleTransform: (v) => OBJECTS.xaml.CompositeTransform(v),
    RotateTransform: (v) => OBJECTS.xaml.CompositeTransform(rename(v, { Angle: "Rotation" })),
    SkewTransform: (v) => OBJECTS.xaml.CompositeTransform(rename(v, { AngleX: "SkewX", AngleY: "SkewY" })),
    CompositeTransform: (v) => {
      const names = ["CenterX", "CenterY", "ScaleX", "ScaleY", "SkewX", "SkewY", "Rotation", "TranslateX", "TranslateY"];
      const n = all(v, names, { ScaleX: 1, ScaleY: 1 });
      if (!n) return;
      const [cx, cy, sx, sy, kx, ky, angle, tx, ty] = n;
      const operations = [
        ...(sx !== 1 || sy !== 1 ? [{ scale: { x: sx, y: sy } }] : []),
        ...(kx || ky ? [{ skew: { x: kx, y: ky } }] : []),
        ...(angle ? [{ rotate: { degrees: angle } }] : []),
      ];
      return [
        ...(operations.length ? about(cx, cy, operations) : []),
        ...(tx || ty ? [{ translate: { x: px(tx), y: px(ty) } }] : []),
      ];
    },
    MatrixTransform: (v) => {
      const n = all(v, ["M11", "M12", "M21", "M22", "OffsetX", "OffsetY"], { M11: 1, M22: 1 });
      return n && [TRANSFORMS.matrix(n)];
    },
    TransformGroup: (v) => (hasOnly(v, ["Children"]) ? chain(v.Children, OBJECTS.xaml) : undefined),
  },
};
const rename = (v, names) => Object.fromEntries(Object.entries(v ?? {}).map(([k, n]) => [names[k] ?? k, n]));
function chain(value, objects) {
  const lists = every(list(value), (item) => {
    const { type, ...members } = item ?? {};
    return Object.hasOwn(objects, type) ? objects[type](members) : undefined;
  });
  return lists?.flat();
}
function objectTransforms(value, unit, { sdk }) {
  if (unit !== undefined) return;
  const operations = chain(Array.isArray(value) ? value : [value], OBJECTS[sdk]);
  if (!operations) return;
  return operations.length ? { kind: "transforms", operations } : transforms([]);
}

// A grid edge: a one-based line, `{span: n}` or `auto`.
function lineOrSpan(value, unit) {
  if (unit !== undefined) return;
  if (value === "auto") return { kind: "keyword", value };
  if (Number.isInteger(value) && value !== 0) return { kind: "number", value };
  if (hasOnly(value, ["span"]) && Number.isInteger(value.span) && value.span > 0)
    return { kind: "keyword", value: "span " + value.span };
}

// The three flex values that React Native's one `flex` number stands for (Yoga
// `Node::resolveFlexGrow`, `resolveFlexShrink` and `processFlexBasis`): a positive number grows from zero, zero keeps the
// size, and a negative number only shrinks.
function flexShare(value, unit, { member }) {
  if (unit !== undefined || !Number.isFinite(value)) return;
  if (member === "basis")
    return value > 0 ? { kind: "length", value: 0, unit: "dp" } : { kind: "keyword", value: "auto" };
  if (member === "grow") return { kind: "number", value: Math.max(value, 0) };
  return { kind: "number", value: Math.max(-value, 0) };
}

// A clip to one rectangle in the element's own coordinates.
function clipRect(value, unit) {
  const n = unit === undefined && all(value, ["x", "y", "width", "height"]);
  if (!n || n[2] < 0 || n[3] < 0) return;
  const [x, y, width, height] = n.map(px);
  return { kind: "clipShape", clips: [{ shape: { xywh: { x, y, width, height } } }] };
}

// The height above the surface of an element that casts a shadow: the z member of the named
// translation, or zero without one.
function castDepth(value, unit, { translation, siblings }) {
  const depth = siblings?.(translation, { own: true })?.value;
  if (depth !== undefined && !Number.isFinite(depth?.z)) return;
  return { kind: "length", value: Math.max(depth?.z ?? 0, 0), unit: "dp" };
}

// Filter functions in application order.
const AMOUNTS = ["brightness", "contrast", "grayscale", "invert", "opacity", "saturate", "sepia"];
function filters(value, unit) {
  if (unit !== undefined) return;
  const operations = every(list(value), (item) => {
    const names = item && typeof item === "object" && !Array.isArray(item) ? Object.keys(item) : [];
    if (names.length !== 1) return;
    const [name] = names;
    const argument = item[name];
    if (AMOUNTS.includes(name))
      return Number.isFinite(argument) && argument >= 0 ? { kind: name, amount: argument } : undefined;
    if (name === "hueRotate")
      return degrees(argument) === undefined ? undefined : { kind: name, degrees: degrees(argument) };
    if (name === "blur") {
      const radius = length(argument, { signed: false });
      return radius && { kind: name, radius };
    }
    if (name === "dropShadow") {
      if (!hasOnly(argument, ["x", "y", "blur", "color"])) return;
      const [x, y] = [length(argument.x), length(argument.y)];
      const blur = length(argument.blur ?? { value: 0 }, { signed: false });
      if (!x || !y || !blur || (argument.color !== undefined && !isColor(argument.color))) return;
      return { kind: name, x, y, blur, ...(argument.color ? { color: hex(argument.color) } : {}) };
    }
  });
  return operations && { kind: "filters", operations };
}

// A Flutter `ImageFilter` or `ColorFilter`: `{sigmaX, sigmaY, tileMode}` for `blur`,
// `{matrix}` with the 20 row-major entries of `ColorFilter.matrix`, or a list of them in
// application order for `ImageFilter.compose`. A matrix converts when it is one of the
// color functions of CSS Filter Effects 1; the offsets are in 0-255.
const near = (a, b, tolerance = 0.002) => a.length === b.length && a.every((n, k) => Math.abs(n - b[k]) <= tolerance);
const LUMA = [0.2126, 0.7152, 0.0722];
function matrixFilter(m) {
  if (!Array.isArray(m) || m.length !== 20 || !Array.from(m).every(Number.isFinite)) return;
  const round = (n) => Number(n.toFixed(4));
  const rows = (cell, offset = 0, alpha = 1) =>
    [0, 1, 2].flatMap((y) => [0, 1, 2].map((x) => cell(x, y)).concat([0, offset])).concat([0, 0, 0, alpha, 0]);
  const diagonal = (k) => (x, y) => (x === y ? k : 0);
  const [k, , , , offset] = m;
  const alpha = m[18];
  const is = (rowsOf) => near(m, rowsOf, 0.002);
  if (alpha >= 0 && is(rows(diagonal(1), 0, alpha))) return { kind: "opacity", amount: round(alpha) };
  if (k >= 0 && is(rows(diagonal(k)))) return { kind: "brightness", amount: round(k) };
  // Contrast and inversion both turn about the middle gray.
  if (k < 1 && near([offset], [127.5 * (1 - k)], 0.3) && is(rows(diagonal(k), offset)))
    return k < 0 ? (k >= -1 ? { kind: "invert", amount: round((1 - k) / 2) } : undefined) : { kind: "contrast", amount: round(k) };
  if (k > 1 && near([offset], [127.5 * (1 - k)], 0.3) && is(rows(diagonal(k), offset)))
    return { kind: "contrast", amount: round(k) };
  const saturation = (k - LUMA[0]) / (1 - LUMA[0]);
  if (saturation >= -0.002 && is(rows((x, y) => LUMA[x] * (1 - saturation) + (x === y ? saturation : 0))))
    return { kind: "saturate", amount: round(Math.max(saturation, 0)) };
}
function flutterFilter(value, unit) {
  if (unit !== undefined) return;
  const operations = every(Array.isArray(value) ? list(value) : [value], (item) => {
    if (hasOnly(item, ["matrix"])) return matrixFilter(item.matrix);
    if (!hasOnly(item, ["sigmaX", "sigmaY", "tileMode"])) return;
    const { sigmaX = 0, sigmaY = 0, tileMode = null } = item;
    // Filter functions sample transparent pixels outside the content, as `decal` does, which
    // the engine picks for a null mode (`SceneBuilder::pushImageFilter`).
    if (sigmaX !== sigmaY || !Number.isFinite(sigmaX) || sigmaX < 0 || ![null, "decal"].includes(tileMode)) return;
    return { kind: "blur", radius: { value: sigmaX, unit: "dp" } };
  });
  return operations && { kind: "filters", operations };
}

const TAG = /^[\x20-\x7e]{4}$/;
// OpenType features as `{tag: value}`; `true` is 1 and `false` is 0.
function fontFeatures(value, unit) {
  if (unit !== undefined || value === null || typeof value !== "object" || Array.isArray(value)) return;
  const settings = every(Object.entries(value), ([tag, v]) => {
    const number = typeof v === "boolean" ? Number(v) : v;
    if (!TAG.test(tag) || !Number.isInteger(number) || number < 0) return;
    return { tag, value: number };
  });
  if (!settings) return;
  return settings.length ? { kind: "fontFeatures", settings } : { kind: "keyword", value: "normal" };
}

// Font variation axes as `{tag: value}`, set by the author.
function fontAxes(value, unit) {
  if (unit !== undefined || value === null || typeof value !== "object" || Array.isArray(value)) return;
  const axes = every(Object.entries(value), ([tag, v]) =>
    TAG.test(tag) && Number.isFinite(v) ? { tag, value: v, origin: "explicit" } : undefined,
  );
  if (!axes) return;
  return axes.length ? { kind: "fontVariationAxes", axes } : { kind: "keyword", value: "normal" };
}
// A number whose unit the SDK fixes, such as a font size in points or a rise in Pango units
// (1/1024 of a device unit). `factor` is the number of pixels in one of them.
const scaledPx = (value, unit, { factor, signed = false }) =>
  unit === undefined && Number.isFinite(value) && (signed || value >= 0)
    ? { kind: "length", value: Number((value * factor).toFixed(6)), unit: "px" }
    : undefined;

// One axis named by the registry entry, such as the `wdth` axis of a font width in percent.
const fontAxis = (value, unit, { axis }) =>
  unit === undefined && Number.isFinite(value)
    ? { kind: "fontVariationAxes", axes: [{ tag: axis, value, origin: "font-matching" }] }
    : undefined;

// A family list, first choice first. A name with a space or comma is quoted. `first` names
// the input that holds the first family when the toolkit sets the fallbacks separately.
function families(value, unit, { first, siblings }) {
  if (unit !== undefined) return;
  if (first) {
    const family = siblings?.(first, { own: true })?.value;
    if (typeof family !== "string" || !Array.isArray(value)) return;
    value = [family, ...value];
  }
  const names = every(list(value), (name) => {
    if (typeof name !== "string" || !/^[^\s"\\\p{Cc}][^"\\\p{Cc}]*$/u.test(name)) return;
    return /^[\p{L}_-][\p{L}\p{N}_-]*$/u.test(name) ? name : '"' + name + '"';
  });
  return names?.length ? { kind: "keyword", value: names.join(", ") } : undefined;
}

// A count of equal tracks: `repeat(n, minmax(0, 1fr))`.
function equalTracks(value, unit) {
  if (unit !== undefined || !Number.isInteger(value) || value < 1 || value > 1000) return;
  const track = { min: { value: 0, unit: "px" }, max: { fr: 1 } };
  return { kind: "tracks", tracks: Array.from({ length: value }, () => structuredClone(track)) };
}

// Tracks given one by one: a length, `{fr}` or an intrinsic keyword.
// Flutter flexible columns share the free space without regard to their content.
function tracks(value, unit, { flexMinimum } = {}) {
  if (unit !== undefined) return;
  const items = every(list(value, 1000), (item) => {
    if (["auto", "min-content", "max-content"].includes(item)) return item;
    if (hasOnly(item, ["fr"])) {
      if (!Number.isFinite(item.fr) || item.fr < 0) return;
      return flexMinimum === 0 ? { min: { value: 0, unit: "px" }, max: { fr: item.fr } } : { fr: item.fr };
    }
    return length(item, { signed: false, percent: true });
  });
  return items?.length ? { kind: "tracks", tracks: items } : undefined;
}
const track = (value, unit, options) =>
  tracks([unit === undefined ? value : { value, unit }], undefined, options);

// A gradient or color stops at an angle in CSS degrees (0 up, clockwise). `stops` hold a
// color and an optional position as a fraction of the line.
function gradientStops(stops) {
  const items = every(list(stops, 256), (stop) => {
    if (!hasOnly(stop, ["color", "position"]) || !isColor(stop.color)) return;
    if (stop.position === undefined) return { color: hex(stop.color) };
    if (!Number.isFinite(stop.position)) return;
    return { color: hex(stop.color), start: { value: stop.position * 100, unit: "percent" } };
  });
  return items && items.length >= 2 ? items : undefined;
}
const SPACES = { srgb: "srgb", oklab: "oklab" };
function paint(value) {
  if (hasOnly(value, ["color"])) return isColor(value.color) ? { kind: "solid", color: hex(value.color) } : undefined;
  if (hasOnly(value, ["angle", "stops", "space"])) {
    const stops = gradientStops(value.stops);
    if (!stops || !Number.isFinite(value.angle)) return;
    if (value.space !== undefined && !Object.hasOwn(SPACES, value.space)) return;
    return {
      kind: "linearGradient",
      angle: value.angle,
      stops,
      ...(value.space ? { interpolation: { space: SPACES[value.space] } } : {}),
    };
  }
  if (hasOnly(value, ["radial", "stops"])) {
    const stops = gradientStops(value.stops);
    const { shape, extent, x, y } = value.radial ?? {};
    if (!stops || !hasOnly(value.radial, ["shape", "extent", "x", "y"])) return;
    if (!["circle", "ellipse"].includes(shape) || ![x, y].every(Number.isFinite)) return;
    if (!["closestSide", "farthestSide", "closestCorner", "farthestCorner"].includes(extent)) return;
    return { kind: "radialGradient", shape, extent, center: { x: { alignment: x }, y: { alignment: y } }, stops };
  }
}
// One gradient or pattern that fills the box.
const fill = (value, unit) => fills([value], unit);
// A length, or a unitless multiple of the font size such as a relative line height.
const lengthOrNumber = (value, unit) =>
  unit === undefined && Number.isFinite(value) && value >= 0
    ? { kind: "number", value }
    : strictLength({ value, unit });
const strictLength = (arg) => {
  const converted = arg.unit === undefined ? undefined : length(arg, { signed: false });
  return converted && { kind: "length", ...converted };
};
// Background paints, first on top.
function fills(value, unit) {
  if (unit !== undefined) return;
  const layers = every(list(value), (item) => {
    const converted = paint(item);
    return converted && { paint: converted };
  });
  return layers && { kind: "fillLayers", layers };
}

// One border drawn along the inside, middle or outside of the outline without moving the
// content. A CSS outline with an offset paints exactly that band: `strokeAlign` -1 lies
// inside the edge, 0 is centred on it and 1 lies outside.
function strokeOffset(value) {
  const width = length(value?.width, { signed: false });
  const align = value?.align;
  if (!width || !hasOnly(align, ["value", "unit"]) || align.unit !== undefined) return;
  if (!Number.isFinite(align.value)) return;
  return { kind: "length", value: (width.value * (align.value - 1)) / 2 || 0, unit: width.unit };
}

// A line along one inner edge that takes no space, such as an underline indicator.
const EDGES = { top: [0, 1], right: [-1, 0], bottom: [0, -1], left: [1, 0] };
function edgeLine(value, unit, { edge }) {
  const width = length(value?.width, { signed: false });
  const color = value?.color;
  if (!width || !hasOnly(color, ["value", "unit"]) || !isColor(color.value)) return;
  if (width.value === 0) return { kind: "keyword", value: "none" };
  const [x, y] = EDGES[edge].map((n) => n * width.value + "px");
  return { kind: "keyword", value: `inset ${x} ${y} 0px 0px ${hex(color.value)}` };
}

// A circle that fills a box whose resolved width and height are equal.
function circle(value, unit, { width, height, siblings }) {
  const [w, h] = [width, height].map((input) => siblings?.(input, { own: true }));
  if (value !== "circle" || unit !== undefined || !w || !h) return;
  if (!Number.isFinite(w.value) || w.value !== h.value || w.unit !== h.unit) return;
  return { kind: "length", value: 50, unit: "percent" };
}

// One transform given as a 4×4 matrix in column-major order.
const matrix = (value, unit) => transforms([{ matrix: value }], unit);

// A translation by fractions of the element's own size.
function translateFraction(value) {
  const [x, y] = [value?.x, value?.y];
  if (![x, y].every((v) => v && v.unit === undefined && Number.isFinite(v.value))) return;
  const percent = (v) => ({ value: Number((v.value * 100).toFixed(6)), unit: "percent" });
  return { kind: "transforms", operations: [{ translate: { x: percent(x), y: percent(y) } }] };
}

// Several switches that select one keyword together. `values` names each combination.
function combination(value, unit, { fields, values }) {
  const key = Object.keys(fields)
    .map((role) => String(value[role]?.value))
    .join(",");
  return Object.hasOwn(values, key) ? { kind: "keyword", value: values[key] } : undefined;
}

// One character that a text mask draws for each hidden character.
const maskGlyph = (value, unit) =>
  unit === undefined && typeof value === "string" && [...value].length === 1 && !/["\\\p{Cc}]/u.test(value)
    ? { kind: "keyword", value: '"' + value + '"' }
    : undefined;

// Material 3 mixes a tint over the surface color, more strongly at a higher elevation.
// The levels are the token table of Flutter `ElevationOverlay.applySurfaceTint`: linear
// between two levels and constant outside them.
const TINT_LEVELS = [
  [0, 0],
  [1, 0.05],
  [3, 0.08],
  [6, 0.11],
  [8, 0.12],
  [12, 0.14],
];
function surfaceTint(value, unit, { surface, height, siblings }) {
  if (unit !== undefined || !isColor(value)) return;
  const color = siblings?.(surface, { own: true })?.value;
  const elevation = siblings?.(height, { own: true });
  if (!isColor(color) || !elevation || elevation.unit !== "dp" || !Number.isFinite(elevation.value)) return;
  if (hex(value) === "#00000000") return { kind: "color", value: hex(color) };
  const above = TINT_LEVELS.findIndex(([level]) => level >= elevation.value);
  let amount = above < 0 ? TINT_LEVELS.at(-1)[1] : TINT_LEVELS[above][1];
  if (above > 0) {
    const [[low, from], [high, to]] = [TINT_LEVELS[above - 1], TINT_LEVELS[above]];
    amount = from + ((to - from) * (elevation.value - low)) / (high - low);
  }
  // Source-over of the tint at that opacity on the surface color.
  const back = color[3] / 255;
  const alpha = amount + back * (1 - amount);
  const channel = (k) =>
    alpha === 0 ? 0 : Math.round((value[k] * amount + color[k] * back * (1 - amount)) / alpha);
  return { kind: "color", value: hex([channel(0), channel(1), channel(2), Math.round(alpha * 255)]) };
}

const SHAPES = {
  boxShadows,
  transforms,
  filters,
  flutterFilter,
  fontFeatures,
  fontAxes,
  fontAxis,
  scaledPx,
  families,
  equalTracks,
  tracks,
  track,
  fills,
  fill,
  lengthOrNumber,
  objectTransforms,
  clipRect,
  lineOrSpan,
  flexShare,
  castDepth,
  strokeOffset,
  edgeLine,
  circle,
  matrix,
  translateFraction,
  combination,
  maskGlyph,
  surfaceTint,
};
export const SHAPE_KINDS = new Set(Object.keys(SHAPES));
export const convertShape = (kind, value, unit, options) => SHAPES[kind](value, unit, options);
