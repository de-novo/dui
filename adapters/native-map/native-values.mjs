// Named values of an SDK: constants, enum cases and the functions that build a value.
//
// A resolved fact may name such a value instead of spelling it out:
//
//   { api: "UIKit.UIColor.systemBlue" }
//   { api: "UIKit.UIColor.init(white:alpha:)", args: { white: { value: 0.5 }, alpha: { value: 1 } } }
//
// Argument names are the parameter names of the declaration; `self` is the receiver of a
// method. `rules/input/native-values/*.v1.json` states what each name means. A value that
// depends on the appearance, text size or accent color needs the fact's `environment`:
// `{colorScheme, contrast, level, contentSize, accentColor}`. Without it the value stays
// unresolved and names what is missing.
import apple from "../../rules/input/native-values/apple.v1.json" with { type: "json" };
import measured from "../../rules/input/native-values/apple-measured.v1.json" with { type: "json" };
import { throughFamilies, hasOnly, isColor, problem, problemOf, typed, typeOf, textTab, systemMetrics } from "./inputs.mts";
import { FONT_RECIPES } from "./apple-fonts.mjs";
import { PREPARED_RECIPES } from "./prepared-values.mjs";
import { call } from "./rust.mts";
import { meshLayers, meshPoints } from "./drawing.mts";

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const finite = (arg) => (arg && arg.unit === undefined && Number.isFinite(arg.value) ? arg.value : undefined);
const dp = (value) => ({ value, unit: "dp" });

// The host supplies the type tags attached to resolved objects and retains
// their identity when the constructor selects an existing argument.
function appearance({ colorScheme, contrast, level, accentColor }) {
  return { colorScheme, contrast, level, accentColor };
}

function variantOf(variants, environment, follows) {
  const result = call({ recipe: "variant", value: { variants, follows, environment: appearance(environment) } });
  if (!result) return problem("Unresolved color variant");
  return result.reason ? problem(result.reason) : typed(result.kind, result.value);
}

function construct(recipe, args, { platform, environment, written, labels, shares }) {
  const types = Object.fromEntries(Object.entries(args).map(([name, arg]) => [name, typeOf(arg.value)]));
  const stopTypes = Array.isArray(args.stops?.value) ? args.stops.value.map(typeOf) : undefined;
  const receiver = written.self?.value?.api;
  const value = { args, types, stopTypes, receiver, labels, shares, environment: appearance(environment) };
  const result = call({ recipe, value });
  if (!result) return;
  if (result.reason) return problem(result.reason);
  if (result.parameter) return args[result.parameter];
  if (result.api) return resolveArg({ value: { api: result.api } }, platform, environment, 0);
  // Reuse the input colors, including their tags in the host's WeakMap.
  if (result.source === "gradient") result.value.colors = args.gradient.value.colors;
  if (result.source === "colors") result.value.colors = args.colors.value;
  if (result.source === "stops") result.value.colors = args.stops.value.map((stop) => stop.color.value);
  return typed(result.kind, result.value);
}

const constructors = [
  "rgb", "gray", "hsb", "timesAlpha", "withAlpha", "prominence", "mix", "byAppearance",
  "gradientColors", "gradientStops", "ownGradient", "linearGradient", "radialGradient", "ellipticalGradient", "angularGradient",
  "angle", "rect", "affine", "affineTranslate", "affineRotate", "affineScale", "affineConcat", "affineInvert",
  "matrix", "matrixTranslate", "matrixScale", "matrixRotate", "matrixConcat", "matrixInvert", "matrixProjection", "matrixFrom",
];

// --- Recipes ---

