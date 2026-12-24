// The blocks of a Compose `Style` that hold in one state of the element: `pressed { … }`,
// `state(StyleStateKey.Focused) { … }`. The producer gives the properties that a block sets as
// facts in it. Compose runs a block in its place among the others while the state holds, so its
// facts take that place, and none do while the state does not hold. `states` of a platform in
// rules/input/native-surroundings.v1.json names the state of each block and the facts around the
// element that say it. A state that nothing says is missing, never taken as off.
import { Missing } from "./missing-fact.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (path) => path.split(".").at(-1);

/** What a value of one fact says of a state: the value itself, its opposite for `not`, and for
 * `is` whether the state has that value. */
const said = ({ not, is }, value) => {
  if (not) return { value: !value };
  if (is === undefined) return { value: typeof value === "string" ? lastName(value) : value };
  return value ? { value: is } : { other: is };
};

/** Every state that the facts around an element say, by its name or by the app's own key. The
 * last fact decides, as the app's last change does. */
function statesOf(around, { facts, members, custom }) {
  const known = new Map();
  for (const { path, value: given } of around) {
    const value = given?.result ?? given;
    const rule = own(facts, path);
    if (rule) known.set(rule.state, said(rule, value));
    if (members.includes(path))
      for (const [name, one] of Object.entries(value)) {
        const inner = Object.entries(facts).find(([fact]) => lastName(fact) === name)?.[1];
        if (inner) known.set(inner.state, said(inner, one));
      }
    if (custom.includes(path)) for (const [key, one] of Object.entries(value)) known.set(key, { value: one });
  }
  return known;
}

/** The state that a block asks for, and the value that it has to have. */
function wantedBy(rule, { key }, { keys }) {
  if (!rule.byKey) return rule;
  if (key === undefined) throw new Missing("The block holds in one state, and its facts do not include the key of the state");
  return own(keys, lastName(key)) ?? { state: key };
}

function holds(rule, value, table, known) {
  // The third argument of `state` is the app's own code.
  if (value.active !== undefined) return value.active?.result ?? value.active;
  const { state, is = true } = wantedBy(rule, value, table);
  const found = known.get(state);
  const isOpen = !found || (found.other !== undefined && found.other !== is);
  if (isOpen) throw new Missing(`The block holds in one state of the element, and the facts around it do not include ${Object.keys(table.facts).find((path) => table.facts[path].state === state) ?? state}`);
  return found.value === is;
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
