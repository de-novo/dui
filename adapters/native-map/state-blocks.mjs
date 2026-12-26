// The blocks of a Compose `Style` that hold in one state of the element: `pressed { … }`,
// `state(StyleStateKey.Focused) { … }`. The producer gives the properties that a block sets as
// facts in it. Compose runs a block in its place among the others while the state holds, so its
// facts take that place, and none do while the state does not hold. `states` of a platform in
// rules/input/native-surroundings.v1.json names the state of each block and the facts around the
// element that say it. A state that nothing says is missing, never taken as off.
import { plan } from "./control-resolution.mjs";
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (path) => path.split(".").at(-1);

// State comparisons use scalar values only. An SDK object can be truthy but
// cannot equal a table constant. Keep it and any cycles out of the request.
function scalar(value) {
  if (typeof value === "bigint" || typeof value === "number" && !Number.isFinite(value)) return value ? {} : null;
  return value && ["function", "object", "symbol"].includes(typeof value) ? {} : value;
}

function statesOf(around, { facts, members, custom }) {
  const observe = ({ path, value: given }) => {
    const value = given?.result ?? given;
    const entries = members.includes(path) || custom.includes(path) ? Object.entries(value).map(([key, one]) => [key, scalar(one)]) : undefined;
    return { path, value: scalar(value), members: entries };
  };
  return plan("states", { facts, members, custom, around: around.filter(({ path }) => typeof path === "string").map(observe) });
}

function holds(rule, value, { keys, facts }, known) {
  const active = value.active;
  const key = rule.byKey && active === undefined ? value.key : undefined;
  const keyName = key === undefined ? undefined : lastName(key);
  const result = plan("block", { rule, keys, facts, known, key, keyName, active: scalar(active?.result ?? active) });
  if (result?.problem) throw new Missing(result.problem);
  return result;
}

/** The facts with those of each block that holds in its place. */
export function withStateBlocks(facts, around, tableOf) {
  const known = new Map();
  const states = (platform, table) => {
    if (!known.has(platform)) known.set(platform, statesOf(around.filter((fact) => fact.platform === platform), table));
    return known.get(platform);
  };
  const visit = (fact) => {
    const table = tableOf(fact.platform);
    if (!table) return [fact];
    const inner = fact.value?.facts;
    const rule = own(table.blocks, fact.path);
    if (!rule) return [Array.isArray(inner) ? { ...fact, value: { ...fact.value, facts: inner.flatMap((one) => visit({ platform: fact.platform, ...one })) } } : fact];
    try {
      if (!Array.isArray(inner)) throw new Missing(`${fact.path} is code of the app, and the facts do not include the properties it sets`);
      if (!holds(rule, fact.value, table, states(fact.platform, table))) return [];
      const { platform, from, on, owner } = fact;
      return inner.flatMap((one) => visit({ platform, from, ...(on ? { on } : {}), ...(owner ? { owner } : {}), ...one }));
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      return [{ ...fact, value: undefined, problem: error.message }];
    }
  };
  return facts.flatMap(visit);
}
