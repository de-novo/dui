// What Core Animation keeps of a layer's own drawing (`CALayer.contentsFormat`). Measured by
// scripts/platforms/appkit-pictures.swift: `gray8Uint` keeps the light of each color, weighed as in
// the sRGB primaries under the white of a gray profile (D50), and `RGBA8Uint` and `RGBA16Float`
// keep every color that the facts can name.
const LIGHT = [0.22249, 0.7169, 0.06061, 0, 0];
const GRAY = [...LIGHT, ...LIGHT, ...LIGHT, 0, 0, 0, 1, 0];
const FORMATS = { gray8Uint: GRAY, RGBA8Uint: undefined, RGBA16Float: undefined };

/** The commands of a layer with the contents format whose fact is among `facts`. */
export function keptByFormat(commands, facts) {
  const name = facts.map(({ path }) => String(path).split("CALayerContentsFormat.")[1]).find(Boolean);
  const values = FORMATS[name];
  if (!values) return commands;
  const layer = { op: "beginLayer", opacity: 1, blend: "source-over", filters: [{ kind: "colorMatrix", values }], filterColorSpace: "srgb-linear" };
  return [layer, ...commands, { op: "endLayer" }];
}
