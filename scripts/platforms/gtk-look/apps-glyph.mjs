// The mark over an empty list of applications: a frame that stands on its corner and two
// cogwheels, built from regular shapes. The size of the frame and its line are those of the
// picture; the wheels are this file's own, not the ones of the icon.
const SIZE = 48;
const MIDDLE = SIZE / 2;
const LINE = 5;
const CORNER = 8;

const near = (value) => Number(value.toFixed(2));
const at = (x, y) => `${near(x)} ${near(y)}`;
const polar = ([x, y], radius, angle) => at(x + radius * Math.cos(angle), y + radius * Math.sin(angle));

/// A square on its corner with round corners. `sweep` 1 goes clockwise, and 0 back, which cuts a hole.
function diamond(radius, sweep) {
  const arm = MIDDLE - CORNER;
  const turns = sweep ? [0, 1, 2, 3] : [3, 2, 1, 0];
  const corners = turns.map((turn) => {
    const angle = (turn * Math.PI) / 2;
    const center = [MIDDLE + arm * Math.cos(angle), MIDDLE + arm * Math.sin(angle)];
    const [from, to] = [-1, 1].map((side) => polar(center, radius, angle + ((sweep ? side : -side) * Math.PI) / 4));
    return `${from}A${radius} ${radius} 0 0 ${sweep} ${to}`;
  });
  return `M${corners.join("L")}Z`;
}

const hole = ([x, y], radius) => `M${at(x - radius, y)}A${radius} ${radius} 0 1 0 ${at(x + radius, y)}A${radius} ${radius} 0 1 0 ${at(x - radius, y)}Z`;

/// A wheel whose teeth are as wide as the gaps between them.
function cogwheel(center, { teeth, outer, inner, bore }) {
  const step = Math.PI / teeth;
  const edges = Array.from({ length: 2 * teeth }, (_, index) => {
    const radius = index % 2 ? inner : outer;
    return [polar(center, radius, (index - 0.5) * step), polar(center, radius, (index + 0.5) * step)].join("L");
  });
  return `M${edges.join("L")}Z${hole(center, bore)}`;
}

export const appsGlyph = {
  viewBox: `0 0 ${SIZE} ${SIZE}`,
  d: [
    diamond(CORNER, 1),
    diamond(CORNER - LINE, 0),
    cogwheel([19, 19], { teeth: 8, outer: 8, inner: 6, bore: 3 }),
    cogwheel([30, 29], { teeth: 8, outer: 6, inner: 4.4, bore: 2 }),
  ].join(""),
  source: "drawn",
};
