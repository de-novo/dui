// Convert one element's resolved SDK facts. The caller owns element identity,
// modifier order, resource resolution and source locations. Never evaluate text.
import { call, rustValue } from "./rust.mts";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { shadowConflict, convertShape, outlineGap, hasArguments, hasOnly, SHAPE_KINDS, inputGroups, namedCalls, namedValues, definingInput, familyInput, nativeAliases, nativeBundles, nativeGaps } from "./inputs.mts";
import { groups as drawingGroups, composeForeground } from "./drawing.mts";
import { RELATIVE_GROUPS } from "./relative-layout.mjs";
import { ANDROID_GROUPS, ANDROID_KINDS, convertAndroid, modelGap, NOTHING } from "./android-kinds.mjs";
import { convertView, VIEW_KINDS } from "./android-views.mjs";

const rules = new Map();
for (const entry of registry.entries) {
  if (rules.has(entry.input)) throw new Error("Duplicate style binding " + entry.input);
  rules.set(entry.input, entry);
}
// Assessed inputs that stay unconverted, each with the reason from its SDK documentation.
// `affects` names model properties whose converted value the gap makes incomplete.
const unconverted = new Map();
const gapAffects = new Map();
for (const { input, reason, affects } of registry.unconverted ?? []) {
  if (rules.has(input) || unconverted.has(input))
    throw new Error("Duplicate style assessment " + input);
  if (!Object.hasOwn(registry.reasons, reason)) throw new Error("Unknown reason " + reason);
  unconverted.set(input, registry.reasons[reason]);
  if (affects) gapAffects.set(input, affects);
}

for (const [input, { reason, needs }] of nativeGaps) {
  if (rules.has(input) || unconverted.has(input))
    throw new Error("Duplicate style assessment " + input);
  if (!Object.hasOwn(registry.reasons, reason)) throw new Error("Unknown reason " + reason);
  unconverted.set(input, registry.reasons[reason] + (needs ? " (" + needs + ")" : ""));
}
for (const [input, { as }] of nativeAliases) {
  if (rules.has(input) || unconverted.has(input)) throw new Error("Duplicate style binding " + input);
  if (!rules.has(as)) throw new Error("Unknown defining input " + as);
}
for (const input of nativeBundles.keys())
  if (rules.has(input) || unconverted.has(input)) throw new Error("Duplicate style binding " + input);

export const ruleFor = (input) => rules.get(definingInput(input));

