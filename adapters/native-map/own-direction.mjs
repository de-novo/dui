// Bind direction decisions to the original SDK values and source facts.
import { plan } from "./control-resolution.mjs";
import { Missing } from "./missing-fact.mjs";

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const negative = (node) => (isObject(node) ? { ...node, value: -node.value } : -node);
const direction = (kind, own, input) => plan("direction", { kind, own, ...input });
const around = (fact) => {
  if (!["ltr", "rtl"].includes(fact.direction)) throw new Missing("It depends on the text direction around the element, and the facts do not include it");
  return fact.direction;
};

function sides(value, physical, own) {
  if (!isObject(value)) return value;
  const result = plan("sides", { keys: Object.keys(value), physical, own, alignment: "y" in value && "start" in value });
  if (result.problem) throw new TypeError(`Cannot read properties of undefined (reading '${result.problem}')`);
  if (!result.alignment) return Object.fromEntries(Object.values(value).map((item, i) => [result.keys[i], item]));
  if (!physical) return { ...value, start: negative(value.start) };
  const { start, ...rest } = value;
  return { ...rest, x: result.negative ? negative(start) : start };
}

export const directionRules = {
  ownSides({ rule, read, given }) {
    if (!rule.physical && !direction("ownSides", given("textDirection"), { outside: around(read[0]) })) return {};
    return { change: (fact) => ({ ...fact, value: sides(fact.value, rule.physical, rule.physical && given("textDirection")) }) };
  },

  ownOrder({ rule, read, given, facts }) {
    const own = given("textDirection");
    const outside = around(read[0]);
    const axis = facts.findLast(({ path }) => path.endsWith(".direction"))?.value;
    const order = direction("ownOrder", own, { outside, axis, rule, facts: facts.map(({ path, value }) => ({ path, value: typeof value === "string" ? value : undefined })) });
    if (!order) return {};
    if (order.problem) throw new Missing(order.problem);
    const edits = new Map(order.changes.map(({ at, value }) => [facts[at], { ...facts[at], value: value ?? facts[at].value }]));
    const change = (fact) => edits.get(fact) ?? fact;
    return order.reverse ? { gives: [{ ...read[0], path: rule.gives, value: "reversed" }], change } : { change };
  },

  ownColumns({ rule, read, given }) {
    const outside = around(read[0]);
    const own = given("textDirection");
    if (!direction("ownColumns", own, { outside })) return {};
    return { gives: [{ ...read[0], path: rule.gives, value: own }, { ...read[0], path: rule.gives, value: outside, on: "cell" }] };
  },

  ownPicture({ rule, read, given, facts, like }) {
    const outside = around(read[0]);
    const turning = facts.findLast(({ path }) => path.endsWith(".matchTextDirection"));
    const result = direction("ownPicture", given("textDirection"), { outside, turning: turning?.value === true });
    if (!result) return {};
    const change = (fact) => (fact === turning ? { ...fact, value: false } : fact);
    const gives = Object.entries(result).map(([key, value]) => like(rule.gives[key], value));
    return gives.length ? { gives, change } : { change };
  },

  ownOffset({ given }) {
    if (!direction("ownOffset", given("textDirection"))) return {};
    return { change: (fact) => (isObject(fact.value) && "dx" in fact.value ? { ...fact, value: { ...fact.value, dx: negative(fact.value.dx) } } : fact) };
  },

  scrollbarSide({ rule, read, given, like }) {
    return { gives: [like(rule.gives, direction("scrollbarSide", given(read[0].path.split(".").at(-1))))] };
  },
};
