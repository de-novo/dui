// SwiftUI `ImagePaint`: a part of an image, repeated over a shape. Measured with
// `ImageRenderer` on macOS 26.5: the part keeps its size in the image times `scale`, and the
// tiles do not begin at the corner of the shape but `origin * (pixels - 1)` image pixels from
// it. Near its edge a part mixes with the image around it, and past the image its edge pixels
// go on.

const dp = (value) => ({ value, unit: "dp" });
const short = (n) => Number(n.toFixed(6)) + 0;
const SIDES = [
  ["x", "width"],
  ["y", "height"],
];

/** The layer of an image with its `width` and `height` in pixels and its `scale`. */
export function imagePaint({ image, part, scale }) {
  const { path, scale: density = 1, ...pixels } = image ?? {};
  const known = Object.keys(pixels).every((name) => name === "width" || name === "height");
  if (typeof path !== "string" || !known || !(density > 0) || !(scale > 0)) return;
  const factor = scale / density;
  const layer = { size: { kind: "explicit" }, position: {}, repeat: {}, origin: "borderBox" };
  for (const [axis, side] of SIDES) {
    const count = pixels[side];
    if (!Number.isFinite(part?.[axis]) || !(part[side] > 0) || !(count > 0)) return;
    layer.size[side] = dp(short(part[side] * count * factor));
    const start = short(part[axis] * (count - 1) * factor);
    layer.position[axis] = { alignment: 0, ...(start && { offset: dp(start) }) };
    layer.repeat[axis] = "repeat";
  }
  const shares = [part.x, part.y, part.width, part.height];
  const whole = shares.every((share, at) => share === [0, 0, 1, 1][at]);
  const paint = { kind: "image", reference: { kind: "project", path } };
  return {
    kind: "fillLayers",
    layers: [{ paint: whole ? paint : { ...paint, part: shares }, ...layer }],
  };
}
