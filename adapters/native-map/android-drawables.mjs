// Conversions of a resolved Android drawable: the background of a view, or its foreground.
import {
  insetBox,
  insetLayer,
  insetOval,
  ringOf,
  ringRadii,
  ringShape,
  strokedRadii,
  unwrapInsets,
} from "./drawable-outlines.mjs";
import { hasOnly, hex, isColor } from "./native-shapes.mjs";
import { NOTHING } from "./open-android-kinds.mjs";

const UNITS = ["dp", "px", "sp"];
const isLength = (arg, units = UNITS) =>
  hasOnly(arg, ["value", "unit"]) &&
  Number.isFinite(arg.value) &&
  arg.value >= 0 &&
  units.includes(arg.unit);
const length = (value, unit) => ({ kind: "length", value, unit });
const keyword = (value) => ({ kind: "keyword", value });

// A resolved drawable resource is `{drawable, ...}`: `color`, `image` with the
// project path of a vector or bitmap file, or `shape` with the resolved
// `<solid>`, `<gradient>`, `<corners>`, `<stroke>`, `<padding>` and `<size>` elements.
// `{drawable: "inset", inset, insetLeft, …, child}` holds another drawable in `child`.
// `GradientDrawable` insets the outline by half the stroke width and centers the stroke on
// it, so the stroke lies inside the bounds and its outer radius is the corner radius plus
// half the width.
const SHAPE = ["drawable", "shape", "solid", "gradient", "corners", "stroke"];
const LAYOUT = ["padding", "size"];
const RING = ["innerRadius", "innerRadiusRatio", "thickness", "thicknessRatio", "useLevel", "level"];
const CORNERS = {
  topLeft: "topLeftRadius",
  topRight: "topRightRadius",
  bottomRight: "bottomRightRadius",
  bottomLeft: "bottomLeftRadius",
};

