// The layouts of Android that stand in the place of another element: that of an `include`, of a stub
// once it is inflated, and the one that a preference has instead of its usual row. The caller gives
// the root view of the file. `layouts` of rules/input/content says which argument has it, and what
// the element in the source keeps of its own place.
import { returned } from "./callback-results.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isView = (value) => typeof value?.type === "string";
const lastName = (path) => path.split(".").at(-1);
const nameOfFact = (fact) => lastName(fact.path ?? "");

/** The names that `pick` chooses, among the arguments of a node and in its style facts. */
function taken(node, pick) {
  const args = Object.fromEntries(Object.entries(node.arguments ?? {}).filter(([name]) => pick(name)));
  return { args, facts: (node.facts ?? []).filter((fact) => pick(nameOfFact(fact))) };
}

/** The view with the names of the element in the source in the place of its own. */
function placed(view, element, { prefix, needs, also = [] }) {
  const has = (name) => own(element.arguments, name) !== undefined || (element.facts ?? []).some((fact) => nameOfFact(fact) === name);
  const isPlace = (name) => name.startsWith(prefix);
  // An include without both of its lengths keeps the whole place of the root view.
  const moves = needs.every(has);
  const given = taken(element, (name) => (moves && isPlace(name)) || also.includes(name));
  const kept = taken(view, (name) => !(moves && isPlace(name)) && !(also.includes(name) && has(name)));
  const facts = [...kept.facts, ...given.facts];
  return { ...view, location: view.location ?? element.location, arguments: { ...kept.args, ...given.args }, ...(facts.length && { facts }) };
}

/** The view of the layout in the place of the element, or the element where it has no other. */
export function withLayout(rules, node, nameOf) {
  const rule = own(rules, nameOf(node?.type, rules));
  if (!rule || typeof node !== "object") return node;
  const { [rule.layout]: layout, ...rest } = node.arguments ?? {};
  if (rule.while && own(rest, rule.while) !== true) {
    const { [rule.while]: _, ...others } = rest;
    return { ...node, arguments: others, declares: [...(node.declares ?? []), ["display", "none"]] };
  }
  if (layout === undefined || layout === null) return node;
  const view = returned(layout);
  if (!isView(view)) return { ...node, arguments: rest, unknown: `The views in the layout of ${node.type} are not among the facts` };
  return withLayout(rules, rule.keeps ? placed(view, node, rule.keeps) : { ...view, location: view.location ?? node.location }, nameOf);
}
