// The corners and the outlines the host recorded, written as the styles of a look.

/// Four corners, clockwise from the top left. Corners that are the same need one style only.
export function corners(all) {
  const [topLeft, topRight, bottomRight, bottomLeft] = all;
  return {
    borderTopLeftRadius: topLeft, borderTopRightRadius: topRight, borderBottomRightRadius: bottomRight, borderBottomLeftRadius: bottomLeft,
  };
}

const rounded = (value) => Math.round(value * 1000) / 1000;

/// The path of a closed shape of cubic curves, whose unit square becomes a square of `size`
/// in the middle of a box of `box`.
export function outline(curves, size, box) {
  const place = (value) => rounded((value - 0.5) * size + box / 2);
  const point = (curve, at) => `${place(curve[at])} ${place(curve[at + 1])}`;
  return `M${point(curves[0], 0)}${curves.map((curve) => `C${[2, 4, 6].map((at) => point(curve, at)).join(" ")}`).join("")}Z`;
}
