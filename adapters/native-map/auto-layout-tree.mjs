// Auto Layout constraints in a tree of views, where a source writes them wherever it likes.
//
// - The element of a constraint is the view it moves. One written on the view around it, in
//   `addConstraints(_:)`, a visual format or a call, goes to the child that it names, seen from
//   there: `self` of the parent is `superview` of the child, and `#id` of the child is `self`.
// - What a source sets on a constraint later belongs to it. The fact that makes the constraint
//   has an `id`, and `NSLayoutConstraint.constant`, `priority` or `isActive` names it with `of`.
// - The model names an element by its place in the tree, so `#id` becomes that name at the end.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { place } from "./placement.mjs";
import { definingInput } from "./inputs.mts";
import { unresolvedValue } from "./style-facts.mjs";

const PARTS = new Map(registry.entries.filter(({ kind }) => kind === "viewConstraints").map(({ input, part }) => [input, part]));
const partOf = ({ platform, path }) => PARTS.get(definingInput(`${platform}/${path}`));
const LENGTH = /\.NSLayoutDimension\.constraint\(\w+ToConstant:\)$/;
const makes = (fact) => partOf(fact) !== undefined || LENGTH.test(fact.path);
const SETTER = /^(?:UIKit|AppKit)\.NSLayoutConstraint\.(constant|priority|isActive)$/;
const ARGUMENTS = { constant: "c", priority: "priority", isActive: "isActive" };

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const isView = (item) => isRecord(item);

/** The tree with `change` made to every view, from the outermost. */
function eachView(node, change) {
  const next = change(node);
  const all = (list) => list.map((one) => (isView(one) ? eachView(one, change) : one));
  for (const name of ["children", "content"]) if (Array.isArray(next[name])) next[name] = all(next[name]);
  if (isRecord(next.slots)) next.slots = Object.fromEntries(Object.entries(next.slots).map(([name, list]) => [name, Array.isArray(list) ? all(list) : list]));
  return next;
}

// --- What a source sets on a constraint later ---

/** What the tree sets on each constraint: `{ member: { value, unit } }` by its name. A member
 * that two views set to different values has no order, and is `null`. */
function laterSettings(root) {
  const settings = new Map();
  eachView(root, (node) => {
    const own = new Map();
    for (const { path, of, value, unit } of node.facts ?? []) {
      const member = SETTER.exec(path)?.[1];
      if (member && of !== undefined) own.set(JSON.stringify([of, ARGUMENTS[member]]), isRecord(value) ? value : { value, ...(unit === undefined ? {} : { unit }) });
    }
    for (const [key, value] of own) settings.set(key, settings.has(key) && !same(settings.get(key), value) ? null : value);
    return { ...node };
  });
  const byName = {};
  for (const [key, value] of settings) {
    const [name, member] = JSON.parse(key);
    (byName[name] ??= {})[member] = value;
  }
  return byName;
}

/** The arguments of a constraint with what is set on it. A number without a unit has the one
 * of the number it replaces. */
function withSettings(args, own = {}) {
  const set = Object.entries(own).filter(([, one]) => one).map(([name, one]) => [name, one.unit === undefined && args?.[name]?.unit ? { ...one, unit: args[name].unit } : one]);
  return { ...args, ...Object.fromEntries(set) };
}

/** A constraint inside a list, `{ api, args, id }`, or the values around it, with its settings. */
function settledValue(value, settings, met) {
  if (Array.isArray(value)) return value.map((one) => settledValue(one, settings, met));
  if (!isRecord(value)) return value;
  const { id, ...rest } = value;
  if (typeof value.api !== "string" || id === undefined) return Object.fromEntries(Object.entries(value).map(([name, one]) => [name, settledValue(one, settings, met)]));
  met.add(id);
  return { ...rest, args: withSettings(rest.args, settings[id]) };
}

function settledFact(fact, settings, met) {
  if (!makes(fact)) return fact;
  const { id, ...rest } = fact;
  const own = settings[id] ?? {};
  const inside = new Set(id === undefined ? [] : [id]);
  const value = settledValue(rest.value, settings, inside);
  for (const name of inside) met.add(name);
  if ([...inside].some((name) => Object.values(settings[name] ?? {}).includes(null))) return { ...rest, value, problem: "Several views set the same member of this constraint, in an order that is not known" };
  return { ...rest, value: isRecord(value) ? withSettings(value, own) : value };
}