const own = (args) => args.self;
const RECIPES = {
  // An argument that already is the value, such as `UIColor(cgColor:)`.
  same: ({ value }) => value && { ...value },
  ...Object.fromEntries(constructors.map((name) => [name, (args, context) => construct(name, args, context)])),
  // The arguments themselves, under the names of the type's members.
  record: (args, { type }) => typed(type, args),
  textTab,
  ...PREPARED_RECIPES,
  ...FONT_RECIPES,
  // A record whose members all take one argument.
  uniform: ({ value }, { type, members }) =>
    value && typed(type, Object.fromEntries(members.map((name) => [name, value]))),
  // A call that hands on the one value it takes.
  passed: ({ value }) => value,
  // `ButtonShape`: the border shape the buttons around it take, and a capsule where none is set
  // (measured with ImageRenderer, macOS 26.5). `buttonBorderShape` is a shape or null.
  buttonBorder: (_, { platform, environment }) => {
    const { buttonBorderShape: set } = environment;
    if (set === undefined) return problem("The shape depends on the environment: buttonBorderShape");
    return resolveArg({ value: set ?? { api: "SwiftUICore.Shape.capsule" } }, platform, {}, 0);
  },
  glassTint: (args) => {
    const base = own(args)?.value;
    return typeOf(base) === "glass" && args.color ? typed("glass", { ...base, tint: args.color }) : undefined;
  },
  gridFlexible: (flexible) => typed("gridSize", { flexible }),
  // The points are shares of the box, row by row.
  meshGradient: ({ width, height, points, bezierPoints, locations, colors, resolvedColors, background, smoothsColors, colorSpace }) => {
    const value = {
      width: finite(width),
      height: finite(height),
      points: meshPoints({ points: points?.value, bezierPoints: bezierPoints?.value, locations: locations?.value }),
      colors: (colors ?? resolvedColors)?.value,
      background: background?.value ?? [0, 0, 0, 0],
      smoothsColors: smoothsColors?.value !== false,
      colorSpace: colorSpace?.value ?? "device",
    };
    const sizes = [value.width, value.height].every((n) => Number.isInteger(n) && n >= 2 && n <= 65);
    if (!sizes || ![value.points, value.colors].every(Array.isArray)) return;
    if (!value.points.every(({ x, y }) => [x, y].every(Number.isFinite))) return;
    if (![...value.colors, value.background].every(isColor)) return;
    if (!["device", "perceptual"].includes(value.colorSpace)) return;
    return typeof meshLayers(value) === "string" ? undefined : typed("meshGradient", value);
  },
  imagePaint: ({ image, _: plain, sourceRect, scale }) =>
    typed("imagePaint", {
      image: (image ?? plain)?.value,
      part: sourceRect ? sourceRect.value : { x: 0, y: 0, width: 1, height: 1 },
      scale: scale ? finite(scale) : 1,
    }),
};

// --- The tables ---

const entries = new Map();
function define(input, entry) {
  if (entries.has(input)) throw new Error("Duplicate native value " + input);
  entries.set(input, entry);
}
for (const group of apple.platforms)
  for (const platform of group.platforms) {
    const at = (path) => platform + "/" + path;
    for (const { type, names } of group.cases ?? [])
      for (const name of names) define(at(type + "." + name), { constant: name });
    for (const { inputs, values, unit, type } of group.constants ?? []) {
      for (const [path, value] of Object.entries(values ?? {})) define(at(path), { constant: value, unit, type });
      for (const path of inputs ?? []) define(at(path), { constant: null, unit, type });
    }
    for (const { make, inputs, args, given, each, ...options } of group.makers ?? []) {
      if (!Object.hasOwn(RECIPES, make)) throw new Error("Unknown value recipe " + make);
      for (const path of inputs ?? []) define(at(path), { make, args, given, options });
      // Names that differ only in what they give the recipe.
      for (const [path, own] of Object.entries(each ?? {})) define(at(path), { make, args, given: { ...given, ...own }, options });
    }
    // Other names of the same value.
    for (const [path, of] of Object.entries(group.same ?? {})) define(at(path), { same: of });
  }
for (const [platform, { colors, accentDependent = [], numbers }] of Object.entries(measured.platforms)) {
  const lists = new Map();
  for (const [path, variants] of Object.entries(colors)) {
    const entry = { variants, follows: accentDependent.includes(path) };
    const index = /^(.*)\[(\d+)\]$/.exec(path);
    if (!index) define(platform + "/" + path, entry);
    else lists.set(index[1], [...(lists.get(index[1]) ?? []), entry]);
  }
  for (const [path, list] of lists) define(platform + "/" + path, { list });
  for (const [path, value] of Object.entries(numbers))
    if (value < 1e6 && value > 1e-6) define(platform + "/" + path, { constant: value, unit: "dp" });
}

export const nativeValues = entries;

