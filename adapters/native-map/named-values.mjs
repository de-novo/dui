// Values that an SDK or an app theme defines under a name, and the forms in which a fact may
// hold them. `rules/input/native-values/android.v1.json` records the names and values of the
// Android SDK and the androidx Compose libraries.
//
// A value position of a fact, the fact's own value or one named argument, may hold:
//
// - `{api, alpha?, over?}`: a named value such as `ButtonDefaults.ContentPadding` or the theme
//   color `ColorScheme.primary`. `alpha` replaces the alpha of a color and `over` names the
//   opaque color that it is composited on.
// - `{api, args?}`: a function that returns a value object with the SDK's own defaults, such
//   as `ButtonDefaults.buttonColors`, or a constructor such as `RoundedCornerShape`. The
//   arguments have the parameter names of the declaration.
// - `{selector: [{states, value}]}`: a state list. The first item whose states match wins.
// - `{members}`: a value object, whose members become `name.member` arguments.
//
// In the data file, `use` shows one input that takes the value, with `@` in its place, and
// `sample` stands for a theme value that the SDK's own theme leaves out. Both only serve tests.
//
// A value that the app's theme decides is never guessed. The caller supplies the theme with
// `values`, and `sdkTheme()` returns the theme that the SDK applies when an app sets none.
import { nativeBundles } from "./native-inputs.mjs";
import { inEveryState } from "./state-values.mjs";
import { problem, problemOf } from "./value-types.mjs";
import android from "../../rules/input/native-values/android.v1.json" with { type: "json" };

const values = new Map();
const calls = new Map();
const themes = new Map();
const platforms = new Set(android.platforms.map((group) => group.platform));

for (const group of android.platforms) {
  const at = (path) => group.platform + "/" + path;
  for (const list of group.values)
    for (const [path, node] of Object.entries(list.values)) {
      if (values.has(at(path))) throw new Error("Duplicate named value " + at(path));
      values.set(at(path), { node, theme: !!list.theme, use: list.use, sample: list.sample });
    }
  for (const [path, call] of Object.entries(group.calls)) calls.set(at(path), call);
  for (const [name, theme] of Object.entries(group.themes)) themes.set(at(name), theme);
}

export const namedValues = values;
export const namedCalls = calls;

// The named values of a theme that the SDK documents, such as `light` for Compose.
export function sdkTheme(platform, name) {
  const theme = themes.get(platform + "/" + name);
  if (!theme) throw new Error("Unknown theme " + platform + "/" + name);
  return theme;
}

class Unresolved extends Error {}
const fail = (reason) => {
  throw new Unresolved(reason);
};
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const isColor = (value) =>
  Array.isArray(value) &&
  value.length === 4 &&
  value.every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
const special = (value) =>
  isObject(value) &&
  ["api", "selector", "members", "cases"].some((key) => Object.hasOwn(value, key));

// Source-over of one color on an opaque one, in the unlinear sRGB values that both
// `androidx.compose.ui.graphics.compositeOver` and CSS use.
function composite([r, g, b, a], under) {
  if (under[3] !== 255) fail("The color under a translucent color is not opaque");
  const mix = (top, bottom) => Math.round((top * a + bottom * (255 - a)) / 255);
  return [mix(r, under[0]), mix(g, under[1]), mix(b, under[2]), 255];
}

