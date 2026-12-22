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
// offsets are in 0..255, as both document; the model's are in 0..1. A blur given as a
// radius has no published standard deviation, and an edge mode other than decal reads
// pixels the model's blur does not, so both are reported.

const EPSILON = 1e-9;
const near = (a, b) => Math.abs(a - b) < EPSILON;

/** The model filters of an effect, in the effect's space, or the reason there are none. */
export function effectFilters(effect) {
  switch (effect?.kind) {
    case "offset":
      return [{ kind: "offset", dx: effect.x ?? 0, dy: effect.y ?? 0 }];
    case "blur":
      if (effect.sigmaX === undefined && effect.sigmaY === undefined)
        return "a blur given by its radius has no published standard deviation";
      if (effect.tileMode !== "decal")
        return `a blur with the ${effect.tileMode ?? "default"} edge mode is not modeled`;
      return [
        {
          kind: "blur",
          stdDeviationX: effect.sigmaX ?? 0,
          stdDeviationY: effect.sigmaY ?? 0,
        },
      ];
    case "chain": {
      const inner = effectFilters(effect.inner);
      if (typeof inner === "string") return inner;
      const outer = effectFilters(effect.outer);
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
export function layerFilters({ effect, color } = {}) {
  const filters = effect ? effectFilters(effect) : [];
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

const multiply = ([a, b, c, d, e, f], [g, h, i, j, k, l]) => [
  a * g + c * h,
  b * g + d * h,
  a * i + c * j,
  b * i + d * j,
  a * k + c * l + e,
  b * k + d * l + f,
];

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
      if (near(b, 0) && near(c, 0))
        return {
          kind: "blur",
          stdDeviationX: sx * Math.abs(a),
          stdDeviationY: sy * Math.abs(d),
        };
      if (near(a, 0) && near(d, 0))
        return {
          kind: "blur",
          stdDeviationX: sy * Math.abs(c),
          stdDeviationY: sx * Math.abs(b),
        };
      const similar =
        near(a * a + b * b, c * c + d * d) && near(a * c + b * d, 0);
      if (similar && near(sx, sy)) {
        const scale = Math.hypot(a, b);
        return {
          kind: "blur",
          stdDeviationX: sx * scale,
          stdDeviationY: sy * scale,
        };
      }
      return undefined;
    }
    case "colorMatrix":
      return filter;
    default:
      return undefined;
  }
}

/**
 * The commands with each layer's `localFilters` moved into the drawing's space by the
 * transform where the layer begins. A layer whose filters cannot be moved, an uneven blur
 * under a turn other than a quarter turn, keeps no filters and is reported.
 */
export function placeFilters(commands) {
  const identity = [1, 0, 0, 1, 0, 0];
  let matrix = identity;
  const saved = [];
  return commands.flatMap((command) => {
    switch (command.op) {
      case "save":
        saved.push(matrix);
        return [command];
      case "restore":
        matrix = saved.pop() ?? identity;
        return [command];
      case "transform":
        matrix = multiply(matrix, command.matrix);
        return [command];
      case "setTransform":
        matrix = command.matrix;
        return [command];
      case "beginLayer": {
        if (!command.localFilters) return [command];
        const { localFilters, ...layer } = command;
        const filters = localFilters.map((filter) => placed(filter, matrix));
        if (filters.some((filter) => !filter))
          return [
            {
              op: "unsupported",
              name: "layer filter",
              reason:
                "an uneven blur under a turn that is not a quarter turn is not modeled",
            },
            layer,
          ];
        return [filters.length ? { ...layer, filters } : layer];
      }
      default:
        return [command];
    }
  });
}