// A value the model reads as "known to be set, but not proven", so neither a renderer nor
// a later reader falls back to the property's initial value.
export function unresolvedValue(from, reason) {
  return { kind: "unresolved", text: from.text, reason };
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// Pass observations, never a source object, callback or sibling resolver.
const declaration = (action, value, encode) => call({ reader: { op: "declaration", action }, value }, encode);

// A shadow field explicitly present with no value is still a field. In
// particular CSS currentColor applies only when the color key is absent.
const shadowField = (_, value) => value === undefined || ["function", "symbol", "bigint"].includes(typeof value) ? null : value;

// A registry constant names a keyword, a number or a complete model value.
function constant(meaning) {
  return rustValue("constant", undefined, undefined, undefined, { constant: meaning });
}

export function axisGradient(value, coordinates, { isMask = false } = {}) {
  return rustValue(isMask ? "alphaGradient" : "axisGradient", value, undefined, undefined, { coordinates });
}

function convertValue(kind, value, unit, values, options = {}) {
  if (["composeShadow", "flutterShadows", "cssShadows", "attributedShadow"].includes(kind))
    return declaration("value", { kind, value, unit }, shadowField) ?? undefined;
  if (SHAPE_KINDS.has(kind)) return convertShape(kind, value, unit, options);
  const converted = rustValue(kind, value, unit, values, options);
  if (converted !== false) return converted;
  if (kind === "dashes") return declaration("value", { kind, value, unit, invalid: typeof value === "number" && !Number.isFinite(value) }) ?? undefined;
  if (kind === "composeForeground") return composeForeground(convertAndroid, value, unit);
  if (ANDROID_KINDS.has(kind)) return convertAndroid(kind, value, unit, options);
  if (VIEW_KINDS.has(kind)) return convertView(kind, value, unit, options);
  if (["translate", "scale", "cornerClip", "alignmentPosition", "flutterBlurRadius", "roundedClip"].includes(kind))
    return declaration("value", { kind, value, unit }) ?? undefined;
  if (Number.isFinite(value)) throw new Error("Unknown conversion " + kind);
}

function sideOf({ property, mirrored }, { direction, swapSides = true }) {
  return mirrored ? declaration("mirror", { property, mirrored, direction, swapSides: !!swapSides }) : { property };
}

const MIRRORED_KEYWORDS = { start: "end", end: "start" };

// A write whose property or values another input of the same element chooses: a list extent
// is a width or a height by the scroll direction. `cases` holds the members to add for each
// value of that input, and `null` when the input then draws nothing. A missing or unlisted
// value leaves the write unresolved, unless `missing` names the case of the SDK default and
// `cases.other` holds that of every other value.
function chosen(write, siblings, parent, target) {
  if (!write.by) return write;
  const { input, cases, missing } = write.by;
  // `@parent` is the layout axis of the parent, which the producer states on the fact.
  const sibling = input === "@parent" ? parent && { value: parent } : siblings?.(input);
  const value = sibling === undefined ? missing : String(sibling.value);
  const key = value === undefined || Object.hasOwn(cases, value) ? value : "other";
  if (key === undefined || !Object.hasOwn(cases, key)) return;
  if (!cases[key]) return cases[key];
  const selected = { ...write, ...cases[key], by: undefined };
  // A selector that is itself a component is accounted for only when
  // this exact case contributes a declaration on the same target.
  const gap = nativeGaps.get(input);
  if (gap?.reason === "component" && gap.needs === target &&
      key === sibling?.value && !sibling.problem && sibling.unit === undefined)
    selected.component = sibling;
  return selected;
}

// Every form a write can take, for callers that ask what an input may set.
const forms = (write) =>
  write.by ? Object.values(write.by.cases).filter(Boolean).map((c) => ({ ...write, ...c })) : [write];

// Check before resolving the surroundings. A supplied list of fonts can become
// an empty record after selection and still requests the system strut.
export function prepareOptionalRecord(fact) {
  const { platform, path, value, unit, problem } = fact;
  if (problem || unit !== undefined || typeof value !== "object" || Array.isArray(value)) return fact;
  const rule = ruleFor(platform + "/" + path);
  if (!rule?.emptyIsAbsent) return fact;
  if (value === null) return { ...fact, dropped: true };
  const args = Object.values(value);
  // An undefined argument would disappear during serialization to the SDK reader.
  if (args.includes(undefined)) return { ...fact, value: undefined };
  if (hasArguments(rule.input, value) && args.every((arg) =>
    arg === null || (hasOnly(arg, ["value"]) && arg.value === null))) return { ...fact, dropped: true };
  return fact;
}

function argumentsOf(rule, fact) {
  // An entry without writes reads named arguments when its inert constants are named.
  const whole =
    !rule.accepts &&
    !rule.required &&
    rule.writes.every((write) => write.field === undefined && !write.fields) &&
    (rule.writes.length > 0 || Array.isArray(rule.noEffect ?? []));
  let args;
  if (whole) args = { "": { value: fact.value, unit: fact.unit } };
  else {
    if (rule.emptyIsAbsent && fact.value === undefined) return;
    // A call that needs no argument, such as `wrapContentSize()`.
    args = fact.value ?? (rule.writes.some((write) => write.always || write.bare) ? {} : undefined);
    if (fact.unit !== undefined || !hasArguments(rule.input, args)) return;
    for (const arg of Object.values(args))
      if (!hasOnly(arg, ["value", "unit"]) || !Object.hasOwn(arg, "value")) return;
  }
  // A list in `required` names alternatives, such as the color or the brush of a border.
  for (const names of rule.required ?? [])
    if (![names].flat().some((name) => Object.hasOwn(args, name))) return;
  for (const [name, allowed] of Object.entries(rule.accepts ?? {}))
    if (Object.hasOwn(args, name) && !allowed.includes(args[name].value)) return;
  for (const { field, values, when, as } of rule.substitute ?? []) {
    const limit = args[when.field]?.value;
    if (values.includes(args[field]?.value) && Number.isFinite(limit) && limit >= when.atLeast)
      args = { ...args, [field]: { value: as } };
  }
  return args;
}

// Null skips an omitted argument. Undefined rejects a declaration
// whose required parts or direction cannot be determined.
function argumentOf(write, args, fact, side) {
  let value, unit;
  if (write.fields) {
    const set = (name) => Object.hasOwn(args, name) && args[name].value !== null;
    const roles = Object.entries(write.fields).filter(([, name]) => set(name));
    // A `bare` call, such as `ignoresSafeArea()`, takes every default.
    if (roles.length === 0 && !write.bare) return null;
    // An argument left out takes the default its declaration states.
    const defaults = write.defaults ?? {};
    if (Object.keys(write.fields).some((role) => !set(write.fields[role]) && !Object.hasOwn(defaults, role)))
      return;
    value = { ...defaults, ...Object.fromEntries(roles.map(([role, name]) => [role, args[name]])) };
  } else {
    // An `always` constant holds whatever the arguments are.
    const arg = write.always ? { value: true } : args[write.field ?? ""];
    if (!arg) return null;
    ({ value, unit } = arg);
    // A side that the text direction mirrors: a physical side for a logical property, or a
    // logical side for a physical one. With the element's resolved text direction it names
    // one side. Without it, two equal sides still name both.
    const mirrored = side.changes;
    if (mirrored && fact.direction !== undefined) {
      if (!["ltr", "rtl"].includes(fact.direction)) return;
    } else if (mirrored && write.equalInput) {
      // The other side is an input of its own, such as `paddingRight` for `paddingLeft`.
      const other = fact.siblings?.(write.equalInput, { own: true });
      if (!other || other.value !== value || other.unit !== unit) return;
    } else if (mirrored && !write.equal) return;
    else if (write.equal) {
      const other = args[write.equal];
      if (!other || other.value !== value || other.unit !== unit) return;
    }
  }
  return { value, unit };
}

// One input that writes several properties: a call with named arguments, a value
// object such as an inset or a text style, or one constant with several meanings.
// The fact supplies every bound argument as `{value, unit}` under its documented name.
// Arguments left at an SDK default must be supplied too. A missing name writes nothing.
// `required` arguments must be present. `needs` lets a write apply only when other
// arguments hold accepted constants (`true` accepts any non-null value). `substitute`
// replaces a constant that the SDK documents to act as another under a condition.
// An `owner` write takes a constant that depends on the element that owns the input;
// an owner the write does not list leaves that property unresolved.
function convertCompound(rule, fact) {
  // Some inputs take one value object or a list of them, which has its own model value.
  if (rule.list && Array.isArray(fact.value)) {
    const value = convertValue(rule.list.kind, fact.value, fact.unit, undefined, rule.list);
    return value && Object.assign([{ property: rule.list.property, value, precedence: 0 }], { missing: [] });
  }
  const args = argumentsOf(rule, fact);
  if (!args) return;
  const results = [];
  const missing = [];
  // Whether some argument asked for a visible effect, so writing nothing would lose it.
  let effective = rule.writes.length === 0;
  // A value that the SDK documents to change nothing in this combination.
  let inert = false;
  for (const declared of rule.writes) {
    const write = chosen(declared, fact.siblings, fact.parent, rule.input);
    if (write === null) {
      inert = true;
      continue;
    }
    if (!write) return;
    // `owner` names the only ones that do this with the value, such as a text system.
    if (write.when?.owner && !write.when.owner.includes(fact.owner)) continue;
    if (write.when) {
      const set = args[write.when.field]?.value;
      const members = Array.isArray(set) ? set : [set];
      if (!members.some((m) => write.when.any.includes(m))) continue;
    }
    const side = sideOf(write, fact);
    const arg = argumentOf(write, args, fact, side);
    if (arg === null) continue;
    if (!arg) return;
    const { value, unit } = arg;
    if (write.skip?.includes(value)) {
      inert = true;
      continue;
    }
    const reads = ANDROID_KINDS.has(write.kind) || VIEW_KINDS.has(write.kind);
    if (value === null && !reads && !(write.values && Object.hasOwn(write.values, "null"))) {
      if (write.unset) continue;
      // `null` asks for the platform's own value, which the SDK does not state.
      if (write.automatic) {
        missing.push({ property: write.property, reason: write.automatic });
        continue;
      }
      return;
    }
    effective = true;
    for (const [name, allowed] of Object.entries(write.needs ?? {})) {
      const given = args[name]?.value;
      if (given === undefined || given === null) return;
      if (allowed !== true && !allowed.includes(given)) return;
    }
    if (write.kind === "owner") {
      if (!Object.hasOwn(write.owners, fact.owner ?? "")) {
        missing.push({
          property: write.property,
          reason: "Its SDK default depends on the owning view class, which the registry does not list for this owner",
        });
        continue;
      }
    }
    const converted =
      write.kind === "owner"
        ? constant(write.owners[fact.owner])
        : convertValue(write.kind, value, unit, write.values, {
            ...write,
            siblings: fact.siblings,
            direction: fact.direction,
            size: fact.size,
            yAxis: fact.yAxis,
            owner: fact.owner,
            container: fact.container,
            parent: fact.parent,
          });
    // The value is known and leaves this property as it is.
    if (converted === NOTHING) {
      inert = true;
      continue;
    }
    // Physical alignment names a logical edge only with the text direction. The middle is
    // the same in both.
    if (write.mirroredValues && converted && Object.hasOwn(MIRRORED_KEYWORDS, converted.value)) {
      if (!["ltr", "rtl"].includes(fact.direction)) return;
      if (fact.direction === "rtl") converted.value = MIRRORED_KEYWORDS[converted.value];
    }
    if (!converted) {
      // A write can be unknown independently of the other arguments.
      if (write.unresolved) {
        missing.push({ property: write.property, reason: write.unresolved });
        continue;
      }
      // A partial write: it has no meaning for the given constant, and another one may.
      if (write.partial && !Object.hasOwn(write.values ?? {}, String(value))) continue;
      return;
    }
    // A platform default that any explicit setting of the property replaces.
    const precedence = write.default ? -Infinity : (write.precedence ?? 0);
    const result = { property: side.property, value: converted, precedence };
    if (write.component) result.component = write.component;
    if (write.default) result.default = true;
    results.push(result);
  }
  if (results.length === 0 && effective) {
    // Constants the SDK documents as drawing nothing, such as a rectangular box shape.
    const noEffect = Array.isArray(rule.noEffect) ? { "": rule.noEffect } : (rule.noEffect ?? {});
    inert ||= Object.entries(noEffect).some(
      ([name, values]) => Object.hasOwn(args, name) && values.includes(args[name].value),
    );
    if (!inert && missing.length === 0) return;
  }
  const winners = winningWrites(results);
  if (winners) winners.missing = missing;
  return winners;
}

// Keep converted values and source components intact. Only tied ranks
// need the host's equality check on the serialized model values.
function winningWrites(results) {
  if (results.length < 2) return results;
  const entries = results.map(({ property, precedence, default: fallback }) => ({ property, precedence, default: fallback }));
  const { kept, ties } = declaration("winners", entries);
  for (const [a, b] of ties) if (!same(results[a].value, results[b].value)) return;
  return kept.map(({ index }) => results[index]);
}

const DIRECTION_REASON = "It names a physical side, and the facts do not include the text direction";

// A failed fact. With `keepUnresolved` the entry's properties also get the unresolved
// value, because their absence would read as a default the SDK does not use here, such
// as a transform pivot at the centre.
function failed(rule, input, from, reason) {
  const results = [{ unresolvedStyle: { ...from, reason }, input }];
  if (rule?.keepUnresolved)
    for (const { property, precedence } of inputWrites(input))
      if (!results.some((r) => r.style?.property === property))
        results.push({
          style: { property, value: unresolvedValue(from, reason), from },
          precedence,
          input,
          placeholder: true,
        });
  return results;
}

const gapOf = (value, size) => modelGap(value, size) ?? outlineGap(value, size) ?? "Unresolved native style value or unit";

// `siblings` reads another resolved input of the same element by its defining name.
export function convertNativeStyle({ platform, path, value, unit, from, owner, container, direction, size, parent, swapSides, yAxis, siblings }, consumed) {
  const input = platform + "/" + path;
  // UIKit coordinates grow downwards. A macOS fact says so when its superview is flipped.
  yAxis = platform === "iOS" ? "down" : yAxis;
  const rule = ruleFor(input);
  if (rule?.writes) {
    const given = { value, unit, owner, container, direction, size, parent, swapSides, yAxis, siblings };
    const results = convertCompound(rule, given);
    if (!results) {
      const sided = direction === undefined && convertCompound(rule, { ...given, direction: "ltr" });
      return failed(rule, input, from, sided ? DIRECTION_REASON : gapOf(value, size));
    }
    for (const { component } of results) if (component) consumed?.add(component);
    const output = results.map(({ property, value, precedence, default: fallback }) => ({
      style: { property, value, from },
      precedence,
      input,
      ...(fallback ? { default: true } : {}),
    }));
    if (results.missing.length) {
      for (const { property, reason } of results.missing)
        output.push({
          style: { property, value: unresolvedValue(from, reason), from },
          precedence: 0,
          input,
          placeholder: true,
        });
      // Both axes can be unknown for different reasons on the same fact.
      const reason = [...new Set(results.missing.map((item) => item.reason))].join(". ");
      output.push({ unresolvedStyle: { ...from, reason }, input, properties: results.missing.map((item) => item.property) });
    }
    return output;
  }
  const converted =
    rule && !rule.part && convertValue(rule.kind, value, unit, rule.values, { ...rule, siblings, direction, size, owner, container, parent, yAxis });
  if (converted === NOTHING) return [];
  if (!converted) {
    const reason = !rule
      ? unconverted.has(familyInput(input))
        ? "Not converted: " + unconverted.get(familyInput(input))
        : namedValues.has(input) || namedCalls.has(input)
          ? "A named value sets nothing by itself; another input reads it"
          : "Unmapped native style input"
      : gapOf(value, size);
    return failed(rule, input, from, reason);
  }
  return [
    { style: { property: rule.property, value: converted, from }, precedence: rule.precedence ?? 0, input },
  ];
}

function groupedStyle(entries, sourceForGroup) {
  const { kind, property } = entries[0].rule;
  const parts = entries.map(({ fact: { value, unit }, rule: { part, values } }) => {
    // A superseded scalar can be an opaque SDK object. Do not serialize it.
    const structured = part === "*" || part === "color" || part === "offset";
    const observed = structured || typeof value === "number" ? value : undefined;
    const item = { part, value: observed, ...(unit === undefined ? {} : { unit }) };
    if (part === "color" && value === null) item.clear = true;
    if (values) Object.assign(item, { values, key: String(value) });
    return item;
  });
  const plan = declaration("group", { kind, entries: parts }, kind.endsWith("Shadow") ? shadowField : undefined);
  if (!plan) return;
  const from = sourceForGroup ? sourceForGroup(entries.map(({ fact }) => fact.from)) : entries[plan.source].fact.from;
  if (from && plan.value) return { style: { property, from, value: plan.value }, precedence: 0 };
}

// Groups whose parts are separate properties and whose combiner returns the styles alone.
const PROPERTY_GROUPS = { ...inputGroups, ...ANDROID_GROUPS, ...RELATIVE_GROUPS, ...drawingGroups((...args) => convertAndroid(...args)) };
const GROUPS = {
  fontAxisSet: [groupedStyle, "A font variation axis is invalid"],
  androidShadow: [groupedStyle, "Incomplete, ambiguous or invalid native text shadow"],
  reactNativeShadow: [groupedStyle, "Incomplete, ambiguous or invalid native text shadow"],
  labelShadow: [groupedStyle, "Incomplete, ambiguous or invalid native text shadow"],
  viewTransform: [
    groupedStyle,
    "Native transform parts are invalid or compose in an undocumented order",
  ],
  opacityProduct: [groupedStyle, "A native opacity factor is invalid"],
  ...PROPERTY_GROUPS,
};
// Groups of independent properties of one view, as opposed to the fields of one declaration.
const VIEW_GROUPS = new Set(["viewTransform", "opacityProduct", "fontAxisSet", ...Object.keys(PROPERTY_GROUPS)]);

// Element context: whether another fact of the same element changes what this fact means.
// The condition reads the last fact of the named input. `missing` holds when that input is
// absent or unresolved; `any` and `atLeast` test its value, and an unresolved value leaves
// this fact unresolved. A holding condition either substitutes the constant `as`, which
// the SDK documents to act in its place, or leaves the fact unresolved with its reason.
// `scope: "parent"` names a fact of the parent, which one element's facts never show.
function contextOf(rule, fact, facts) {
  for (const condition of rule.context ?? []) {
    if (condition.values && !condition.values.includes(fact.value)) continue;
    const inputs = [condition.input].flat();
    const refs = [];
    if (condition.scope !== "parent") {
      for (const input of inputs) {
        const other = facts.findLast((f) => definingInput(f.platform + "/" + f.path) === input);
        if (!other) continue;
        const known = convertNativeStyle(other).every((r) => !r.unresolvedStyle);
        const value = other.value;
        refs.push({ known, isNull: value === null, value: typeof value === "object" ? undefined : value });
      }
    }
    const decision = declaration("context", { condition, inputs, refs });
    if (decision) return decision.substitute ? { as: condition.as } : decision;
  }
}

// Results keep their registry precedence and input for callers whose source order
// carries no meaning, such as XML attributes.
// `others` holds the facts of the elements and states this part lies in, which a `by` write may read.
export function convertNativeStyles(facts, sourceForGroup, others = []) {
  const groups = new Map();
  const consumed = new Set();
  const siblings = (input, { own = false } = {}) => {
    const inputs = [input].flat();
    const named = (f) => {
      const name = definingInput(f.platform + "/" + f.path);
      // A missing value must reach the reader when only explicit null resets it.
      return inputs.includes(name) && (f.value !== undefined || rules.get(name)?.nullResets);
    };
    return facts.findLast(named) ?? (own ? undefined : others.findLast(named));
  };
  const shadows = facts.filter((f) => {
    const rule = ruleFor(f.platform + "/" + f.path);
    return rule?.kind === "layerShadow" || rule?.property === "shadowOutline";
  });
  const conflict = shadows.length > 1 && shadowConflict(shadows.map((f) => f.path));
  const results = facts.map((fact, index) => {
    if (conflict && shadows.includes(fact)) return [{ unresolvedStyle: { ...fact.from, reason: conflict } }];
    fact = { ...fact, siblings };
    const input = fact.platform + "/" + fact.path;
    const rule = ruleFor(input);
    // Some groups default absent members. Let the reader see failed assignments too.
    if (fact.problem && !rule?.groupUnresolved) return failed(rule, input, fact.from, fact.problem);
    const context = rule && contextOf(rule, fact, facts);
    if (context?.reason) return failed(rule, input, fact.from, "Not converted here: " + context.reason);
    if (context) fact = { ...fact, value: context.as };
    if (!rule?.part) return convertNativeStyle(fact, consumed);
    // Combine resolved parts only within one declaration. A syntax adapter
    // that holds the source bytes can join attribute spans for one element.
    const {
      syntax,
      text,
      location: { file, line, column, start, end },
    } = fact.from;
    const key =
      sourceForGroup || VIEW_GROUPS.has(rule.kind)
        ? rule.kind
      : JSON.stringify([rule.kind, syntax, text, file, line, column, start, end]);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push({ fact, index, rule });
    return [];
  });
  for (const entries of groups.values()) {
    const [combine, reason] = GROUPS[entries[0].rule.kind];
    const kind = entries[0].rule.kind;
    const native = Object.hasOwn(PROPERTY_GROUPS, kind);
    const from = native && (sourceForGroup?.(entries.map(({ fact }) => fact.from)) ?? entries.at(-1).fact.from);
    const result = native
      ? combine(entries, axisGradient)?.map(({ usual, ...style }) => ({ style: { ...style, from }, ...(usual ? { precedence: -Infinity, default: true } : { precedence: 0 }) }))
      : combine(entries, sourceForGroup);
    if (result) {
      results[entries.at(-1).index] = [result].flat().map((item) => ({ input: kind, ...item }));
    } else {
      for (const { fact, index } of entries) {
        results[index] = [{ unresolvedStyle: { ...fact.from, reason: fact.problem ?? reason } }];
      }
    }
  }
  // Each result keeps the position of the fact that produced it.
  return results.flatMap((list, index) =>
    consumed.has(facts[index]) ? [] : list.map((result) => ({ ...result, index })),
  );
}

// The properties an input can write, with the precedence its SDK documents. A constant
// write also names its constant, which does not depend on the fact's value. An assessed
// gap lists the properties it makes incomplete, ranked above every write.
export function inputWrites(input) {
  const rule = ruleFor(input);
  if (!rule) return (gapAffects.get(familyInput(input)) ?? []).map((property) => ({ property, precedence: Infinity }));
  const writes = (rule.writes ?? [rule]).concat(rule.list ?? []).flatMap(forms);
  const entries = writes.map(({ property, precedence, mirrored, default: fallback }) => ({ property, precedence, both: !!mirrored, default: fallback }));
  const { kept } = declaration("inventory", entries);
  return kept.map(({ index, property }) => {
    const write = writes[index];
    const entry = { property, precedence: write.default ? -Infinity : (write.precedence ?? 0) };
    if (write.kind === "constant") entry.constant = constant(write.constant);
    return entry;
  });
}