// One node of a value tree as `{value, unit}` or `{members}`.
function resolve(node, context, depth = 0) {
  if (depth > 16) fail("A named value refers to itself");
  if (node === null) return { value: null };
  if (!isObject(node)) fail("Unresolved native style value or unit");
  // An argument may wrap the special form, as in `{value: {api}}`.
  if (Object.hasOwn(node, "value") && special(node.value) && node.unit === undefined)
    return resolve(node.value, context, depth + 1);
  const next = (inner) => resolve(inner, context, depth + 1);
  if (Object.hasOwn(node, "api")) {
    const input = context.platform + "/" + node.api;
    if (calls.has(input)) return called(node.api, node.args ?? {}, context, depth);
    const known = values.get(input);
    const given = Object.hasOwn(context.values, node.api) ? context.values[node.api] : undefined;
    if (given === undefined && known?.theme)
      fail("The app's theme sets " + node.api + ", and the facts do not include it");
    if (given === undefined && !known) fail("Unknown named value " + node.api);
    let result = next(given ?? known.node);
    if (node.with) {
      const shape = result.value;
      if (!isObject(shape) || !isObject(shape.corners))
        fail("Only a corner shape can replace corners");
      result = { value: { ...shape, corners: { ...shape.corners, ...node.with } } };
    }
    if (node.alpha !== undefined || node.over !== undefined) {
      if (!isColor(result.value)) fail("Only a color takes an alpha");
      let color = result.value;
      if (node.alpha !== undefined) color = [...color.slice(0, 3), Math.round(node.alpha * 255)];
      if (node.over !== undefined) color = composite(color, next(node.over).value);
      return { value: color };
    }
    return result;
  }
  if (Object.hasOwn(node, "cases"))
    fail("The value depends on " + node.by + ", which the call does not name");
  if (Object.hasOwn(node, "members"))
    return {
      members: Object.fromEntries(
        Object.entries(node.members).map(([name, member]) => [
          name,
          member === null || special(member) || special(member.value)
            ? lazy(member, context, depth)
            : member,
        ]),
      ),
    };
  if (Object.hasOwn(node, "selector")) fail("A state list is only valid as a whole value");
  return node;
}

// A member of a value object that cannot be resolved must not hide the other members.
function lazy(member, context, depth) {
  try {
    return resolve(member, context, depth + 1);
  } catch (error) {
    if (!(error instanceof Unresolved)) throw error;
    return problem(error.message);
  }
}

// The value of a constructor. `make` lists the overloads by the arguments they need, and the
// first one whose arguments are all given applies. In its template, `{$: name}` stands for an
// argument and `{$v: name}` for the bare value of one, with `else` for a parameter default.
function constructed(path, { make, ignore = [] }, given, context, depth) {
  const args = {};
  for (const [name, argument] of Object.entries(given)) {
    if (!isObject(argument)) fail("Unresolved argument " + name + " of " + path);
    if (ignore.includes(name)) continue;
    args[name] = plain(argument, context, depth);
  }
  const overload = make.find(({ needs }) => needs.every((name) => Object.hasOwn(args, name)));
  if (!overload) fail(path + " needs other arguments");
  const used = new Set(overload.needs);
  const fill = (node) => {
    if (Array.isArray(node)) return node.map(fill);
    if (!isObject(node)) return node;
    if (Object.hasOwn(node, "$") || Object.hasOwn(node, "$v")) {
      const name = node.$ ?? node.$v;
      used.add(name);
      if (!Object.hasOwn(args, name)) return node.else;
      const { value, unit, ...rest } = args[name];
      if (node.times !== undefined) {
        if (!Number.isFinite(value) || unit !== undefined)
          fail("Unresolved argument " + name + " of " + path);
        return { value: Number((value * node.times).toFixed(6)), unit: node.unit };
      }
      if (node.unit !== undefined && unit !== undefined)
        fail("Unresolved argument " + name + " of " + path);
      if (Object.hasOwn(node, "$v")) return value;
      return { value, unit: node.unit ?? unit, ...rest };
    }
    return Object.fromEntries(
      Object.entries(node)
        .map(([name, item]) => [name, fill(item)])
        .filter(([, item]) => item !== undefined),
    );
  };
  const node = overload.color
    ? { value: colorOf(overload.color, args, fill({ parts: overload.parts }).parts) }
    : fill(overload.is);
  const extra = Object.keys(args).find((name) => !used.has(name));
  if (extra) fail("Unknown argument " + extra + " of " + path);
  return node;
}