// Only the constraint arguments and their scope participate in geometry.
export function alignmentDimensions(facts, conflicts = new Set()) {
  if (!facts.some((f) => LENGTH.test(f.path))) return facts;
  const inputs = facts.map(({ platform, path, on, state, value }, i) => ({
    platform, path, on, state, length: !conflicts.has(i) && LENGTH.test(path),
    insets: /\.(?:withA|a)lignmentRectInsets(?:\(_:\))?$/.test(path),
    value: LENGTH.test(path) ? value : undefined,
  }));
  const edits = place("dimensions", inputs);
  return facts.map((fact, i) => {
    if (!edits[i]) return fact;
    if (edits[i] === true) {
      const side = fact.value.self?.value ?? fact.value.self;
      return { ...fact, value: { ...fact.value, self: { value: side.attribute } } };
    }
    return { ...fact, path: edits[i], value: [{ api: fact.path, args: fact.value }] };
  });
}

function withLaterSettings(root) {
  const settings = laterSettings(root);
  const met = new Set();
  const settled = eachView(root, (node) => {
    if (!node.facts) return { ...node };
    const conflicts = new Set();
    const facts = node.facts.map((fact, i) => {
      const next = settledFact(fact, settings, met);
      if (next.problem && next.problem !== fact.problem) conflicts.add(i);
      return next;
    });
    return { ...node, facts: alignmentDimensions(facts, conflicts) };
  });
  // A setting of a constraint that nobody makes stays, and is reported.
  return eachView(settled, (node) => (node.facts ? { ...node, facts: node.facts.filter(({ path, of }) => !(SETTER.test(path) && met.has(of))) } : { ...node }));
}

// --- Constraints on the view around the one they move ---

// Only names and the structure around them matter to ownership. Preserve
// opaque leaves (including explicit undefined) by position through JSON.
function constraintPlan(facts, ids) {
  const leaves = [];
  const preserve = (v) => {
    if (Array.isArray(v)) return v.map(preserve);
    if (isRecord(v)) return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, preserve(x)]));
    if (typeof v === "string" && (v.startsWith("#") || v === "self")) return v;
    return leaves.push(v) - 1;
  };
  const restore = (v) => {
    if (Array.isArray(v)) return v.map(restore);
    if (isRecord(v)) return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, restore(x)]));
    return typeof v === "number" ? leaves[v] : v;
  };
  const inputs = facts.map((fact) => fact && { ...fact, value: preserve(fact.value) });
  const plans = place("constraints", { ids: ids.map(String), facts: inputs });
  for (const plan of plans) if (plan) {
    if (plan.kept) plan.kept.value = restore(plan.kept.value);
    for (const { edit } of plan.handed) edit.value = restore(edit.value);
  }
  return plans;
}

function withHandedConstraints(node) {
  const lists = [node.children, node.content, ...Object.values(node.slots ?? {})].filter(Array.isArray);
  const ids = lists.flat().flatMap((one) => (isView(one) && one.id !== undefined ? [one.id] : []));
  if (!ids.length || !node.facts?.some(makes)) return { ...node };
  const facts = node.facts.map((fact) => makes(fact) ? {
    part: partOf(fact) ?? "single", path: fact.path, platform: fact.platform, value: fact.value,
  } : null);
  const plans = constraintPlan(facts, ids);
  const handed = plans.flatMap((plan, i) => plan ? plan.handed.map(({ index, edit }) => [ids[index], { ...node.facts[i], ...edit }]) : []);
  if (!handed.length) return { ...node };
  const take = (list) => list.map((one) => (isView(one) ? { ...one, facts: [...(one.facts ?? []), ...handed.flatMap(([id, fact]) => (id === one.id ? [fact] : []))] } : one));
  const next = { ...node, facts: node.facts.flatMap((fact, i) => !plans[i] ? [fact] : plans[i].kept ? [{ ...fact, ...plans[i].kept }] : []) };
  for (const name of ["children", "content"]) if (Array.isArray(node[name])) next[name] = take(node[name]);
  if (node.slots) next.slots = Object.fromEntries(Object.entries(node.slots).map(([name, list]) => [name, Array.isArray(list) ? take(list) : list]));
  return next;
}

/** The tree of `{ id, facts, children }` in which each constraint stands on the view it moves,
 * with everything that the source sets on it. Names are those of the source. */
export const withOwnConstraints = (root) => eachView(withLaterSettings(root), withHandedConstraints);

/** The elements beside each other, whose `edgeConstraint` names them by `ids`: the name in the
 * source to the one in the model. A name that is not beside the element stays unresolved. */
export function withModelNames(elements, ids) {
  for (const element of elements)
    for (const one of element.style ?? []) {
      if (one.property !== "edgeConstraint" || one.value.kind !== "keyword") continue;
      const missing = [];
      const value = one.value.value.replace(/#([^\s,.)]+)/g, (all, name) => (ids.has(name) ? `#${ids.get(name)}` : (missing.push(name), all)));
      if (!missing.length) one.value = { ...one.value, value };
      else {
        const reason = `A constraint names ${missing.join(" and ")}, which is no view beside this one`;
        one.value = unresolvedValue(one.from, reason);
        (element.unresolvedStyle ??= []).push({ ...one.from, reason });
      }
    }
}
