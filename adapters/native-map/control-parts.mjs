// The style that an application gives a part of a control, such as the thumb of a slider, as the
// `parts` of the control. rules/input/control-parts.v1.json says which parts the inputs of a
// toolkit reach, and which input is stronger; the source model has one name for each part.
import { readFileSync } from "node:fs";
import { hasItems, isOfItems } from "./declared-parts.mjs";
import { expandBundles } from "./native-inputs.mjs";

const { platforms, states: words } = JSON.parse(
  readFileSync(new URL("../../rules/input/control-parts.v1.json", import.meta.url), "utf8"),
);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The states that a person brings about while the screen is on show. The source decides the others. */
const BRIEF = ["hovered", "pressed", "focused"];
const KNOWN = [
  "disabled",
  "checked",
  "mixed",
  "selected",
  "expanded",
  "error",
  "indeterminate",
  "inactive",
  ...BRIEF,
];
/** The strength of an input of the widget itself; that of a theme is 0. */
const OWN = 10;

/** The properties that are the paint of a whole control, and of the part that they reach. */
const PAINTS = ["accentColor", "controlThumbColor", "controlTrackColor"];

/** What else of the model counts as a state that a toolkit names: a control that is on, or partly
 * on, is selected, and Compose calls a checkbox that is partly on indeterminate. */
const ALSO = { selected: ["checked", "mixed"], indeterminate: ["mixed"] };
const has = (states, name) =>
  [name, ...(own(ALSO, name) ?? [])].some((one) => states.includes(one));

/** `selected and !disabled`, `!selected or disabled`. */
const holds = (condition, states) =>
  condition
    .split(" or ")
    .some((all) =>
      all
        .split(" and ")
        .every((name) => (name.startsWith("!") ? !has(states, name.slice(1)) : has(states, name))),
    );

/** Whether a style for some states counts for a control: the brief states that it waits for, `null`
 * when another one does not hold, and `undefined` when no control has such a state. */
export function waitsFor(state, states) {
  const brief = [];
  for (const written of state?.split(/[/+]/) ?? []) {
    const word = own(words, written) ?? written;
    // UIKit's state `normal` holds always, and gives way to a style for a state of its own.
    if (word === "") continue;
    const [isNot, name] = word.startsWith("!") ? [true, word.slice(1)] : [false, word];
    if (!KNOWN.includes(name)) return undefined;
    if (!isNot && BRIEF.includes(name)) brief.push(name);
    else if (has(states, name) === isNot) return null;
  }
  return brief;
}

const classOf = (path) => path.split(".").slice(0, -1).join(".");
/** An input by its class and name, without the library: `Slider.activeColor`. */
const shortOf = (path) => path.split(".").slice(-2).join(".");

const levelOf = ({ weaker = [] }, path, state) =>
  (weaker.some((end) => classOf(path).endsWith(end)) ? 0 : OWN) -
  (own(words, state) === "" ? 1 : 0);

const faded = (value, share) => {
  const alpha = value.value.length > 7 ? parseInt(value.value.slice(7), 16) : 255;
  return {
    ...value,
    value:
      value.value.slice(0, 7) +
      Math.round(alpha * share)
        .toString(16)
        .padStart(2, "0"),
  };
};

/** The declarations as the part takes them: a paint of the whole control is the fill of the part.
 * An input that gives another `property` is a color, and how it is mixed with the ink of the part
 * is no part of that. `without` names a property that something else of the control decides. */
function dressed(style, { property, share, without }) {
  const isColor = ({ value }) => value.kind === "color";
  const kept = style.filter((one) => (!property || isColor(one)) && one.property !== without);
  return kept.map((one) => {
    const named =
      property || PAINTS.includes(one.property)
        ? { ...one, property: property ?? "background" }
        : one;
    return share !== undefined && isColor(named)
      ? { ...named, value: faded(named.value, share) }
      : named;
  });
}

/** `state-layer/0.12`, `leading:icon`. */
function targetOf(written) {
  const [, part, share, only] = /^([a-z-]+)(?:\/([\d.]+))?(?::(icon|text))?$/.exec(written);
  return { part, share: share && Number(share), only };
}

