// The way a box takes from one laid-out place to another, where a platform bends it (source
// model §9, `geometry.path`).
import { argumentsOf, gap, isNode, numberOf, own, ruleOf } from "./motion-table.mjs";

const THIRD = 1 / 3;

/** One segment of path data as the six numbers of a cubic, from the point before it. */
const CUBICS = {
  line: ({ x, y }, from) => [from.x + (x - from.x) * THIRD, from.y + (y - from.y) * THIRD, x - (x - from.x) * THIRD, y - (y - from.y) * THIRD, x, y],
  cubic: ({ x1, y1, x2, y2, x, y }) => [x1, y1, x2, y2, x, y],
  quad: ({ x1, y1, x, y }, from) => [from.x + 2 * (x1 - from.x) * THIRD, from.y + 2 * (y1 - from.y) * THIRD, x + 2 * (x1 - x) * THIRD, y + 2 * (y1 - y) * THIRD, x, y],
};

/** A segment as the six numbers of a cubic. */
export const cubicOf = (segment, from) => (own(CUBICS, segment.kind) ?? gap("A segment of this kind has no form in the model", segment.kind))(segment, from);

/** The pattern of a path, turned and scaled so that it runs from (0, 0) to (1, 0). */
function patternOf(segments) {
  if (typeof segments === "string") gap(segments);
  const [first, ...rest] = segments;
  if (first?.kind !== "move" || !rest.length) gap("A pattern of movement needs path data that starts at a point");
  let from = first;
  const cubics = rest.map((segment) => {
    const points = cubicOf(segment, from);
    from = segment;
    return points;
  });
  const way = { x: from.x - first.x, y: from.y - first.y };
  const square = way.x * way.x + way.y * way.y;
  if (!square) gap("A pattern of movement must not end where it starts");
  const placed = ([x, y]) => [((x - first.x) * way.x + (y - first.y) * way.y) / square, ((y - first.y) * way.x - (x - first.x) * way.y) / square];
  const pairs = (numbers) => [0, 2, 4].flatMap((at) => placed(numbers.slice(at)));
  const last = cubics.length - 1;
  // The end is exact by definition, whatever the rounding says.
  return cubics.map((numbers, index) => (index === last ? [...pairs(numbers).slice(0, 4), 1, 0] : pairs(numbers)));
}

/** The `path` of a geometry change for a name or call of the source, or nothing for a
 * straight way. `segments` gives the segments of path data, or the reason why there are none. */
export function pathOf(platform, call, { segments } = {}) {
  if (call === undefined || call === null) return undefined;
  const name = isNode(call) ? call.type : call;
  const rule = (typeof name === "string" && ruleOf(platform, "paths", name)) || gap("The way the box takes is not known", typeof name === "string" ? name : undefined);
  if (rule.open) gap(rule.open, name);
  if (rule.straight) return undefined;
  const values = argumentsOf(rule, call.arguments);
  const { kind, ...fields } = rule.curve;
  if (rule.data) {
    const data = values[rule.data];
    if (typeof data !== "string") gap("A motion value is not known", rule.data);
    return { curve: { kind, segments: patternOf(segments(data)) }, ...(rule.points ? { points: rule.points } : {}) };
  }
  const read = (value) => (typeof value === "string" && value.startsWith("$") ? numberOf(platform, values[value.slice(1)], value.slice(1)) : value);
  const curve = { kind, ...Object.fromEntries(Object.entries(fields).map(([field, value]) => [field, read(value)])) };
  return { curve, ...(rule.points ? { points: rule.points } : {}) };
}
