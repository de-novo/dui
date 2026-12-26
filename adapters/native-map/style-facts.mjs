// Convert one element's resolved SDK facts. The caller owns element identity,
// modifier order, resource resolution and source locations. Never evaluate text.
import { chosen, optional, argumentsOf, argumentOf, decision } from "./style-bindings.mjs";
import { resolve } from "./style-resolution.mjs";
import { call, rustValue } from "./rust.mts";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { shapeDeclaration, outlineGap, SHAPE_KINDS, inputGroups, definingInput } from "./inputs.mts";
import { groups as drawingGroups } from "./drawing.mts";
import { RELATIVE_GROUPS } from "./relative-layout.mjs";
import { ANDROID_GROUPS, ANDROID_KINDS, convertAndroid, modelGap, NOTHING } from "./android-kinds.mjs";
import { convertView, VIEW_KINDS } from "./android-views.mjs";

// The native register checks definitions, aliases, bundles and reasons.
// Keep raw declarations here for the SDK argument and shape readers.
const rules = new Map(registry.entries.map((entry) => [entry.input, entry]));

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

export function axisGradient(value, coordinates, { isMask = false } = {}) {
  return rustValue(isMask ? "alphaGradient" : "axisGradient", value, undefined, undefined, { coordinates });
}

// Keep callback-driven platform readers lazy. Never serialize an opaque
// SDK argument before a reader has requested its concrete value.
function convertValue(kind, value, unit, options, selection) {
  const { direction, swapSides = true, yAxis } = options;
  const binding = { ...selection, direction, swapSides: !!swapSides, yAxis };
  if (SHAPE_KINDS.has(kind)) return shapeDeclaration(kind, value, unit, options, binding);
  if (kind === "owner") return declaration("write", { ...binding, owner: options.owner }) ?? undefined;
  if (["composeShadow", "flutterShadows", "cssShadows", "attributedShadow"].includes(kind))
    return declaration("write", { ...binding, value, unit }, shadowField) ?? undefined;
  const android = ANDROID_KINDS.has(kind);
  const view = VIEW_KINDS.has(kind);
  // Android readers still need observed siblings, owner and direction.
  // Try exact registry constants first, then request only the needed facts.
  if (options.values || !(android || view)) {
    const invalid = kind === "dashes" && typeof value === "number" && !Number.isFinite(value);
    const answer = declaration("write", { ...binding, value, unit, invalid, constantsOnly: android || view || undefined });
    if (answer?.skip) return NOTHING;
    if (!answer?.delegate) return answer ?? undefined;
  }
  if (android) return convertAndroid(kind, value, unit, options, binding);
  if (view) return convertView(kind, value, unit, options, binding);
  if (Number.isFinite(value)) throw new Error("Unknown conversion " + kind);
}

function sideOf({ property, mirrored }, { direction, swapSides = true }) {
  return mirrored ? declaration("mirror", { property, mirrored, direction, swapSides: !!swapSides }) : { property };
}