/** What a text style leaves out that takes the place of the one of the look: a text does not keep the
 * size, the weight or the line height of the look then, but has those of a text without a style. */
const TEXTS = Object.fromEntries(
  Object.entries(platforms).map(([platform, { texts = {} }]) => [
    platform,
    new Map(
      Object.values(texts).flatMap(({ style, inputs }) => inputs.map((name) => [name, style])),
    ),
  ]),
);

const textValue = (value) =>
  typeof value === "string" ? { kind: "keyword", value } : { kind: "number", value };
const LENGTHS = ["fontSize", "letterSpacing"];

function wholeText(platform, path, style) {
  const usual = TEXTS[platform]?.get(shortOf(path));
  if (!usual || !style.length) return style;
  const [{ from }] = style;
  const left = Object.entries(usual).filter(
    ([name]) => !style.some(({ property }) => property === name),
  );
  return [
    ...left.map(([property, value]) => ({
      property,
      value: LENGTHS.includes(property) ? { kind: "length", value, unit: "dp" } : textValue(value),
      from,
    })),
    ...style,
  ];
}

const rulesOf = (platform, kind) => own(own(platforms, platform)?.kinds, kind);

/** The numbers of a control that some facts give, such as the height of a track, from which its look
 * places the other parts; and those facts. */
function sizedBy(sizes, states, facts) {
  const numbers = {};
  const read = new Set();
  for (const [name, { number, while: when }] of Object.entries(sizes))
    for (const fact of facts.filter(({ path }) => shortOf(path) === name)) {
      const size = fact.value?.value ?? fact.value;
      if (!Number.isFinite(size)) continue;
      read.add(fact);
      if (!when || holds(when, states)) numbers[number] = size;
    }
  return { numbers, read };
}

/** The facts of a control in groups: those that the table gives to certain parts (`told`), the others
 * (`rest`), which may speak of parts too, by the names of the toolkit, both together (`facts`), and
 * the `numbers` that some give. */
export function splitFacts({ platform, kind, state = [] }, facts) {
  const { inputs = {}, sizes = {} } = rulesOf(platform, kind) ?? {};
  const { numbers, read } = sizedBy(sizes, state, facts);
  const others = facts.filter((fact) => !read.has(fact));
  const told = others.filter(({ path }) => own(inputs, shortOf(path)));
  return { facts: others, told, rest: others.filter((fact) => !told.includes(fact)), numbers };
}

/** What the facts of a control say of its parts: `parts` for the model, and `open`, what the model
 * has no name for. `undefined` where the table has no such control. `isIcon` says whether what
 * stands in a slot is an icon. Parts of the items of the control, such as the label of a tab, are
 * left out: `dressItems` gives them, for the states of each item. */
export function controlParts(control, convert) {
  const rules = rulesOf(control.platform, control.kind);
  return rules && readParts(control, rules, (part) => !rules.items?.parts.includes(part), convert);
}

/** Gives the controls inside what the facts of the control say of its items, before what each
 * says itself. */
export function dressItems({ platform, kind, states = [], numbers, facts }, children, convert) {
  const rules = rulesOf(platform, kind);
  if (!rules?.items) return;
  const around = states.filter((state) => state === "disabled");
  for (const { control } of children) {
    if (control?.kind !== rules.items.kind) continue;
    const { parts } = readParts(
      {
        platform,
        kind,
        variant: control.variant,
        states: [...around, ...(control.state ?? [])],
        numbers: { ...numbers, ...control.numbers },
        facts,
      },
      rules,
      (part) => rules.items.parts.includes(part),
      convert,
    );
    if (parts.length) control.parts = [...parts, ...(control.parts ?? [])];
  }
}

/** What a table says under a name: for a state of an item, such as `day (selected)`, or for all. */
function underName(table = {}, name, state) {
  const forState = state && own(table, `${name} (${state})`);
  return forState ? { found: forState, isForState: true } : { found: own(table, name) };
}

