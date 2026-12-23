// A clip or a blur around a transform, as the same one inside of it.
//
// An element is clipped before it is transformed, but in a chain of Compose modifiers the clip
// may be the outer one: it then stays where it is while the element moves in it. When the
// transform only scales and moves, the rectangle that stays is a rectangle of the element too,
// at other distances from its edges. A turned element would need a turned rectangle.

const AXES = { x: ["left", "right"], y: ["top", "bottom"] };
const round = (value) => Number(value.toFixed(6));

/** How the operations scale and then move one axis: `{factor, moves}`, in the order that they
 * apply in. Undefined for others, and for a factor that mirrors or flattens the element. */
function alongAxis(operations, axis) {
  let [factor, moves] = [1, []];
  for (const { scale, translate, ...other } of operations) {
    if (Object.keys(other).length) return;
    if (scale) {
      factor *= scale[axis];
      moves = moves.map((move) => ({ ...move, value: move.value * scale[axis] }));
    }
    if (translate) moves.push(translate[axis]);
  }
  return factor > 0 ? { factor, moves } : undefined;
}

/** One length for each unit of these lengths, or a sum of several. */
function total(lengths) {
  const units = new Map();
  for (const { value, unit } of lengths) units.set(unit, (units.get(unit) ?? 0) + value);
  const terms = [...units].map(([unit, value]) => ({ value: round(value), unit })).filter(({ value }) => value !== 0);
  if (terms.length === 0) return { value: 0, unit: lengths[0].unit };
  return terms.length === 1 ? terms[0] : { sum: terms };
}

const terms = (length) => length.sum ?? [length];
const times = (lengths, factor) => lengths.map(({ value, unit }) => ({ value: value * factor, unit }));

/** The inset from the edges of the element for one around the transform. A point `p` of the
 * element is seen at `o + (p - o) * factor + moves`, with the origin `o` of the transform. */
function insetInside(inset, axes, origin) {
  const inside = {};
  for (const [axis, [start, end]] of Object.entries(AXES)) {
    const { factor, moves } = axes[axis];
    const kept = 1 - 1 / factor;
    const far = [{ value: 100, unit: "percent" }, ...times([origin[axis]], -1)];
    inside[start] = total([...times(terms(inset[start]), 1 / factor), ...times([origin[axis]], kept), ...times(moves, -1 / factor)]);
    inside[end] = total([...times(terms(inset[end]), 1 / factor), ...times(far, kept), ...times(moves, 1 / factor)]);
  }
  if (!inset.round) return inside;
  const radius = (length, axis) => total(times(terms(length), 1 / axes[axis].factor));
  const corner = ([name, { x, y }]) => [name, { x: radius(x, "x"), y: radius(y, "y") }];
  return { ...inside, round: Object.fromEntries(Object.entries(inset.round).map(corner)) };
}

/** The `clipShape` value inside of the transform `operations` around `origin` for one outside
 * of it, or undefined where the model has no such clip. */
export function clipInside(value, operations, origin) {
  const [x, y] = ["x", "y"].map((axis) => alongAxis(operations, axis));
  if (!x || !y || value.kind !== "clipShape") return;
  if (!value.clips.every(({ shape, ...more }) => shape.inset && Object.keys(more).length === 0)) return;
  return { ...value, clips: value.clips.map(({ shape }) => ({ shape: { inset: insetInside(shape.inset, { x, y }, origin) } })) };
}

/** The `filter` value inside of a transform for one outside of it: a blur has its radius on the
 * screen, so a scaled element needs another one. Undefined for a blur of an element that is
 * scaled more along one axis than along the other. */
export function filterInside(value, operations) {
  if (!value.operations?.some(({ kind }) => kind === "blur")) return value;
  const turned = operations.filter(({ rotate }) => !rotate);
  const [x, y] = ["x", "y"].map((axis) => alongAxis(turned, axis));
  if (!x || !y || x.factor !== y.factor) return;
  const inside = (one) => (one.kind === "blur" ? { ...one, radius: { ...one.radius, value: round(one.radius.value / x.factor) } } : one);
  return { ...value, operations: value.operations.map(inside) };
}
