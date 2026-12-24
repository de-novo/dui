// Constraints that a source writes on the view around those they move: in `addConstraint(_:)`,
// in `constraints`, or as a visual format. The element of a constraint is the view it moves, so
// each child gets the list with the items named from its own place: `self` of the parent is
// `superview` of the child, and the child's own `#id` is `self`. What a child does not appear in
// is left out by the converter (`auto-layout.mjs`).
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { definingInput } from "./native-inputs.mjs";

const LISTS = new Set(registry.entries.filter(({ kind, part }) => kind === "viewConstraints" && ["list", "format"].includes(part)).map(({ input }) => input));
const isList = ({ platform, path }) => LISTS.has(definingInput(`${platform}/${path}`));
const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

/** `value` with every item it names seen from the child `id`. */
function seenFrom(id, value) {
  if (Array.isArray(value)) return value.map((one) => seenFrom(id, one));
  if (value === "self") return "superview";
  if (value === `#${id}`) return "self";
  return isRecord(value) ? Object.fromEntries(Object.entries(value).map(([name, one]) => [name, seenFrom(id, one)])) : value;
}

/** Whether a constraint of a parent names one of its children. */
const namesChild = (value) => (typeof value === "string" ? value.startsWith("#") : value !== null && typeof value === "object" && Object.values(value).some(namesChild));

/**
 * The tree of `{ id, facts, children }` in which each list of constraints on a parent stands on
 * the children that it names.
 */
export function withOwnConstraints(node) {
  const handed = (node.facts ?? []).filter((fact) => isList(fact) && namesChild(fact.value));
  const children = (node.children ?? []).map((child) => {
    const own = handed.filter(({ value }) => JSON.stringify(value).includes(`"#${child.id}"`));
    return withOwnConstraints({ ...child, facts: [...(child.facts ?? []), ...own.map((fact) => ({ ...fact, value: seenFrom(child.id, fact.value) }))] });
  });
  return { ...node, ...(node.children ? { children } : {}) };
}
