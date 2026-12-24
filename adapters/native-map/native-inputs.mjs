// Inputs that carry a value another registry entry already defines.
//
// A toolkit repeats one input under many names: an overload, a setter, a theme field, a
// render object field or one widget's own padding. `rules/input/native-inputs/*.v1.json`
// lists those names per platform and says which entry of `rules/input/native.v1.json`
// defines what the value means, so the value rules stay in one place.
//
// - `aliases`: `as` names the defining entry. `on` names the part of the element whose box
//   takes the value, such as the icon of a button, or the element a theme field reaches.
//   `part` does too, and replaces the part that the defining entry itself names.
//   `state` names the only runtime state in which the value is drawn. `from` names the
//   platform of the defining entry when it is another one. `value` says how the input's
//   value differs in form from the entry's, as `adapted` below describes.
// - `families`: every member of one type means the same as the member of that name on
//   another type, as for a mutable subclass or a framework that two platforms share.
// - `bundles`: the value is an object whose members are inputs of the type `of`. A `style`
//   bundle is a style resource, whose members give way to the same input on the element.
//
// A `generic` group or registry entry names inputs that the SDK does not declare one by one,
// such as the parameters of an internal class. The inventory lists only their owner.
//
// - `unconverted`: assessed inputs without a conversion, with a reason and what is missing.
import { typeOf } from "./value-types.mjs";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import android from "../../rules/input/native-inputs/android.v1.json" with { type: "json" };
import apple from "../../rules/input/native-inputs/apple.v1.json" with { type: "json" };
import appleStates from "../../rules/input/native-inputs/apple-states.v1.json" with { type: "json" };
import desktop from "../../rules/input/native-inputs/desktop.v1.json" with { type: "json" };
import flutter from "../../rules/input/native-inputs/flutter.v1.json" with { type: "json" };
import web from "../../rules/input/native-inputs/react-native.v1.json" with { type: "json" };

export const INPUT_FILES = [android, apple, appleStates, desktop, flutter, web];

const aliases = new Map();
const bundles = new Map();
const gaps = new Map();

function add(map, input, value) {
  if (aliases.has(input) || bundles.has(input) || gaps.has(input))
    throw new Error("Duplicate native input " + input);
  map.set(input, value);
}
for (const file of INPUT_FILES)
  for (const group of file.platforms) {
    const { platform } = group;
    for (const { as, from = platform, on, part, state, value, inputs } of group.aliases ?? [])
      for (const path of inputs)
        add(aliases, platform + "/" + path, { as: from + "/" + as, on, part, state, value });
    for (const { of: type, on, state, value, style, inputs } of group.bundles ?? [])
      for (const path of inputs)
        add(bundles, platform + "/" + path, { type: platform + "/" + type, on, state, value, style });
    for (const { reason, needs, inputs } of group.unconverted ?? [])
      for (const path of inputs) add(gaps, platform + "/" + path, { reason, needs });
  }

export const nativeAliases = aliases;
export const nativeBundles = bundles;
export const nativeGaps = gaps;

// Types whose members mean the same as those of another type, the most specific first.
const families = INPUT_FILES.flatMap((file) => file.families ?? [])
  .flatMap(({ from, types }) => types.map((type) => ({ type: type + ".", from: from + "." })))
  .sort((a, b) => b.type.length - a.type.length);

// The name that stands for `input`: itself when `known` holds it, or else the first known
// name among the types it shares its members with.
export function throughFamilies(input, known) {
  const seen = new Set([input]);
  for (const name of seen) {
    if (known(name)) return name;
    for (const { type, from } of families) if (name.startsWith(type)) seen.add(from + name.slice(type.length));
  }
  return input;
}

const listed = new Set([...registry.entries, ...(registry.unconverted ?? [])].map((entry) => entry.input));
const isListed = (input) =>
  listed.has(input) || aliases.has(input) || bundles.has(input) || gaps.has(input);
export const familyInput = (input) => (input === undefined ? input : throughFamilies(input, isListed));

// A defining entry may itself name the part that takes its value, such as a list extent that
// sizes each item.
const entryParts = new Map(registry.entries.filter((e) => e.on).map((e) => [e.input, e.on]));

const joined = (outer, inner) => [outer, inner].filter(Boolean).join("/") || undefined;

// The entry that defines an input, with the part and state it applies to. The producer may
// name a part or state itself, as for one resolved `WidgetStateProperty` value.
export function definingInput(input) {
  const name = familyInput(input);
  return aliases.get(name)?.as ?? name;
}

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

