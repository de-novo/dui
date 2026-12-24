// Values that a view hands down to every view in it: `.disabled(true)` and
// `.environment(\.horizontalSizeClass, .compact)` of SwiftUI, and the traits of UIKit. The
// `environment` of rules/input/content.v1.json says what each value does: the `states` of the
// controls in it, or an `argument` of some classes. `null` stands for a value that draws nothing.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** Whether the rule of a value knows this one. */
const isKnown = (rule, value) => rule !== undefined && (!rule?.states || Object.hasOwn(rule.states, lastName(value)));

/** What a modifier hands down: one value that it names itself (`key` and `value`), or those that
 * its rule names. `undefined` for a value that the platform's table does not know. */
export function handedDown({ key, value, ...named }, given, { values = {} } = {}) {
  const name = lastName(own(given, key));
  const told = key ? { [name]: own(given, value) } : {};
  for (const [as, { of, values: words }] of Object.entries(named)) {
    if (!Object.hasOwn(words, lastName(given[of]))) return;
    const meant = words[lastName(given[of])];
    // `.disabled(false)` leaves what the views around it say.
    if (meant !== null) told[as] = meant;
  }
  return Object.entries(told).every(([as, one]) => one !== undefined && isKnown(own(values, as), one)) ? told : undefined;
}

/** The object in an argument that holds such values, and the arguments without it. */
function heldValues(given, holders) {
  const held = {};
  const args = { ...given };
  const unread = [];
  for (const [name, inner] of Object.entries(holders)) {
    const outer = own(args, name);
    const object = inner ? own(outer?.arguments, inner) : outer;
    if (!object?.arguments) continue;
    Object.assign(held, object.arguments);
    const others = inner ? Object.entries(outer.arguments).filter(([one]) => one !== inner) : [];
    if (others.length) args[name] = { ...outer, arguments: Object.fromEntries(others) };
    else delete args[name];
    unread.push(...Object.keys(object.arguments).map((one) => [one, [name, inner, one].filter(Boolean).join(".")]));
  }
  return { held, args, unread };
}

/** The arguments that a widget hands down to all that are in it, and those that are left. A
 * member of an argument is named with a dot, `data.alwaysUse24HourFormat`. */
function passedOn(given, passes = {}) {
  const passed = {};
  const args = { ...given };
  for (const [path, isShown] of Object.entries(passes)) {
    const [name, member] = path.split(".");
    const holder = member ? own(args, name)?.arguments : args;
    const value = own(holder, member ?? name);
    if (value === undefined) continue;
    if (isShown) passed[member ?? name] = value;
    const { [member ?? name]: _, ...others } = holder;
    if (!member) delete args[name];
    else if (Object.keys(others).length) args[name] = { ...args[name], arguments: others };
    else delete args[name];
  }
  return { passed, args };
}

/** The widget at its place: the values that hold there, and those of its arguments that they
 * decide. What the widget says itself is stronger. */
export function atPlace(node, outer, { values = {}, holders = {}, passes = {} } = {}) {
  const { held, args: others, unread } = heldValues(node.arguments ?? {}, holders);
  const { passed, args } = passedOn(others, own(passes, node.type));
  const environment = { ...outer, ...held, ...passed, ...node.environment };
  const takes = ({ argument, unless } = {}) => argument?.includes(node.type) && (own(args, unless) ?? null) === null;
  const given = Object.entries(environment).filter(([name]) => takes(own(values, name)));
  const strange = unread.filter(([name]) => !isKnown(own(values, name), held[name])).map(([, path]) => path);
  return {
    ...node,
    ...(Object.keys(environment).length ? { environment } : {}),
    ...(node.arguments || given.length ? { arguments: { ...Object.fromEntries(given), ...args } } : {}),
    ...(strange.length ? { unread: [...(node.unread ?? []), ...strange] } : {}),
  };
}

/** The states of a control of this kind and variant at its place. */
export function statesAt(environment = {}, { values = {} } = {}, { kind, variant }) {
  const names = [kind, `${kind}:${variant}`];
  return Object.entries(environment).flatMap(([name, value]) => {
    const { states = {}, on } = own(values, name) ?? {};
    return !on || on.some((one) => names.includes(one)) ? (own(states, lastName(value)) ?? []) : [];
  });
}