function resolveNode({ api, args = {} }, platform, environment, depth) {
  const entry = entries.get(throughFamilies(platform + "/" + api, (name) => entries.has(name)));
  if (entry?.same) return resolveNode({ api: entry.same, args }, platform, environment, depth + 1);
  if (!entry) return problem("Unknown SDK value " + api);
  if (entry.variants) return variantOf(entry.variants, environment, entry.follows);
  if (entry.list) {
    const items = entry.list.map(({ variants, follows }) => variantOf(variants, environment, follows));
    return items.find(({ value }) => problemOf(value)) ?? { value: items.map(({ value }) => value) };
  }
  if (!entry.make) {
    const value = structuredClone(entry.constant);
    return entry.type ? typed(entry.type, resolveIn(value, platform, environment, depth + 1), entry.unit) : { value, unit: entry.unit };
  }
  if (!isRecord(args)) return problem("Unreadable arguments of " + api);
  const given = Object.create(null);
  for (const [name, arg] of Object.entries(args)) {
    if (!hasOnly(arg, ["value", "unit"]) || !Object.hasOwn(arg, "value")) return problem("Unreadable arguments of " + api);
    const resolved = resolveArg(arg, platform, environment, depth + 1);
    const reason = problemOf(resolved.value);
    if (reason) return problem(reason);
    given[name] = resolved;
  }
  // The recipe's parameter names, where the declaration uses others.
  const named = { ...given };
  for (const [parameter, name] of Object.entries(entry.args ?? {})) {
    delete named[name];
    if (given[name] !== undefined) named[parameter] = given[name];
  }
  for (const [parameter, value] of Object.entries(entry.given ?? {}))
    named[parameter] ??= isRecord(value) && Object.hasOwn(value, "value") ? { ...value } : { value };
  // A literal number that stands for a length.
  for (const parameter of entry.options.points ?? [])
    if (finite(named[parameter]) !== undefined) named[parameter] = dp(named[parameter].value);
  return RECIPES[entry.make](named, { ...entry.options, written: args, platform, environment }) ?? problem("Unresolved arguments of " + api);
}

function resolveArg(arg, platform, environment, depth) {
  if (isRecord(arg.value) && typeof arg.value.api === "string" && arg.unit === undefined) {
    if (depth > 16 || !hasOnly(arg.value, ["api", "args"])) return problem("Unreadable SDK value");
    return resolveNode(arg.value, platform, environment, depth);
  }
  return { ...arg, value: resolveIn(arg.value, platform, environment, depth) };
}

function resolveIn(value, platform, environment, depth) {
  if (depth > 16 || value === null || typeof value !== "object") return value;
  if (typeOf(value) !== undefined || problemOf(value) !== undefined) return value;
  const inner = (item) => {
    if (isRecord(item) && typeof item.api === "string" && !Object.hasOwn(item, "value"))
      return resolveArg({ value: item }, platform, environment, depth + 1).value;
    if (isRecord(item) && Object.hasOwn(item, "value") && hasOnly(item, ["value", "unit"]))
      return resolveArg(item, platform, environment, depth + 1);
    return resolveIn(item, platform, environment, depth + 1);
  };
  if (Array.isArray(value)) {
    const items = value.map(inner);
    return items.find((item) => problemOf(item)) ?? items;
  }
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inner(item)]));
}

/** Fills in the arguments a call leaves out, from the defaults of the declaration. */
export function withDeclared(fact, declared) {
  if (!declared || fact.unit !== undefined) return fact;
  const { value } = fact;
  const none = value === undefined || value === null;
  if (!none && (!isRecord(value) || typeOf(value) !== undefined || value.api !== undefined)) return fact;
  const given = Object.keys(value ?? {});
  const left = Object.entries(declared).filter(([name]) => !given.some((key) => key === name || key.startsWith(name + ".")));
  return left.length ? { ...fact, value: { ...value, ...structuredClone(Object.fromEntries(left)) } } : fact;
}

const mentionsApi = (value, depth = 0) =>
  value !== null && typeof value === "object" && depth < 24
    ? typeof value.api === "string" || Object.values(value).some((item) => mentionsApi(item, depth + 1))
    : false;

// Unpaired UTF-16 surrogates and bigint values cannot cross the
// JSON-to-Rust boundary. Report the affected fact so one malformed
// argument cannot abort the entire batch.
function readable(value, depth = 0) {
  if (typeof value === "string") return value.isWellFormed();
  if (typeof value === "bigint") return false;
  if (!value || typeof value !== "object") return true;
  // Leave room for the request envelope and the enclosing fact below
  // serde_json's nesting limit, even for a cyclic argument.
  if (depth > 96) return false;
  return Object.entries(value).every(([key, item]) => key.isWellFormed() && readable(item, depth + 1));
}

function checked(fact) {
  if (readable(fact.value) && readable(fact.environment)) return fact;
  const { environment: _, ...rest } = fact;
  const reason = "Unreadable SDK value";
  return { ...rest, ...problem(reason), problem: reason };
}

export const checkedSdkFact = (fact) => mentionsApi(fact.value) ? checked(fact) : fact;