// An argument with every named value in it resolved, also inside a list of colors.
function plain(argument, context, depth) {
  const deep = (value) => {
    if (Array.isArray(value)) return value.map(deep);
    if (!special(value)) return value;
    const node = resolve(value, context, depth + 1);
    if (node.members) fail("A value object cannot be part of a list");
    return node.value;
  };
  if (special(argument) || special(argument.value)) return resolve(argument, context, depth + 1);
  return Array.isArray(argument.value) ? { ...argument, value: deep(argument.value) } : argument;
}

// The color functions of `androidx.compose.ui.graphics`.
function colorOf(form, args, parts) {
  const numbers = parts.map((arg) => (arg?.unit === undefined ? arg?.value : undefined));
  if (!numbers.every(Number.isFinite)) fail("Unresolved color argument");
  const bytes = (list) => {
    if (!list.every((n) => n >= 0 && n <= 1)) fail("A color component is out of range");
    return list.map((n) => Math.round(n * 255));
  };
  // `Color(Int)` and `Color(Long)` read 32 bits as alpha, red, green and blue.
  if (form === "argb") {
    const [bits] = numbers;
    if (!Number.isInteger(bits) || bits < -(2 ** 31) || bits >= 2 ** 32)
      fail("A packed color has 32 bits");
    return [(bits >>> 16) & 255, (bits >>> 8) & 255, bits & 255, (bits >>> 24) & 255];
  }
  const alpha = numbers[3];
  if (form === "rgb") {
    // One overload counts from 0 to 255 and one from 0 to 1. Whole numbers up to 1 fit both.
    const whole = Object.values(args).every(({ value }) => Number.isInteger(value));
    if (!whole) return bytes([...numbers.slice(0, 3), args.alpha ? alpha : 1]);
    const given = args.alpha ? alpha : 255;
    const list = [...numbers.slice(0, 3), given];
    if (list.every((n) => n <= 1) && list.some(Boolean))
      fail("The integer and the fraction overload both fit");
    if (!list.every((n) => n >= 0 && n <= 255)) fail("A color component is out of range");
    return list;
  }
  const [hue, saturation, last] = numbers;
  if (hue < 0 || hue > 360) fail("A color component is out of range");
  const channel = (n) => {
    if (form === "hsv") {
      const k = (n + hue / 60) % 6;
      return last - last * saturation * Math.max(0, Math.min(k, 4 - k, 1));
    }
    const k = (n + hue / 30) % 12;
    return last - saturation * Math.min(last, 1 - last) * Math.max(-1, Math.min(k - 3, 9 - k, 1));
  };
  return bytes([...(form === "hsv" ? [5, 3, 1] : [0, 8, 4]).map(channel), alpha]);
}

// The Material 3 color of a surface at a tonal elevation: the tint with an alpha of
// `(4.5 * ln(elevation + 1) + 2) / 100` over the surface, and the plain surface at zero.
function tonalColor({ elevation, surface, tint }, args, context, depth) {
  const raised = args[elevation] && resolve(args[elevation], context, depth + 1);
  if (raised?.unit !== "dp" || !Number.isFinite(raised.value) || raised.value < 0)
    fail("Unresolved tonal elevation");
  const [under, over] = [surface, tint].map((node) => resolve(node, context, depth + 1).value);
  if (!isColor(under) || !isColor(over)) fail("Unresolved color of the tonal surface");
  if (raised.value === 0) return { value: under };
  const alpha = (4.5 * Math.log(raised.value + 1) + 2) / 100;
  return { value: composite([...over.slice(0, 3), Math.round(alpha * 255)], under) };
}

