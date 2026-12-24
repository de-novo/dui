// SwiftUI `GraphicsContext.Filter` values as the model's layer filters. The recorder writes
//   { kind: blur, radius, options } | { kind: shadow, color, radius, x, y, blend, options }
//   { kind: colorMatrix, values } | { kind: colorMultiply, color } | { kind: brightness |
//     contrast | saturation | grayscale | colorInvert, amount } | { kind: hueRotation,
//     angle } (radians) | { kind: luminanceToAlpha } | { kind: alphaThreshold, min, max,
//     color } | { kind: projectionTransform, matrix }
// Apple documents what each does, not its numbers. The numbers here were measured on macOS
// 26 with `ImageRenderer` (docs/en/source-model.md, Drawings): a blur or shadow radius is
// the standard deviation; the amounts are the matrices of the CSS filter functions with the
// Rec. 709 luminance for saturation and grayscale; brightness adds its amount.
import { color as hexColor } from "../../adapters/native-map/color-values.mjs";
import { flat } from "./layer-projection.mjs";

const REC709 = [0.2126, 0.7152, 0.0722];
const channel = (at) => [0, 1, 2].map((k) => (k === at ? 1 : 0));

/** A matrix from the 3x3 part of the colors, an offset for them and the factor of alpha. */
const matrix = (rows, offset = 0, alpha = 1) => ({
  kind: "colorMatrix",
  values: [...rows.flatMap((row) => [...row, 0, offset]), 0, 0, 0, alpha, 0],
});

/** Every color mixed with its own gray: `keep` of the color, the rest of the luminance. */
const desaturated = (keep) =>
  matrix(
    [0, 1, 2].map((at) =>
      channel(at).map((one, k) => keep * one + (1 - keep) * REC709[k]),
    ),
  );

/** The hue rotation of Filter Effects 1, `feColorMatrix` type `hueRotate`. */
function hueRotation(angle) {
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const luminance = [0.213, 0.715, 0.072];
  const turned = [
    [-0.213, -0.715, 0.928],
    [0.143, 0.14, -0.283],
    [-0.787, 0.715, 0.072],
  ];
  return matrix(
    [0, 1, 2].map((at) =>
      channel(at).map(
        (one, k) =>
          luminance[k] + cos * (one - luminance[k]) + sin * turned[at][k],
      ),
    ),
  );
}

const scaled = (factors, offset, alpha) =>
  matrix(
    factors.map((factor, at) => channel(at).map((one) => one * factor)),
    offset,
    alpha,
  );

const amounts = {
  brightness: (a) => scaled([1, 1, 1], a),
  contrast: (a) => scaled([a, a, a], 0.5 - a / 2),
  saturation: desaturated,
  grayscale: (a) => desaturated(1 - a),
  colorInvert: (a) => scaled([1 - 2 * a, 1 - 2 * a, 1 - 2 * a], a),
};

function shadow(f) {
  const ink = hexColor(f.color);
  if (!ink) return "a shadow whose color was not recorded";
  if ((f.blend ?? "source-over") !== "source-over")
    return `a shadow with the blend ${f.blend} is not modeled`;
  const has = (name) => (f.options ?? []).includes(name);
  // `disablesGroup` made no difference to any measured picture.
  return {
    kind: "shadow",
    color: ink,
    stdDeviation: f.radius ?? 0,
    dx: f.x ?? 0,
    dy: f.y ?? 0,
    ...(has("shadowAbove") ? { above: true } : {}),
    ...(has("shadowOnly") ? { only: true } : {}),
    ...(has("invertsAlpha") ? { inverted: true } : {}),
  };
}

function multiplied(value) {
  const by = hexColor(value);
  if (!by) return "a color multiplication whose color was not recorded";
  const [r, g, b, a] = [1, 3, 5, 7].map(
    (at) => parseInt(by.slice(at, at + 2), 16) / 255,
  );
  return scaled([r, g, b], 0, a);
}

/** The model filter of a SwiftUI filter in its own space, or the reason there is none. */
export function modelFilter(f) {
  switch (f?.kind) {
    case "blur":
      return (f.options ?? []).includes("opaque")
        ? "a blur whose result is opaque is not modeled"
        : { kind: "blur", stdDeviationX: f.radius, stdDeviationY: f.radius };
    case "shadow":
      return shadow(f);
    case "colorMatrix":
      return f.values?.length === 20
        ? { kind: "colorMatrix", values: f.values }
        : "a color matrix has 20 values";
    case "colorMultiply":
      return multiplied(f.color);
    case "brightness":
    case "contrast":
    case "saturation":
    case "grayscale":
    case "colorInvert":
      return amounts[f.kind](f.amount ?? 1);
    case "hueRotation":
      return hueRotation(f.angle);
    case "luminanceToAlpha":
      return {
        kind: "colorMatrix",
        values: [...Array(15).fill(0), ...REC709, 0, 0],
      };
    case "alphaThreshold": {
      const color = hexColor(f.color ?? [0, 0, 0, 255]);
      return color
        ? { kind: "alphaThreshold", min: f.min, max: f.max ?? 1, color }
        : "an alpha threshold whose color was not recorded";
    }
    default:
      return `the filter ${f?.kind} is not modeled`;
  }
}

/** The `contextFilter` marker of an `addFilter` call (context-filters.mjs). */
export function filterCommands(v, { unsupported }) {
  const { filter } = v;
  if (filter?.kind === "projectionTransform") {
    const projection = flat(filter.matrix);
    return projection
      ? [{ op: "contextFilter", layer: { localProjection: projection } }]
      : [unsupported("addFilter", "a projection has 9 values")];
  }
  const found = modelFilter(filter);
  if (typeof found === "string") return [unsupported("addFilter", found)];
  const linear = (v.options ?? []).includes("linearColor");
  return [
    {
      op: "contextFilter",
      layer: {
        localFilters: [found],
        ...(linear ? { filterColorSpace: "srgb-linear" } : {}),
      },
    },
  ];
}
