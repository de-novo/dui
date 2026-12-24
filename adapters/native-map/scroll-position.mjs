// Where a scroll view starts: at an offset, at an edge of its content or at one of the views in
// it. `$scroll` of a class in rules/input/content/apple-scroll.v1.json names the arguments that
// say it. The offset and the edge become declarations of the scroll view, and a view that it
// shows gets its own.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const px = (value) => ({ kind: "length", value, unit: "px" });

/** How far the content is scrolled. `undefined` for a place before its start, which shows empty
 * space that no scroll container of the model has. */
function offsets(point, inset = {}) {
  const known = [["x", "left", "initialScrollOffsetX"], ["y", "top", "initialScrollOffsetY"]].filter(([axis]) => point[axis] !== undefined);
  const pairs = known.map(([axis, side, property]) => [property, point[axis] + (own(inset, side)?.value ?? own(inset, side) ?? 0)]);
  if (!pairs.length || !pairs.every(([, value]) => value >= 0)) return;
  return { declares: pairs.map(([property, value]) => [property, px(value)]) };
}

const POSITION = new Set(["idType", "id", "anchor", "edge", "point", "x", "y"]);

/** What a position object says: `{}` when it leaves the scroll view at its start. Its own
 * `anchor` changes nothing. */
function positionOf({ arguments: given = {} }, { edges }) {
  const { id, edge, point, x, y } = given;
  if (!Object.keys(given).every((name) => POSITION.has(name))) return;
  if (id != null) return { id };
  if (edge != null) return Object.hasOwn(edges, lastName(edge)) ? { declares: [["initialScrollPosition", edges[lastName(edge)]]] } : undefined;
  if (point) return offsets(point);
  return x === undefined && y === undefined ? {} : offsets({ x, y });
}

/** The tree with these declarations on the view of that id, and whether it is there. A scroll
 * view inside has positions of its own. */
function withTarget(root, { named, inside }, id, declares) {
  let isFound = false;
  const visit = (value) => {
    if (Array.isArray(value)) return value.map(visit);
    if (isFound || !(isNode(value) || value?.control)) return value;
    if (own(value.arguments, named) === id) {
      isFound = true;
      return { ...value, declares: [...(value.declares ?? []), ...declares] };
    }
    return inside.includes(value.type) ? value : within(value);
  };
  const within = (node) => {
    const output = { ...node };
    if (node.arguments) output.arguments = Object.fromEntries(Object.entries(node.arguments).map(([name, value]) => [name, visit(value)]));
    for (const key of ["children", "content"]) if (node[key]) output[key] = visit(node[key]);
    return output;
  };
  const tree = within(root);
  return isFound ? tree : undefined;
}

/** The view at the place where its scroll view shows it: where the anchor says, or as the
 * platform does without one. */
function targeted(node, rule, id, anchor) {
  const align = own(rule.anchors, lastName(anchor));
  if (anchor != null && !align) return;
  const declares = align ? [["initialScrollTarget", "nearest"], ["scrollSnapAlign", align]] : Object.entries(rule.reveal);
  return withTarget(node, rule, id, declares);
}

/** A scroll view that starts where its arguments say. */
export function scrolled(node, rule) {
  const given = node.arguments ?? {};
  const { position, id: byId, anchor, offset, holder } = rule;
  const names = [position, byId, anchor, offset].filter((name) => name && Object.hasOwn(given, name));
  const held = own(own(given, holder)?.arguments, offset);
  if (!names.length && held === undefined) return node;
  const { [holder]: outer, ...bare } = Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));
  const { [offset]: _, ...others } = outer?.arguments ?? {};
  const rest = { ...node, arguments: outer && Object.keys(others).length ? { ...bare, [holder]: { ...outer, arguments: others } } : bare };
  const point = held ?? own(given, offset);
  const inset = node.facts?.findLast(({ path }) => path.endsWith("." + rule.inset))?.value;
  const said = own(given, position) ? positionOf(given[position], rule) : point ? offsets(point.arguments?._ ?? point, inset) : { id: own(given, byId) };
  const shown = said?.id == null ? rest : targeted(rest, rule, said.id, own(given, anchor));
  if (!said || !shown) return { ...rest, unread: [...(node.unread ?? []), rule.says] };
  return said.declares ? { ...shown, declares: [...(node.declares ?? []), ...said.declares] } : shown;
}
