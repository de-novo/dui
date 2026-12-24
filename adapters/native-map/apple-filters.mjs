// Core Image filters on a layer or a view of Apple, and the image that masks a material.
// Measured with `CARenderer` on macOS 26.5: a blend mode by its name (`multiplyBlendMode`)
// mixes the encoded colors, as the model's modes do. A filter object of the same mode mixes
// linear light, and so does every filter of a color; only what picks one of the two parts is
// the same in both. A Gaussian blur is as wide as the model's blur of that radius.
import { Missing } from "./missing-fact.mjs";

const NAMED = /^([a-z]+(?:[A-Z][a-z]+)?)BlendMode$/;
const MODES = new Set(["multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity"]);
const SAME_IN_BOTH = { CIDarkenBlendMode: "darken", CILightenBlendMode: "lighten", CISourceAtopCompositing: "source-atop" };
const FILTER = "CoreImage.CIFilter";
// Core Image Filter Reference: the radius of `CIGaussianBlur` is 10 unless it is given.
const USUAL_RADIUS = 10;

const inKebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
const dp = (value) => ({ value, unit: "dp" });
const percent = (part, whole) => ({ value: (part / whole) * 100, unit: "percent" });
const EDGES = ["top", "right", "bottom", "left"];

/** The name and the inputs of a filter object. */
function filterOf(value) {
  const { name, ...inputs } = value?.type === FILTER ? (value.arguments ?? {}) : {};
  if (typeof name !== "string") throw new Missing("The value is no Core Image filter with a name");
  return { name, inputs };
}

function blendOf(value) {
  if (typeof value === "string") {
    const mode = inKebab(NAMED.exec(value)?.[1] ?? "");
    if (!MODES.has(mode)) throw new Missing(`${value} is no blend mode of a layer`);
    return mode;
  }
  const { name } = filterOf(value);
  if (!Object.hasOwn(SAME_IN_BOTH, name)) throw new Missing(`${name} mixes linear light, which the blend modes of the model do not`);
  return SAME_IN_BOTH[name];
}

function blurOf(value) {
  const { name, inputs } = filterOf(value);
  if (name !== "CIGaussianBlur") throw new Missing(`${name} changes linear light, which the filters of the model do not`);
  const { inputRadius = USUAL_RADIUS, ...more } = inputs;
  if (Object.keys(more).length || !(inputRadius >= 0)) throw new Missing("The blur has inputs that are not known");
  return { kind: "blur", radius: dp(inputRadius) };
}

/** An image over the whole box, of which the parts at its caps keep their size: `scale`
 * pixels of the image make one point. */
function maskOf({ path, scale = 1, capInsets, resizingMode = "stretch" } = {}) {
  if (typeof path !== "string") throw new Missing("The mask is no image of the project");
  const source = { kind: "image", reference: { kind: "project", path } };
  const caps = EDGES.map((side) => capInsets?.[side] ?? 0);
  if (resizingMode !== "stretch") throw new Missing("A mask that repeats from a corner has no form in the model");
  if (caps.every((cap) => cap === 0)) {
    const size = { kind: "explicit", width: percent(1, 1), height: percent(1, 1) };
    return { property: "maskLayers", value: { kind: "fillLayers", layers: [{ paint: source, size, repeat: { x: "noRepeat", y: "noRepeat" } }] } };
  }
  const sides = (values) => Object.fromEntries(EDGES.map((side, k) => [side, values[k]]));
  return {
    property: "maskBorder",
    value: {
      kind: "nineSlice",
      source,
      slice: sides(caps.map((cap) => cap * scale)),
      fill: true,
      width: sides(caps.map(dp)),
      outset: sides([0, 0, 0, 0]),
      repeat: { x: "stretch", y: "stretch" },
    },
  };
}

const rule = (property, valueOf) => ({ read, like }) => {
  const { value } = read.at(-1);
  if (value === null) return {};
  return { gives: [like("model", undefined, { model: { property, value: valueOf(value) } })] };
};

export const appleFilterRules = {
  layerBlend: rule("blendMode", (value) => ({ kind: "keyword", value: blendOf(value) })),
  layerFilters: rule("filter", (list) => {
    if (!Array.isArray(list)) throw new Missing("The filters are no list");
    return list.length ? { kind: "filters", operations: list.map(blurOf) } : { kind: "keyword", value: "none" };
  }),
  imageMask({ read, like }) {
    const { value } = read.at(-1);
    return value === null ? {} : { gives: [like("model", undefined, { model: maskOf(value) })] };
  },
};