// Check before resolving the surroundings. A supplied list of fonts can become
// an empty record after selection and still requests the system strut.
export function prepareOptionalRecord(fact) {
  const { platform, path, value, unit, problem } = fact;
  if (problem || unit !== undefined || typeof value !== "object" || Array.isArray(value)) return fact;
  const rule = ruleFor(platform + "/" + path);
  if (!rule?.emptyIsAbsent) return fact;
  const action = optional(rule, value);
  if (action === "drop") return { ...fact, dropped: true };
  return action === "invalid" ? { ...fact, value: undefined } : fact;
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
    const result = convertValue(rule.list.kind, fact.value, fact.unit, rule.list, { input: rule.input, list: true });
    return result && Object.assign([result], { missing: [] });
  }
  const bound = argumentsOf(rule, fact);
  if (!bound) return;
  const results = [];
  const steps = [];
  for (const [index, declared] of rule.writes.entries()) {
    const write = chosen(declared, fact.siblings, fact.parent, rule.input);
    if (write === null) {
      steps.push({ status: "inert" });
      continue;
    }
    if (!write) return;
    const side = sideOf(write, fact);
    const arg = argumentOf(write, bound, fact, side);
    if (arg === null) continue;
    if (!arg) return;
    const { value, unit } = arg;
    const reads = ANDROID_KINDS.has(write.kind) || VIEW_KINDS.has(write.kind);
    const step = decision(write, bound.observed, fact.owner, value, reads);
    if (!step) return;
    if (step.status !== "convert") {
      steps.push({ ...step, property: write.property });
      continue;
    }
    const result = convertValue(write.kind, value, unit, {
      ...write, siblings: fact.siblings, direction: fact.direction, swapSides: fact.swapSides,
      size: fact.size, yAxis: fact.yAxis, owner: fact.owner, container: fact.container, parent: fact.parent,
    }, { input: rule.input, index, choice: write.choice });
    if (result?.style) {
      steps.push({ effective: true, property: result.style.property, precedence: result.precedence, default: result.default });
      if (result.default) result.precedence = -Infinity;
      if (write.component) result.component = write.component;
      results.push(result);
      continue;
    }
    const end = resolve("converted", {
      inert: result === NOTHING, converted: false, unresolved: write.unresolved, partial: !!write.partial,
      listed: !result && !write.unresolved && !!write.partial && Object.hasOwn(write.values ?? {}, String(value)),
    });
    if (!end) return;
    steps.push({ ...end, effective: true, property: end.missing ? write.property : side.property });
  }
  const plan = resolve("compound", { steps, empty: rule.writes.length === 0, noEffect: rule.noEffect, args: bound.observed });
  if (!plan) return;
  for (const [a, b] of plan.ties) if (!same(results[a].style.value, results[b].style.value)) return;
  return Object.assign(plan.kept.map(({ index }) => results[index]), { missing: plan.missing });
}

// Source locations retain their identity even when several placeholders
// share one diagnostic. A missing axis can have its own reason.
function failed(input, from, details) {
  const rows = declaration("rejected", { input, text: from?.text, ...details });
  for (const row of rows) {
    if (row.style) {
      row.style.from = from;
      if (from.text === undefined) row.style.value.text = undefined;
      if (row.default) row.precedence = -Infinity;
      delete row.default;
    } else {
      row.unresolvedStyle = { ...from, ...row.unresolvedStyle };
    }
  }
  return rows;
}

const gapOf = (value, size) => modelGap(value, size) ?? outlineGap(value, size);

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
      return failed(input, from, sided ? { sided: true } : { reason: gapOf(value, size) });
    }
    for (const { component } of results) if (component) consumed?.add(component);
    const output = results.map(({ style, precedence, default: fallback }) => {
      style.from = from;
      return { style, precedence, input, ...(fallback ? { default: true } : {}) };
    });
    if (results.missing.length) output.push(...failed(input, from, { missing: results.missing }));
    return output;
  }
  const result = rule && !rule.part && convertValue(rule.kind, value, unit,
    { ...rule, siblings, direction, swapSides, size, owner, container, parent, yAxis }, { input });
  if (result === NOTHING) return [];
  if (!result) return failed(input, from, { reason: rule ? gapOf(value, size) : undefined });
  result.style.from = from;
  return [{ style: result.style, precedence: result.precedence, input }];
}