function readParts(
  { platform, kind, variant, states = [], numbers = {}, facts, isIcon = () => false },
  rules,
  isWanted,
  convert,
) {
  const inputs = rules.inputs ?? {};
  const now = [
    ...states,
    `variant:${variant}`,
    ...Object.keys(numbers).map((name) => `has:${name}`),
  ];
  // The items of such a control are parts of it, and a state of theirs is none of the control.
  const drawsItems = !rules.items && hasItems(kind);
  const found = [];
  const open = [];
  for (const [index, fact] of facts.entries()) {
    const told = own(inputs, shortOf(fact.path));
    if (!told && !expandBundles([fact]).some(({ on }) => on)) continue;
    const { style = [], unresolvedStyle = [], parts = [] } = convert([fact]);
    const written =
      told && (style.length || unresolvedStyle.length)
        ? [{ state: fact.state, style, unresolvedStyle }, ...parts]
        : parts.filter(({ on }) => told || on);
    for (const one of written) {
      const { found: ruled, isForState } = told
        ? underName(inputs, shortOf(fact.path), one.state)
        : underName(rules.names, one.on, one.state);
      // Such a name stands for the items in that state, so the state of the control does not count.
      const itemState = isForState ? undefined : one.state;
      const usual = levelOf(own(platforms, platform), fact.path, itemState) + (isForState ? 1 : 0);
      const isRules = typeof ruled?.[0] === "object";
      for (const { to, while: when, state = itemState, level = usual, property, without } of isRules
        ? ruled
        : [{ to: ruled }]) {
        const waits = waitsFor(state || undefined, states);
        const parts = to?.map(targetOf);
        if (parts && !parts.some(({ part }) => isWanted(part))) {
          // The items take the style; what of it could not be read is said once, by their control.
          if (one.unresolvedStyle?.length)
            open.push({ on: one.on, unresolvedStyle: one.unresolvedStyle });
          continue;
        }
        const isOpen = !parts || waits === undefined || (state && drawsItems);
        if (
          (waits === null && !(isOpen && isOfItems(kind, one))) ||
          (when && (isForState || !fact.state) && !holds(when, now))
        )
          continue;
        if (isOpen) {
          open.push(one);
          continue;
        }
        if (one.unresolvedStyle?.length)
          open.push({ on: one.on, state: one.state, unresolvedStyle: one.unresolvedStyle });
        for (const { part, share, only } of parts) {
          if (!isWanted(part)) continue;
          if (only && isIcon(part) !== (only === "icon")) continue;
          const whole = wholeText(platform, fact.path, one.style ?? []);
          const said = dressed(whole, { property, share, without });
          if (said.length) found.push({ level, index, part, state: waits, style: said });
        }
      }
    }
  }
  const parts = found
    .sort((a, b) => a.level - b.level || a.index - b.index || a.state.length - b.state.length)
    .map(({ part, state, style }) => ({ part, ...(state.length ? { state } : {}), style }));
  return { parts, open };
}

const composedOf = (platform, type) =>
  own(own(platforms, platform)?.composed, type?.replace(/\.adaptive$/, ""));

/** The facts of a widget that are about the control that it builds into itself, as facts of that
 * control: the color of the thumb of a list row with a switch. */
export function factsOfInner(platform, type, facts = []) {
  const rule = composedOf(platform, type);
  if (!rule) return [];
  return facts.flatMap((fact) => {
    const name = innerName(rule, type, fact);
    return name ? [{ ...fact, path: `${rule.into}.${name}` }] : [];
  });
}

function innerName({ inputs, renamed = {} }, type, { path }) {
  const name = path.split(".").at(-1);
  if (classOf(path) !== type.replace(/\.adaptive$/, "")) return;
  return inputs.includes(name) ? name : own(renamed, name);
}

/** The other facts, which are about the widget itself. */
export function factsOfOuter(platform, type, facts) {
  const rule = composedOf(platform, type);
  return rule ? facts.filter((fact) => !innerName(rule, type, fact)) : facts;
}
