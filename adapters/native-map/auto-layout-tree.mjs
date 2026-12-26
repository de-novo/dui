// Auto Layout constraints in a tree of views, where a source writes them wherever it likes.
//
// - The element of a constraint is the view it moves. One written on the view around it, in
//   `addConstraints(_:)`, a visual format or a call, goes to the child that it names, seen from
//   there: `self` of the parent is `superview` of the child, and `#id` of the child is `self`.
// - What a source sets on a constraint later belongs to it. The fact that makes the constraint
//   has an `id`, and `NSLayoutConstraint.constant`, `priority` or `isActive` names it with `of`.
// - The model names an element by its place in the tree, so `#id` becomes that name at the end.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { definingInput } from "./inputs.mts";
import { unresolvedValue } from "./style-facts.mjs";

const PARTS = new Map(registry.entries.filter(({ kind }) => kind === "viewConstraints").map(({ input, part }) => [input, part]));
const LISTS = ["list", "near", "away"];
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

const listOn = (fact, constraints) => ({ ...fact, path: fact.platform === "macOS" ? "AppKit.NSView.constraints" : "UIKit.UIView.constraints", value: constraints });
const asList = (fact) => listOn(fact, [{ api: fact.path, args: fact.value }]);

/** A plain length of the view itself, whose side alone says what it is. */
function ownLength(value) {
  const side = value.self?.value ?? value.self;
  return isRecord(side) && side.item === "self" && !side.guide ? { ...value, self: { value: side.attribute } } : value;
}

function settledFact(fact, settings, met, facts) {
  if (!makes(fact)) return fact;
  const { id, ...rest } = fact;
  const own = settings[id] ?? {};
  const inside = new Set(id === undefined ? [] : [id]);
  const value = settledValue(rest.value, settings, inside);
  for (const name of inside) met.add(name);
  if ([...inside].some((name) => Object.values(settings[name] ?? {}).includes(null))) return { ...rest, value, problem: "Several views set the same member of this constraint, in an order that is not known" };
  const next = { ...rest, value: isRecord(value) ? withSettings(value, own) : value };
  return dimension(next, facts);
}

// A plain length holds always, with full strength, and for the whole frame.
function dimension(next, facts) {
  if (!LENGTH.test(next.path) || !isRecord(next.value)) return next;
  return hasInsets(next, facts) || ["priority", "isActive"].some((name) => next.value[name] !== undefined) ? asList(next) : { ...next, value: ownLength(next.value) };
}

/** Whether a view has insets between its frame and the rectangle that constraints hold for. */
const hasInsets = (target, facts) => facts.some(({ platform, path, on, state }) =>
  platform === target.platform && on === target.on && (state === undefined || state === target.state) &&
  /\.(?:withA|a)lignmentRectInsets(?:\(_:\))?$/.test(path));

// Single-element callers bypass the tree reader. Preserve alignment sizes as
// constraints before the SDK constructors resolve the list's anchor values.
export function alignmentDimensions(facts) {
  return facts.map((fact) => dimension(fact, facts));
}

function withLaterSettings(root) {
  const settings = laterSettings(root);
  const met = new Set();
  const settled = eachView(root, (node) => (node.facts ? { ...node, facts: node.facts.map((fact) => settledFact(fact, settings, met, node.facts)) } : { ...node }));
  // A setting of a constraint that nobody makes stays, and is reported.
  return eachView(settled, (node) => (node.facts ? { ...node, facts: node.facts.filter(({ path, of }) => !(SETTER.test(path) && met.has(of))) } : { ...node }));
}

// --- Constraints on the view around the one they move ---

/** `value` with every item it names seen from the child `id`. */
function seenFrom(id, value) {
  if (Array.isArray(value)) return value.map((one) => seenFrom(id, one));
  if (value === "self") return "superview";
  if (value === `#${id}`) return "self";
  return isRecord(value) ? Object.fromEntries(Object.entries(value).map(([name, one]) => [name, seenFrom(id, one)])) : value;
}

const names = (value, id) => (typeof value === "string" ? value === `#${id}` : value !== null && typeof value === "object" && Object.values(value).some((one) => names(one, id)));

/** The constraints in a list, and the list with others in their place. */
function listed({ value }) {
  if (Array.isArray(value)) return [value, (list) => list];
  const [name, given] = Object.entries(value ?? {}).find(([, one]) => isRecord(one) && (Array.isArray(one.value) || isRecord(one.value))) ?? [];
  if (!name) return;
  return [[given.value].flat(), (list) => ({ ...value, [name]: { ...given, value: list } })];
}

/** What a fact of a view says of each of its children, and what it keeps for itself. */
function dealt(fact, ids) {
  const named = ids.filter((id) => names(fact.value, id));
  if (!makes(fact) || !named.length) return { kept: [fact], handed: [] };
  const part = partOf(fact);
  if (part === "format") return { kept: [], handed: named.map((id) => [id, { ...fact, value: seenFrom(id, fact.value) }]) };
  const list = LISTS.includes(part) ? listed(fact) : [[{ api: fact.path, args: fact.value }], (value) => value];
  if (!list) return { kept: [fact], handed: [] };
  const [constraints, within] = list;
  const holding = (some) => (LISTS.includes(part) ? { ...fact, value: within(some) } : listOn(fact, some));
  const own = constraints.filter((one) => !named.some((id) => names(one, id)));
  return {
    kept: own.length ? [holding(own)] : [],
    handed: named.map((id) => [id, holding(seenFrom(id, constraints.filter((one) => names(one, id))))]),
  };
}

function withHandedConstraints(node) {
  const lists = [node.children, node.content, ...Object.values(node.slots ?? {})].filter(Array.isArray);
  const ids = lists.flat().flatMap((one) => (isView(one) && one.id !== undefined ? [one.id] : []));
  const shares = (node.facts ?? []).map((fact) => dealt(fact, ids));
  const handed = shares.flatMap((share) => share.handed);
  if (!handed.length) return { ...node };
  const take = (list) => list.map((one) => (isView(one) ? { ...one, facts: [...(one.facts ?? []), ...handed.flatMap(([id, fact]) => (id === one.id ? [fact] : []))] } : one));
  const next = { ...node, facts: shares.flatMap((share) => share.kept) };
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