// Calls whose result one argument chooses. `select` lists the results by the argument,
// `pick` by the place in a list, and `match` by the first color that equals the argument.
function choice(path, call, args, context, depth) {
  const next = (node) => resolve(node, context, depth + 1);
  if (call.select) {
    const { argument, missing, cases } = call.select;
    const key = args[argument] ? String(next(args[argument]).value) : missing;
    if (key === undefined || !Object.hasOwn(cases, key)) fail(path + " needs a known " + argument);
    return next(cases[key]);
  }
  if (call.pick) {
    const extra = Object.keys(args).find((name) => !["index", "count"].includes(name));
    if (extra) fail(path + " returns another value for this " + extra);
    const [index, count] = ["index", "count"].map((name) => args[name] && next(args[name]).value);
    if (!Number.isInteger(index) || !Number.isInteger(count) || index < 0 || index >= count)
      fail(path + " needs the index and the count of its items");
    return next(
      call.pick[
        count === 1 ? "only" : index === 0 ? "first" : index === count - 1 ? "last" : "middle"
      ],
    );
  }
  const { argument, pairs, else: other } = call.match;
  const color = args[argument] && next(args[argument]).value;
  if (!isColor(color)) fail("Unresolved argument " + argument + " of " + path);
  const found = pairs.find(([api]) => next({ api }).value?.join() === color.join());
  return next({ api: found ? found[1] : other });
}

function called(path, args, context, depth) {
  const call = calls.get(context.platform + "/" + path);
  if (call.make) return constructed(path, call, args, context, depth);
  if (call.tonal) return tonalColor(call.tonal, args, context, depth);
  if (call.select || call.pick || call.match) return choice(path, call, args, context, depth);
  const members = { ...call.members };
  for (const [name, argument] of Object.entries(args)) {
    if (!isObject(argument)) fail("Unresolved argument " + name + " of " + path);
    const allowed = call.given?.[name];
    if (allowed) {
      if (!allowed.includes(argument.value)) fail(path + " returns another value for this " + name);
      continue;
    }
    const target = call.rename?.[name] ?? name;
    // `null` and Compose's `Unspecified` keep the default.
    if (Object.hasOwn(call.members ?? {}, target) || call.takes?.includes(target)) {
      if (argument.value !== null) members[target] = argument;
    } else if (name !== call.is?.by) fail("Unknown argument " + name + " of " + path);
  }
  if (!call.is) return resolve({ members }, context, depth + 1);
  let node = call.is;
  if (Object.hasOwn(node, "cases")) {
    const size = args[node.by];
    if (!size || size.unit !== "dp" || !Number.isFinite(size.value))
      fail("The value depends on " + node.by);
    node = node.cases.find(({ below, upTo }) =>
      below ? size.value < below.value : upTo ? size.value <= upTo.value : true,
    ).is;
  }
  return resolve(node, context, depth + 1);
}

// State names of an Android state list. A negated state is the rest state, except
// `state_enabled="false"`, which is the disabled state.
function stateOf(states) {
  const names = [];
  const rest = [];
  for (const state of states) {
    const negated = state.startsWith("-");
    const name = negated ? state.slice(1) : state;
    if (name === "enabled") {
      if (negated) names.push("disabled");
    } else (negated ? rest : names).push(name);
  }
  return { names, rest };
}

function selected(fact) {
  const items = isObject(fact.value) ? fact.value.selector : undefined;
  if (items === undefined) return [fact];
  if (!Array.isArray(items) || !items.length || !items.every(isObject)) return [fact];
  const output = [];
  let opposite = [];
  for (const { states = [], value, unit } of items) {
    const { names, rest } = stateOf(states);
    const state = names.length ? names : rest.length ? [] : opposite;
    if (!names.length && rest.length) opposite = [...opposite, ...rest];
    const key = state.join("/") || undefined;
    // An earlier item with the same states always wins.
    if (output.some((other) => other.key === key)) continue;
    output.push({
      key,
      fact: {
        ...fact,
        value,
        unit,
        state: [fact.state, key].filter(Boolean).join("/") || undefined,
      },
    });
  }
  return output.map(({ fact }) => {
    if (fact.state === undefined) delete fact.state;
    return fact;
  });
}