// The value of an input in the form its defining entry reads.
//
// - `is`: the constant that a function without arguments stands for.
// - `arg`: the plain value is this argument of the entry.
// - `rename`, `drop`: arguments under another name, and arguments without a style meaning.
// - `given`: arguments the input leaves out because they are fixed.
// - `take`: the one argument that is the entry's plain value.
// - `stateFrom`, `onFrom`: the argument that names the state in which the value is drawn, or
//   the part that takes it.
// - `only`: arguments that must hold one of these constants, because others change more.
function adapted(fact, form) {
  if (!form) return fact;
  const { is, arg, rename = {}, drop = [], given, take, stateFrom, onFrom, only = {} } = form;
  if (is !== undefined) return { ...fact, value: is, unit: undefined };
  let { value, unit, state } = fact;
  let inner;
  // A call without arguments, whose fixed arguments say everything.
  if (arg && given && (value === undefined || value === null)) value = {};
  const plain = unit !== undefined || !isRecord(value) || typeOf(value) !== undefined;
  if (arg && (plain || !Object.values(value).every((item) => isRecord(item) && Object.hasOwn(item, "value"))))
    [value, unit] = [{ [arg]: { value, ...(unit === undefined ? {} : { unit }) } }, undefined];
  if (unit === undefined && isRecord(value) && [stateFrom, given, onFrom, form.drop, form.only, form.rename].some(Boolean)) {
    for (const [name, allowed] of Object.entries(only))
      if (Object.hasOwn(value, name) && !allowed.includes(value[name]?.value)) return fact;
    // A state or part that is not known would otherwise read as the usual one.
    const named = (argument) => {
      const names = [value[argument]?.value].flat();
      if (!names.length || !names.every((name) => typeof name === "string" && name)) return;
      return names.filter((name) => !["normal", "default", "automatic", "any"].includes(name)).join("+");
    };
    if (stateFrom) {
      const name = named(stateFrom);
      if (name === undefined) return fact;
      state = joined(state, name);
    }
    if (onFrom) {
      const name = named(onFrom);
      if (name === undefined) return fact;
      inner = name;
    }
    const read = [stateFrom, onFrom, ...drop, ...Object.keys(only)];
    const members = Object.entries(value).filter(([name]) => !read.includes(name));
    value = Object.fromEntries(members.map(([name, item]) => [rename[name] ?? name, item]));
    for (const [name, item] of Object.entries(given ?? {})) value[name] ??= { value: item };
  }
  if (take) {
    // Another argument would be lost in silence, so the fact stays as it is.
    if (!isRecord(value) || !isRecord(value[take]) || Object.keys(value).some((name) => name !== take)) return fact;
    ({ value, unit } = value[take]);
  }
  return { ...fact, value, unit, state, inner };
}

// Replaces each bundle fact by one fact per member, in the value's own order. A `null`
// member is not set. The member facts keep the bundle's source.
export function expandBundles(facts) {
  const expand = (fact, depth) => {
    const input = familyInput(fact.platform + "/" + fact.path);
    const alias = aliases.get(input);
    const bundle = bundles.get(input);
    const own = entryParts.get(alias?.as ?? input);
    const target = adapted(fact, (alias ?? bundle)?.value);
    target.on =
      alias?.part === undefined
        ? joined(joined(fact.on, alias?.on ?? bundle?.on), own)
        : joined(fact.on, alias.part);
    // The part an argument names lies in the part that the input as a whole reaches.
    target.on = joined(target.on, target.inner);
    delete target.inner;
    target.state = joined(target.state, alias?.state ?? bundle?.state);
    for (const key of ["on", "state", "unit"]) if (target[key] === undefined) delete target[key];
    if (!bundle) return [target];
    const members = target.value;
    // A malformed or too deep bundle stays one fact, which the converter reports.
    if (!isRecord(members) || depth > 8 || target.unit !== undefined) return [target];
    const type = bundle.type.slice(bundle.type.indexOf("/") + 1);
    if (bundle.style) target.styled = true;
    return Object.entries(members)
      .filter(([, member]) => member?.value !== null)
      .flatMap(([name, member]) =>
        expand({ ...target, path: type + "." + name, value: member?.value, unit: member?.unit }, depth + 1),
      );
  };
  return facts.flatMap((fact) => expand({ ...fact }, 0));
}