// Replaces every named value inside the facts of one element. A fact without one is
// returned as it is.
export function resolveValues(facts) {
  return facts.map((fact) => {
    if (!mentionsApi(fact.value)) return fact;
    const input = checked(fact);
    if (input !== fact) return input;
    const { value, unit } = resolveArg({ value: fact.value, unit: fact.unit }, fact.platform, fact.environment ?? {}, 0);
    const next = { ...fact, value };
    if (unit === undefined) delete next.unit;
    else next.unit = unit;
    return next;
  });
}

// A font record names its size `size`, which UIKit calls `pointSize`. Members the entry does
// not read are dropped only when they say nothing beyond the entry's own members.
function fontArguments(record, known) {
  const { boldWeight, size, textStyle: _, ...rest } = record;
  const name = known.has("size") || !known.has("pointSize") ? "size" : "pointSize";
  return {
    ...(size ? { [name]: size } : {}),
    ...rest,
    ...(boldWeight && known.has("boldWeight") ? { boldWeight } : {}),
  };
}

// Fits a resolved value to the arguments an entry reads: a member of a structure becomes
// `insets.top`, and a value whose kind the entry tells apart becomes `style.color`. A lone
// structure passes its members, or itself under the one argument the entry names by kind.
export function fitArguments(fact, known) {
  if (problemOf(fact.value)) return fact;
  // One path for two overloads: a plain length is the call that takes the length.
  if (known?.has("length") && fact.unit !== undefined && fact.path?.endsWith("(_:)"))
    return { ...fact, value: { length: { value: fact.value, unit: fact.unit } }, unit: undefined };
  if (known === undefined || fact.unit !== undefined || !isRecord(fact.value)) {
    const type = typeOf(fact.value);
    if (known && type && fact.unit === undefined) {
      const name = [...known].find((field) => field === type || field.endsWith("." + type));
      if (name) return { ...fact, value: { [name]: { value: fact.value } } };
    }
    return fact;
  }
  // The one argument of a call that the entry reads as its members.
  const [[only, lone] = [], ...more] = Object.entries(fact.value);
  if (!more.length && typeOf(lone?.value) === "font" && ![...known].some((field) => field.split(".")[0] === only))
    return fitArguments({ ...fact, value: lone.value }, known);
  // Pass the runtime and the resolved face together. Named SDK text styles
  // carry a line distance, while a plain font may carry an explicit gap.
  const fitted = (value, textStyle = false) => {
    const system = fact.environment?.system;
    const metrics = system && known.has("ascentOverride") && systemMetrics(fact.platform, system, value, textStyle);
    return { ...fact, value: metrics ? { ...value, ...metrics } : value };
  };
  if (typeOf(fact.value) === "font") return fitted(fontArguments(fact.value, known), !!fact.value.textStyle);
  const flat = {};
  const reads = (name) => [...known].some((field) => field.startsWith(name + "."));
  const add = (name, arg) => {
    // The reason why a value is not known is no member of it, and goes on with the fact.
    if (problemOf(arg?.value)) {
      flat[name] = arg;
      return;
    }
    const type = typeOf(arg?.value) ?? (isColor(arg?.value) ? "color" : undefined);
    if (!known.has(name) && type && known.has(name + "." + type)) flat[name + "." + type] = arg;
    else if ((known.has(name) ? !type && reads(name) : type || reads(name)) && isRecord(arg.value) && Object.values(arg.value).every((v) => isRecord(v) && Object.hasOwn(v, "value")))
      for (const [member, item] of Object.entries(arg.value)) add(name + "." + member, item);
    else {
      // A plain value under a name whose one member the entry reads, such as six numbers.
      const members = known.has(name) || isRecord(arg?.value) ? [] : [...known].filter((field) => field.startsWith(name + "."));
      flat[members.length === 1 ? members[0] : name] = arg;
    }
  };
  const type = typeOf(fact.value);
  const whole = type && [...known].find((field) => field === type || field.endsWith("." + type));
  if (whole || (type && reads(type))) add(whole ?? type, { value: fact.value });
  else for (const [name, arg] of Object.entries(fact.value)) add(name, arg);
  return fitted(flat);
}

// Why a fact could not be resolved, when one of its values says so.
export function factProblem(fact) {
  const own = problemOf(fact.value);
  if (own) return own;
  if (isRecord(fact.value))
    for (const arg of Object.values(fact.value)) {
      const reason = problemOf(arg?.value);
      if (reason) return reason;
    }
}