// Named arguments with every value object flattened to `outer.inner`.
function flatten(args) {
  const output = {};
  for (const [name, node] of Object.entries(args)) {
    if (isObject(node) && isObject(node.members))
      for (const [inner, member] of Object.entries(flatten(node.members)))
        output[name + "." + inner] = member;
    else output[name] = node;
  }
  return output;
}

// The Kotlin compiler adds a hash to the name of a function that takes or returns an inline
// class such as `Dp` or `Color`, and `$default` to the one that fills in default arguments.
// All of them are one declaration.
const MANGLED = /(?:-[A-Za-z0-9_-]{7})?(?:\$default)?$/;
export const canonicalPath = (platform, path) =>
  platform === "Compose" ? path.replace(MANGLED, "") : path;
const canonical = (fact) => ({ ...fact, path: canonicalPath(fact.platform, fact.path) });

// Resolves the named values of each fact. A fact that cannot be resolved keeps its place
// with a `problem`, so the converter reports it and never applies part of it.
export function resolveNamedValues(facts, theme = {}) {
  return facts
    .map(canonical)
    .map(inEveryState)
    .flatMap((fact) => (platforms.has(fact.platform) ? selected(fact) : [fact]))
    .map((fact) => {
      if (!platforms.has(fact.platform)) return fact;
      const { value } = fact;
      const input = fact.platform + "/" + fact.path;
      const context = { platform: fact.platform, values: theme };
      const call = calls.get(input);
      try {
        if (call && isObject(value) && fact.unit === undefined && !Object.hasOwn(value, "api"))
          return whole(fact, called(fact.path, value, context, 0));
        if (Array.isArray(value)) return { ...fact, value: plain({ value }, context, 0).value };
        if (!isObject(value)) return fact;
        if (typeof value.drawable === "string") return { ...fact, value: bare(value, context) };
        if (special(value)) return whole(fact, resolve(value, context));
        if (
          !Object.values(value).some((arg) => isObject(arg) && (special(arg) || special(arg.value)))
        )
          return fact;
        const args = Object.fromEntries(
          Object.entries(value).map(([name, arg]) => [
            name,
            isObject(arg) && (special(arg) || special(arg.value)) ? resolve(arg, context) : arg,
          ]),
        );
        return { ...fact, value: unwrap(flatten(args)) };
      } catch (error) {
        if (!(error instanceof Unresolved)) throw error;
        return { ...fact, value: undefined, problem: error.message };
      }
    });
}

// A drawable holds plain colors and lengths at any depth, so its named values become plain.
function bare(value, context) {
  if (Array.isArray(value)) return value.map((item) => bare(item, context));
  if (!isObject(value)) return value;
  if (!special(value))
    return Object.fromEntries(
      Object.entries(value).map(([name, item]) => [name, bare(item, context)]),
    );
  const node = resolve(value, context);
  if (node.members) fail("A value object cannot be part of a drawable");
  return node.unit === undefined ? node.value : { value: node.value, unit: node.unit };
}

// A member left unresolved inside a value object fails the fact that needs it.
function unwrap(args) {
  for (const node of Object.values(args)) if (problemOf(node?.value)) fail(problemOf(node.value));
  return args;
}

// A value object of a bundle keeps its members apart, so each converts on its own. For one
// input with named arguments every member must resolve.
function whole(fact, node) {
  if (node.members && nativeBundles.has(fact.platform + "/" + fact.path))
    return { ...fact, value: nested(node.members), unit: undefined };
  if (node.members) return { ...fact, value: unwrap(flatten(node.members)), unit: undefined };
  return { ...fact, value: node.value, unit: node.unit };
}

const nested = (members) =>
  Object.fromEntries(
    Object.entries(members).map(([name, node]) => [
      name,
      isObject(node?.members) ? { value: nested(node.members) } : node,
    ]),
  );