function groupedStyle(entries, sourceForGroup) {
  const { kind, input } = entries[0].rule;
  const parts = entries.map(({ fact: { value, unit }, rule, observe }) => {
    // Never serialize a superseded opaque scalar. Only the host can
    // distinguish explicit nil from a non-finite number before JSON.
    const structured = observe === "record" || (!observe && ["color", "offset"].includes(rule.part));
    const item = observe ? { input: rule.input } : { part: rule.part };
    if (structured || typeof value === "number") item.value = value;
    if (unit !== undefined) item.unit = unit;
    if (observe === "named") item.key = String(value);
    if (observe && value === null) item.isNull = true;
    return item;
  });
  const members = entries[0].observe ? { facts: parts } : { entries: parts };
  const plan = declaration("group", { input, kind, ...members }, kind.endsWith("Shadow") ? shadowField : undefined);
  if (!plan) return;
  const from = sourceForGroup ? sourceForGroup(entries.map(({ fact }) => fact.from)) : entries[plan.source].fact.from;
  if (!from || !plan.style) return;
  plan.style.from = from;
  return { style: plan.style, precedence: 0 };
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

// Rust selects references by defining name. Read only the conditions
// reached before the first replacement or rejection.
function contextOf(rule, conditions, facts) {
  for (const { index, refs: indices } of conditions ?? []) {
    const condition = rule.context[index];
    const inputs = [condition.input].flat();
    const refs = indices.map((i) => {
      const other = facts[i];
      const known = convertNativeStyle(other).every((r) => !r.unresolvedStyle);
      const value = other.value;
      return { known, isNull: value === null, value: typeof value === "object" ? undefined : value };
    });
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
  const sources = new Map();
  const observe = (fact) => {
    const input = fact.platform + "/" + fact.path;
    const rule = ruleFor(input);
    const row = { input, absent: fact.value === undefined, problem: !!fact.problem };
    if (rule?.context && (fact.value == null || ["number", "string", "boolean"].includes(typeof fact.value)))
      row.value = fact.value;
    if (rule?.part && !sourceForGroup) {
      const { syntax, text, location: { file, line, column, start, end } } = fact.from;
      const key = JSON.stringify([syntax, text, file, line, column, start, end]);
      if (!sources.has(key)) sources.set(key, sources.size);
      row.source = sources.get(key);
    }
    return row;
  };
  const plan = declaration("sources", {
    facts: facts.map(observe), join: !!sourceForGroup,
    others: others.map((f) => ({ input: f.platform + "/" + f.path, absent: f.value === undefined })),
  });
  const siblings = (input, { own = false } = {}) => {
    const names = [input].flat();
    const match = ([name]) => names.includes(name);
    const local = plan.own.find(match);
    if (local) return facts[local[1]];
    if (!own) return others[plan.inherited.find(match)?.[1]];
  };
  const results = facts.map((fact, index) => {
    const row = plan.rows[index];
    if (row.conflict) return [{ unresolvedStyle: { ...fact.from, reason: row.conflict } }];
    fact = { ...fact, siblings };
    const input = fact.platform + "/" + fact.path;
    const rule = rules.get(row.name);
    if (row.failed) return failed(input, fact.from, { reason: fact.problem });
    const context = contextOf(rule, row.conditions, facts);
    if (context?.reason) return failed(input, fact.from, { context: context.reason });
    if (context) fact = { ...fact, value: context.as };
    if (row.group === undefined) return convertNativeStyle(fact, consumed);
    if (!groups.has(row.group)) groups.set(row.group, []);
    groups.get(row.group).push({ fact, index, rule, ...(row.observe && { observe: row.observe }) });
    return [];
  });
  for (const entries of groups.values()) {
    const [combine, reason] = GROUPS[entries[0].rule.kind];
    const kind = entries[0].rule.kind;
    const native = Object.hasOwn(PROPERTY_GROUPS, kind);
    const from = native && (sourceForGroup?.(entries.map(({ fact }) => fact.from)) ?? entries.at(-1).fact.from);
    const result = native
      ? combine(entries, axisGradient)?.map((style) => {
          const usual = style.usual;
          delete style.usual;
          style.from = from;
          return { style, ...(usual ? { precedence: -Infinity, default: true } : { precedence: 0 }) };
        })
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
  // Displaced writes and group failures have no defining input.
  if (input === undefined) return [];
  return declaration("properties", input).map((row) => {
    const { property, precedence, constant } = row;
    const entry = { property, precedence: row.gap ? Infinity : row.default ? -Infinity : precedence };
    if (Object.hasOwn(row, "constant")) entry.constant = constant;
    return entry;
  });
}
