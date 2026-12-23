// Filters of layers: render effects and image filters on a layer, color filters of a
// layer's paint, and the blur mask filter of a paint. The platforms apply them in the
// layer's local space, the space of the transform where the layer begins; the model's
// filters are in the drawing's own space. A converter writes the filters it reads as
// `localFilters` on its `beginLayer`, and `placeFilters` moves them into the drawing's
// space once the transforms around every layer are known, or reports them.
//
// The forms read here:
//   effect  { kind: "offset", x, y }                  Compose OffsetEffect
//           { kind: "blur", sigmaX, sigmaY, tileMode } Flutter ImageFilter.blur
//           { kind: "blur", radiusX, radiusY }        Compose BlurEffect
//           { kind: "chain", outer, inner }           Compose RenderEffect chains,
//                                                     Flutter ImageFilter.compose
//   color   { kind: "matrix", values }                Compose ColorFilter.colorMatrix,
//                                                     Flutter ColorFilter.matrix
//   mask    { kind: "blur", style, sigma }            Flutter MaskFilter.blur
// Compose's ColorMatrix and Flutter's ColorFilter.matrix are 4x5 matrices in rows whose
// offsets are in 0..255, as both document; the model's are in 0..1. An edge mode other than
// decal continues the layer past its own edges; the model's blur does that at the edges of
// the drawing, so it is reported for a layer that has others. `area` is the size of the
// layer, which starts at the origin.

import { mapInSpace } from "./command-space.mjs";

const EPSILON = 1e-9;
const near = (a, b) => Math.abs(a - b) < EPSILON;

/**
 * The standard deviation of a blur radius of Compose and Android. Neither documents it;
 * measured with Compose Multiplatform 1.13 for radii from 1 to 24
 * (rules/controls/measured/compose-drawing.v1.json).
 */
export const blurSigma = (radius) =>
  radius > 0 ? 0.57735 * radius + 0.5 : 0;

const PAST = {
  clamp: "pad",
  repeated: "repeat",
  mirror: "reflect",
  decal: "decal",
};

function blurred(effect, area) {
  // Compose documents clamp as the default of a radius; Flutter leaves the mode of a
  // deviation to its engine.
  const mode = effect.tileMode ?? (effect.sigmaX === undefined ? "clamp" : "default");
  const past = PAST[mode];
  if (!past) return `a blur with the ${mode} edge mode is not modeled`;
  const deviation = (sigma, radius) => sigma ?? blurSigma(radius ?? 0);
  return [
    {
      kind: "blur",
      stdDeviationX: deviation(effect.sigmaX, effect.radiusX),
      stdDeviationY: deviation(effect.sigmaY, effect.radiusY),
      ...(past === "decal" ? {} : { past, area }),
    },
  ];
}

/** The model filters of an effect, in the effect's space, or the reason there are none. */
export function effectFilters(effect, area) {
  switch (effect?.kind) {
    case "offset":
      return [{ kind: "offset", dx: effect.x ?? 0, dy: effect.y ?? 0 }];
    case "blur":
      return blurred(effect, area);
    case "chain": {
      const inner = effectFilters(effect.inner, area);
      if (typeof inner === "string") return inner;
      const outer = effectFilters(effect.outer, area);
      return typeof outer === "string" ? outer : [...inner, ...outer];
    }
    default:
      return `the effect ${effect?.kind} is not modeled`;
  }
}

/** The model filter of a color filter, or the reason there is none. */
export function colorFilter(filter) {
  if (filter?.kind !== "matrix")
    return `the color filter ${filter?.kind} is not modeled`;
  const values = filter.values ?? [];
  if (values.length !== 20) return "a color matrix has 20 values";
  return {
    kind: "colorMatrix",
    values: values.map((value, at) => (at % 5 === 4 ? value / 255 : value)),
  };
}

/**
 * The filters of a layer from its render effect (or image filter) and its color filter,
 * applied in that order, or the reason there are none.
 */
export function layerFilters({ effect, color, area } = {}) {
  const filters = effect ? effectFilters(effect, area) : [];
  if (typeof filters === "string") return filters;
  if (!color) return filters;
  const matrix = colorFilter(color);
  return typeof matrix === "string" ? matrix : [...filters, matrix];
}

const opaque = (paint) => ({
  ...paint,
  source: { kind: "color", color: "#000000ff" },
  opacity: 1,
});

/**
 * `shape(paint)` (the commands that paint a shape) blurred by a paint's mask filter, as
 * Flutter names its blur styles: `normal` blurs the shape, `solid` draws the shape over
 * its blur, `outer` keeps the blur outside the shape and `inner` the blur inside it. The
 * paint's blend composites the result.
 */
