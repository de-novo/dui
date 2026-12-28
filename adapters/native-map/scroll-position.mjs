// Rust decides which view receives declarations. The host retains source
// object identity, including opaque identifiers and unrelated arguments.
import { motion } from "./motion-table.mts";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

function point(value) {
  if (!value) return;
  const { x, y } = value.arguments?._ ?? value;
  return { x, y };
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
  const inset = node.facts?.findLast(({ path }) => path.endsWith("." + rule.inset))?.value;
  const source = own(given, position);
  const args = source?.arguments ?? {};
  const plan = motion({ scroll: "position" }, {
    rule, id: own(given, byId) != null, anchor: own(given, anchor) ?? undefined,
    held: point(held), offset: point(own(given, offset)),
    inset: { left: inset?.left ?? undefined, top: inset?.top ?? undefined },
    position: source ? {
      names: Object.keys(args), id: args.id != null, edge: args.edge ?? undefined,
      point: args.point ? { x: args.point.x, y: args.point.y } : undefined, x: args.x, y: args.y,
    } : undefined,
  });
  if (plan?.target) {
    const id = plan.target === "position" ? args.id : own(given, byId);
    const tree = withTarget(rest, rule, id, plan.declares);
    if (tree) return tree;
  }
  if (!plan || plan.target) return { ...rest, unread: [...(node.unread ?? []), rule.says] };
  return plan.declares.length ? { ...rest, declares: [...(node.declares ?? []), ...plan.declares] } : rest;
}