function drawableShape(value) {
  if (!hasOnly(value, [...SHAPE, ...LAYOUT, ...RING]) || value.drawable !== "shape") return;
  const { shape = "rectangle", solid, gradient, corners: given = {}, stroke } = value;
  if (!["rectangle", "oval", "ring"].includes(shape) || (solid !== undefined && !isColor(solid))) return;
  if (!hasOnly(given, ["radius", ...Object.values(CORNERS)])) return;
  if (!Object.values(given).every((n) => isLength(n))) return;
  if (stroke !== undefined) {
    const { width, color, dashWidth, dashGap } = stroke;
    if (!hasOnly(stroke, ["width", "color", "dashWidth", "dashGap"])) return;
    if (!isLength(width) || !isColor(color)) return;
    if (![dashWidth, dashGap].every((n) => n === undefined || isLength(n, ["dp", "px"]))) return;
  }
  // The ring members say nothing about another shape.
  const ring = shape === "ring" ? ringOf(value) : undefined;
  if (shape === "ring" && !ring) return;
  // The gradient replaces the solid color in the same paint.
  return {
    shape,
    ring,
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
export const FULL_SIZE = {
  kind: "explicit",
  width: { value: 100, unit: "percent" },
  height: { value: 100, unit: "percent" },
};
export function drawableImage(value) {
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

// `GradientDrawable.setStroke`: "a value of zero" of the dash width "will disable dashes".
const isDashed = (stroke) => Boolean(stroke?.dashWidth?.value);

// The fill ends at the outline, in the middle of the stroke, which shows between dashes. A fill
// layer counts from the inner edge of the border.
const toTheStroke = ({ value, unit }) => Array(4).fill({ value: -value / 2, unit });

// The radius of one corner of the bounds. The outline runs through the middle of the stroke.
function cornerOf({ corners: given, stroke }, name) {
  const { value, unit } = given[CORNERS[name]] ?? given.radius ?? { value: 0, unit: "dp" };
  if (!value || !stroke) return { value, unit };
  return stroke.width.unit === unit ? { value: value + stroke.width.value / 2, unit } : undefined;
}

// What each property of the background becomes. `outline` is absent for a plain box.
function shapeParts(d, insets) {
  const paint = d.gradient && drawableGradient(d.gradient);
  const corners = Object.fromEntries(Object.keys(CORNERS).map((name) => [name, cornerOf(d, name)]));
  if ((d.gradient && !paint) || Object.values(corners).includes(undefined)) return;
  if (d.stroke && !["dp", "px"].includes(d.stroke.width.unit)) return;
  // Dashes are those of a border, which follows the bounds and no inner outline.
  if (isDashed(d.stroke) && insets) return;
  const oval = d.shape === "oval";
  const ground = !paint && d.solid && isDashed(d.stroke) ? { kind: "solid", color: hex(d.solid) } : paint;
  const around = isDashed(d.stroke) ? toTheStroke(d.stroke.width) : insets;
  return {
    color: d.gradient || ground ? undefined : hex(d.solid ?? [0, 0, 0, 0]),
    layer: ground && (around ? insetLayer({ paint: ground }, around) : { paint: ground }),
    corners: insets ? undefined : corners,
    oval,
    outline: insets && (oval ? insetOval(insets) : insetBox(insets, corners)),
    stroke: d.stroke,
  };
}

function ringParts(d, insets, width) {
  const nothing = { color: hex([0, 0, 0, 0]) };
  if (d.ring.turn === 0) return nothing;
  const paint = d.gradient && drawableGradient(d.gradient);
  if (d.gradient && !paint) return;
  if (isDashed(d.stroke)) return;
  // The two ends of an open ring are stroked too, which no path of it says.
  if (d.stroke && (d.ring.turn < 1 || !["dp", "px"].includes(d.stroke.width.unit))) return;
  const bare = ringRadii(d.ring, { width, insets, stroke: d.stroke?.width });
  const radii = bare && d.stroke ? strokedRadii(bare, d.stroke.width) : bare;
  if (!radii) return;
  return {
    color: paint ? undefined : hex(d.solid ?? [0, 0, 0, 0]),
    layer: paint && (insets ? insetLayer({ paint }, insets) : { paint }),
    outline: ringShape(radii, d.ring.turn, insets),
    stroke: d.stroke,
  };
}

// The parts of a background drawable, or `undefined` when one of them has no form.
function partsOf(value, width) {
  if (isColor(value)) value = { drawable: "color", color: value };
  // `@null` and `@android:color/transparent` draw nothing.
  if (value === null) value = { drawable: "color", color: [0, 0, 0, 0] };
  const unwrapped = unwrapInsets(value);
  if (!unwrapped) return;
  const { insets } = unwrapped;
  value = unwrapped.value;
  if (isColor(value)) value = { drawable: "color", color: value };
  if (hasOnly(value, ["drawable", "color"]) && value.drawable === "color")
    return isColor(value.color)
      ? { color: hex(value.color), outline: insets && insetBox(insets) }
      : undefined;
  if (value?.drawable === "image") {
    const image = drawableImage(value);
    if (!image) return;
    const [layer] = image.layers;
    if (!insets) return { layer };
    // Tiles start at the corner of the child, whose bounds cut them.
    return layer.size && { layer: insetLayer(layer, insets) };
  }
  const shape = drawableShape(value);
  return shape && (shape.ring ? ringParts(shape, insets, width) : shapeParts(shape, insets));
}

const DRAWABLE = {
  color: ({ color }) => (color ? { kind: "color", value: color } : NOTHING),
  fill: ({ layer }) => (layer ? { kind: "fillLayers", layers: [layer] } : NOTHING),
  corner: ({ corners, oval }, { corner }) => {
    if (!corners) return NOTHING;
    const { value, unit } = oval ? { value: 50, unit: "percent" } : corners[corner];
    return length(value, unit);
  },
  outline: ({ outline }) => outline ?? NOTHING,
  stroke: ({ stroke }) =>
    stroke && !isDashed(stroke)
      ? keyword("inset 0px 0px 0px " + stroke.width.value + "px " + hex(stroke.color))
      : NOTHING,
  dashes: ({ stroke }, { part }) => (isDashed(stroke) ? DASHES[part](stroke) : NOTHING),
};

// A dashed stroke is a border of the box, whose dashes are not fitted to its sides.
const DASHES = {
  style: () => keyword("dashed"),
  width: ({ width }) => length(width.value, width.unit),
  color: ({ color }) => ({ kind: "color", value: hex(color) }),
  length: ({ dashWidth }) => length(dashWidth.value, dashWidth.unit),
  gap: ({ dashGap = { value: 0, unit: "dp" } }) => length(dashGap.value, dashGap.unit),
};

// R.attr.foreground: "the drawable to draw over the content", as one fill layer. Only a
// drawable that fills the whole box converts: a color, a gradient or a plain rectangle.
// Corners and a stroke would cut or frame the layer, which a fill layer does not hold.
function foregroundLayer(value) {
  if (value === null) return { kind: "keyword", value: "none" };
  const unwrapped = unwrapInsets(value);
  if (!unwrapped) return;
  const { insets } = unwrapped;
  const drawn = wholeLayer(unwrapped.value);
  if (!drawn || !insets) return drawn;
  // Tiles would start at the corner of the inset part.
  if (drawn.layers.some((layer) => layer.repeat?.x === "repeat")) return;
  return { ...drawn, layers: drawn.layers.map((layer) => insetLayer(layer, insets)) };
}

function wholeLayer(value) {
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

export function androidDrawable(value, unit, options) {
  if (unit !== undefined) return;
  if (options.aspect === "foreground") return foregroundLayer(value);
  const width = options.siblings?.("Android/R.attr.layout_width", { own: true });
  const known = isLength(width && { value: width.value, unit: width.unit }, ["dp", "px"]);
  const parts = partsOf(value, known ? { value: width.value, unit: width.unit } : undefined);
  // An unknown part fails every property, so nothing converts in part.
  return parts && DRAWABLE[options.aspect](parts, options);
}