export function maskBlurCommands(mask, paint, shape) {
  if (mask?.kind !== "blur")
    return [
      {
        op: "unsupported",
        name: "maskFilter",
        reason: `the mask filter ${mask?.kind} is not modeled`,
      },
    ];
  const sigma = mask.sigma ?? 0;
  const inner = { ...paint, blend: "source-over" };
  const blurred = [
    {
      op: "beginLayer",
      opacity: 1,
      blend: "source-over",
      localFilters: [
        { kind: "blur", stdDeviationX: sigma, stdDeviationY: sigma },
      ],
    },
    ...shape(inner),
    { op: "endLayer" },
  ];
  const sharp = {
    normal: [],
    solid: shape(inner),
    outer: shape({ ...opaque(paint), blend: "destination-out" }),
    inner: shape({ ...opaque(paint), blend: "destination-in" }),
  }[mask.style ?? "normal"];
  if (!sharp)
    return [
      {
        op: "unsupported",
        name: "maskFilter",
        reason: `the blur style ${mask.style} is not modeled`,
      },
    ];
  return [
    { op: "beginLayer", opacity: 1, blend: paint.blend ?? "source-over" },
    ...blurred,
    ...sharp,
    { op: "endLayer" },
  ];
}

/** A filter moved from a space with the linear part `[a, b, c, d]` into the drawing's. */
function placed(filter, [a, b, c, d]) {
  switch (filter.kind) {
    case "offset":
      return {
        kind: "offset",
        dx: a * filter.dx + c * filter.dy,
        dy: b * filter.dx + d * filter.dy,
      };
    case "blur": {
      const [sx, sy] = [filter.stdDeviationX, filter.stdDeviationY];
      const past = filter.past ? { past: filter.past } : {};
      if (near(b, 0) && near(c, 0))
        return {
          ...past,
          kind: "blur",
          stdDeviationX: sx * Math.abs(a),
          stdDeviationY: sy * Math.abs(d),
        };
      if (near(a, 0) && near(d, 0))
        return {
          ...past,
          kind: "blur",
          stdDeviationX: sy * Math.abs(c),
          stdDeviationY: sx * Math.abs(b),
        };
      const similar =
        near(a * a + b * b, c * c + d * d) && near(a * c + b * d, 0);
      if (similar && near(sx, sy)) {
        const scale = Math.hypot(a, b);
        return {
          ...past,
          ...past,
          kind: "blur",
          stdDeviationX: sx * scale,
          stdDeviationY: sy * scale,
        };
      }
      return undefined;
    }
    case "shadow": {
      const scale = Math.hypot(a, b);
      const even =
        near(scale, Math.hypot(c, d)) && near(a * c + b * d, 0);
      if (!even && !near(filter.stdDeviation, 0)) return undefined;
      return {
        ...filter,
        stdDeviation: filter.stdDeviation * scale,
        dx: a * filter.dx + c * filter.dy,
        dy: b * filter.dx + d * filter.dy,
      };
    }
    case "colorMatrix":
    case "alphaThreshold":
      return filter;
    default:
      return undefined;
  }
}

/** Whether a layer of `area` under `matrix` is the whole drawing; without one it is. */
function covers(area, [a, b, c, d, e, f], size) {
  const { width, height } = area ?? size;
  return (
    [b, c, e, f].every((value) => near(value, 0)) &&
    near(a * width, size.width) &&
    near(d * height, size.height)
  );
}

/**
 * The commands with each layer's `localFilters` moved into the drawing's space by the
 * transform where the layer begins. A layer whose filters cannot be moved, an uneven blur
 * under a turn other than a quarter turn, keeps no filters and is reported.
 */
export function placeFilters(commands, size) {
  return mapInSpace(commands, (command, matrix) => {
    if (command.op !== "beginLayer" || !command.localFilters) return [command];
    const { localFilters, ...layer } = command;
    if (localFilters.some((filter) => filter.past && !covers(filter.area, matrix, size)))
      return [
        {
          op: "unsupported",
          name: "layer filter",
          reason:
            "a blur that continues the edges of a layer other than the whole drawing is not modeled",
        },
        layer,
      ];
    const filters = localFilters.map((filter) => placed(filter, matrix));
    if (filters.some((filter) => !filter))
      return [
        {
          op: "unsupported",
          name: "layer filter",
          reason:
            "a blur the transform makes uneven along a turned axis is not modeled",
        },
        layer,
      ];
    return [filters.length ? { ...layer, filters } : layer];
  });
}
