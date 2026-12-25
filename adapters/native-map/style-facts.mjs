// Convert one element's resolved SDK facts. The caller owns element identity,
// modifier order, resource resolution and source locations. Never evaluate text.
import { onlyAlpha } from "./gradient-masks.mjs";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { convertShape, hasOnly, hex, isColor, SHAPE_KINDS } from "./native-shapes.mjs";
import { convertKind, NATIVE_GROUPS, NATIVE_KINDS } from "./native-kinds.mjs";
import { SET_GROUPS } from "./native-sets.mjs";
import { FOREGROUND_GROUPS } from "./foreground-layers.mjs";
import { ANCHORED_GROUPS } from "./anchored-boxes.mjs";
import { DECORATION_GROUPS } from "./decoration-image.mjs";
import { OPEN_FLUTTER_GROUPS } from "./open-flutter-kinds.mjs";
import { AUTO_LAYOUT_GROUPS } from "./auto-layout.mjs";
import { RELATIVE_GROUPS } from "./relative-layout.mjs";
import { OPEN_PROPERTY_GROUPS } from "./open-property-kinds.mjs";
import { ANDROID_GROUPS, ANDROID_KINDS, convertAndroid, modelGap, NOTHING } from "./android-kinds.mjs";
import { outlineGap } from "./apple-outlines.mjs";
import { convertView, VIEW_KINDS } from "./android-views.mjs";
import { namedCalls, namedValues } from "./named-values.mjs";
import { definingInput, familyInput, nativeAliases, nativeBundles, nativeGaps } from "./native-inputs.mjs";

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

function shadowLayer(x, y, blur, unit, color, currentColor = false) {
  if (![x, y, blur].every(Number.isFinite) || blur < 0) return;
  const layer = { x: { value: x, unit }, y: { value: y, unit }, blur: { value: blur, unit } };
  if (!currentColor) {
    const rgba = convertValue("rgba", color);
    if (rgba?.kind !== "color") return;
    layer.color = rgba.value;
  }
  return layer;
}

// Facts supply resolved SDK data. Preserve the whole layer stack or reject
// the declaration, including shadow variants with unknown paint semantics.
function textShadows(kind, value, unit) {
  if (unit !== (kind === "flutterShadows" || kind === "attributedShadow" ? "dp" : "px")) return;
  const stack = kind === "composeShadow" || kind === "attributedShadow" ? [value] : value;
  if (!Array.isArray(stack) || stack.length > 32) return;
  const layers = [];
  for (const shadow of stack) {
    let x, y, blur, color;
    if (kind === "cssShadows") {
      if (!hasOnly(shadow, ["x", "y", "blur", "color"])) return;
      ({ x, y, blur, color } = shadow);
    } else if (kind === "composeShadow") {
      if (
        !hasOnly(shadow, ["offset", "blurRadius", "color"]) ||
        !hasOnly(shadow.offset, ["x", "y"])
      )
        return;
      ({ x, y } = shadow.offset);
      blur = shadow.blurRadius;
      color = shadow.color;
    } else if (kind === "attributedShadow") {
      if (
        !hasOnly(shadow, ["shadowOffset", "shadowBlurRadius", "shadowColor"]) ||
        !hasOnly(shadow.shadowOffset, ["width", "height"])
      )
        return;
      ({ width: x, height: y } = shadow.shadowOffset);
      blur = shadow.shadowBlurRadius;
      color = shadow.shadowColor;
    } else {
      if (
        !hasOnly(shadow, ["offset", "blurSigma", "color"]) ||
        !hasOnly(shadow.offset, ["dx", "dy"]) ||
        !Number.isFinite(shadow.blurSigma)
      )
        return;
      ({ dx: x, dy: y } = shadow.offset);
      color = shadow.color;
      // The SDK exposes the Gaussian sigma. The model stores twice sigma.
      blur = shadow.blurSigma * 2;
    }
    const layer = shadowLayer(
      x,
      y,
      blur,
      unit,
      color,
      kind === "cssShadows" && !Object.hasOwn(shadow, "color"),
    );
    if (!layer) return;
    layers.push(layer);
  }
  // CSS lists the front layer first. Flutter facts arrive in paint order.
  if (kind === "cssShadows") layers.reverse();
  return { kind: "textShadows", layers };
}

// A registry constant names a keyword, a number or a complete model value.
function constant(meaning) {
  if (typeof meaning === "string") return { kind: "keyword", value: meaning };
  if (typeof meaning === "number") return { kind: "number", value: meaning };
  return structuredClone(meaning);
}

// One axis-aligned gradient whose ends lie on the line through the box centre.
// `begin` and `end` are fractions of the box, so the angle and the stop positions
// do not depend on the laid-out size. Other geometry needs the size and stays unresolved.
export function axisGradient(gradient, unit, { isMask = false } = {}) {
  const point = (p) =>
    hasOnly(p, ["x", "y"]) && Number.isFinite(p.x) && Number.isFinite(p.y)
      ? unit === "alignment"
        ? { x: (p.x + 1) / 2, y: (p.y + 1) / 2 }
        : { x: p.x, y: p.y }
      : undefined;
  if (!hasOnly(gradient, ["colors", "stops", "begin", "end", "tileMode"])) return;
  const { colors, stops = null, tileMode = "clamp" } = gradient;
  const begin = point(gradient.begin);
  const end = point(gradient.end);
  if (!begin || !end || tileMode !== "clamp" || !Array.isArray(colors) || colors.length < 2)
    return;
  // Platforms interpolate unpremultiplied or do not document it. Opaque stops agree.
  if (!colors.every((c) => isColor(c) && (isMask || c[3] === 255))) return;
  if (stops !== null) {
    if (!Array.isArray(stops) || stops.length !== colors.length) return;
    if (!stops.every((t, k) => Number.isFinite(t) && t >= 0 && t <= 1 && (!k || t >= stops[k - 1])))
      return;
  }
  let angle, from, to;
  if (begin.x === 0.5 && end.x === 0.5 && begin.y !== end.y) {
    [angle, from, to] = begin.y < end.y ? [180, begin.y, end.y] : [0, 1 - begin.y, 1 - end.y];
  } else if (begin.y === 0.5 && end.y === 0.5 && begin.x !== end.x) {
    [angle, from, to] = begin.x < end.x ? [90, begin.x, end.x] : [270, 1 - begin.x, 1 - end.x];
  } else return;
  const at = (t) => ({ value: (from + t * (to - from)) * 100, unit: "percent" });
  const even = stops === null && from === 0 && to === 1;
  return {
    kind: "fillLayers",
    layers: [
      {
        paint: {
          kind: "linearGradient",
          angle,
          stops: colors.map((color, k) =>
            even
              ? { color: hex(color) }
              : { color: hex(color), start: at(stops ? stops[k] : k / (colors.length - 1)) },
          ),
        },
      },
    ],
  };
}

function convertValue(kind, value, unit, values, options = {}) {
  if (["composeShadow", "flutterShadows", "cssShadows", "attributedShadow"].includes(kind))
    return textShadows(kind, value, unit);
  // Closed sets of platform constants: names, switches, `null` or exact numbers.
  // Any kind may list some; a keyword kind accepts nothing else.
  if (kind === "constant") return constant(options.constant);
  // A length of 0 is the same number with and without its unit.
  if (values && (unit === undefined || (unit === "dp" && value === 0))) {
    const scalar =
      value === null || ["string", "boolean"].includes(typeof value) || Number.isFinite(value);
    const key = String(value);
    if (scalar && Object.hasOwn(values, key)) return constant(values[key]);
  }
  if (kind === "keyword") return;
  // A native layout weight. LinearLayout and Compose divide the remaining space by the sum
  // of the weights, while flexbox `grow` below a sum of 1 hands out only that fraction.
  // One weight of at least 1 guarantees a sum of at least 1. A fractional weight needs the
  // siblings, which one element's facts do not show.
  if (kind === "flexWeight") {
    if (unit !== undefined || !Number.isFinite(value) || value < 1) return;
    return { kind: "number", value };
  }
  // Several constants that combine into one ordered keyword list, such as decorations.
  if (kind === "keywordSet") {
    const names = Array.isArray(value) ? value : [value];
    if (unit !== undefined || names.length === 0 || new Set(names).size !== names.length) return;
    if (!names.every((n) => typeof n === "string" && Object.hasOwn(values, n))) return;
    const words = Object.keys(values)
      .filter((n) => names.includes(n))
      .map((n) => values[n]);
    if (words.includes("none") && words.length > 1) return;
    return { kind: "keyword", value: words.join(" ") };
  }
  if (kind === "quotedText") {
    if (unit !== undefined || typeof value !== "string" || !/^[A-Za-z0-9-]{1,64}$/.test(value))
      return;
    return { kind: "keyword", value: '"' + value + '"' };
  }
  // Alternating dash and gap lengths. A list of zeros has no repeatable pattern.
  if (kind === "dashes") {
    if (value === null || (Array.isArray(value) && value.length === 0))
      return { kind: "keyword", value: "none" };
    if (
      unit !== "dp" ||
      !Array.isArray(value) ||
      !Array.from(value).every((n) => Number.isFinite(n) && n >= 0) ||
      !value.some((n) => n > 0)
    )
      return;
    return { kind: "dashPattern", dashes: value.map((n) => ({ value: n, unit })) };
  }
  // Only accept a resolved RGBA tuple. Raw platform strings and packed ARGB
  // integers have different byte orders and cannot be interpreted generically.
  if (kind === "rgba") {
    // The color of the text, which the element inherits.
    if (value === "currentcolor" && unit === undefined) return { kind: "keyword", value };
    if (unit !== undefined || !isColor(value)) return;
    return { kind: "color", value: hex(value) };
  }
  // A resolved family name. Resource and theme references stay unresolved.
  if (kind === "family") {
    if (unit !== undefined || typeof value !== "string" || !/^[^\s@?"\p{Cc}][^"\p{Cc}]*$/u.test(value))
      return;
    return value.length <= 256 ? { kind: "keyword", value } : undefined;
  }
  if (SHAPE_KINDS.has(kind)) return convertShape(kind, value, unit, options);
  if (NATIVE_KINDS.has(kind)) return convertKind(kind, value, unit, options);
  if (ANDROID_KINDS.has(kind)) return convertAndroid(kind, value, unit, options);
  if (VIEW_KINDS.has(kind)) return convertView(kind, value, unit, options);
  if (kind === "axisGradient") return axisGradient(value, options.coordinates);
  if (kind === "alphaGradient") return axisGradient(onlyAlpha(value), options.coordinates, { isMask: true });
  if (kind === "translate") {
    if (!hasOnly(value, ["x", "y"])) return;
    const [x, y] = [value.x, value.y].map((v) => convertValue("signedDp", v?.value, v?.unit));
    return x && y
      ? { kind: "transforms", operations: [{ translate: { x: strip(x), y: strip(y) } }] }
      : undefined;
  }
  if (kind === "scale") {
    if (!hasOnly(value, ["x", "y"])) return;
    const [x, y] = [value.x, value.y];
    if (![x, y].every((v) => v && v.unit === undefined && Number.isFinite(v.value))) return;
    return { kind: "transforms", operations: [{ scale: { x: x.value, y: y.value } }] };
  }
  // A box clip with four elliptical corner radii.
  if (kind === "cornerClip") {
    const corners = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
    if (!hasOnly(value, corners.flatMap((c) => [c + "X", c + "Y"]))) return;
    const round = {};
    for (const c of corners) {
      const [x, y] = [value[c + "X"], value[c + "Y"]].map((v) => convertValue("dp", v?.value, v?.unit));
      if (!x || !y) return;
      round[c] = { x: strip(x), y: strip(y) };
    }
    const zero = { value: 0, unit: "dp" };
    return {
      kind: "clipShape",
      clips: [{ shape: { inset: { top: zero, right: zero, bottom: zero, left: zero, round } } }],
    };
  }
  // A point in a box where -1 is the left or top edge and 1 the right or bottom edge.
  if (kind === "alignmentPosition") {
    if (!hasOnly(value, ["x", "y"])) return;
    const axes = [value.x, value.y];
    if (!axes.every((v) => v && v.unit === undefined && Number.isFinite(v.value))) return;
    const [x, y] = axes.map((v) => ({ alignment: (v.value + 1) / 2 }));
    return { kind: "position", x, y };
  }
  if (!Number.isFinite(value)) return;
  switch (kind) {
    // A length in one of the units the write lists.
    case "length":
      if (!options.units.includes(unit) || (!options.signed && value < 0)) return;
      return { kind: "length", value, unit };
    // Flutter `BoxShadow.blurRadius`. The SDK turns it into a Gaussian sigma with
    // `convertRadiusToSigma` (radius × 0.57735 + 0.5 when positive). The model stores
    // twice sigma.
    case "flutterBlurRadius":
      if (unit !== "dp" || value < 0) return;
      return { kind: "length", value: value > 0 ? 2 * (value * 0.57735 + 0.5) : 0, unit };
    case "signedInteger":
      if (!Number.isInteger(value)) return;
      break;
    case "dp":
    case "signedDp":
      if (unit === "dp" && (kind === "signedDp" || value >= 0))
        return { kind: "length", value: value * (options.factor ?? 1) + (options.plus ?? 0), unit };
      return;
    // Zero is a hairline or a platform default here, not an absent stroke.
    case "positiveDp":
      return unit === "dp" && value > 0 ? { kind: "length", value, unit } : undefined;
    // Vector drawing coordinates. The model writes user units of a drawing as px.
    case "userUnits":
      if (unit === undefined && value >= 0) return { kind: "length", value, unit: "px" };
      return;
    case "dimension":
    case "signedDimension":
      if (["dp", "px", "sp"].includes(unit) && (kind === "signedDimension" || value >= 0))
        return { kind: "length", value, unit };
      return;
    // A text length whose unit the SDK states: scaled pixels or the font size.
    case "textUnit":
      return ["sp", "em"].includes(unit) ? { kind: "length", value, unit } : undefined;
    // A unitless multiple of the font size.
    case "em":
      return unit === undefined ? { kind: "length", value, unit: "em" } : undefined;
    // A fraction of the containing length, as Flutter size factors and scroll fractions.
    case "fraction":
      return unit === undefined
        ? { kind: "length", value: round(value * 100), unit: "percent" }
        : undefined;
    // A point where -1 is the left or top edge and 1 the opposite edge, as a percentage.
    case "alignmentPercent":
      return unit === undefined
        ? { kind: "length", value: round((value + 1) * 50), unit: "percent" }
        : undefined;
    case "degrees":
      return unit === undefined
        ? { kind: "transforms", operations: [{ rotate: { degrees: round(value * (options.factor ?? 1)) } }] }
        : undefined;
    case "uniformScale":
      return unit === undefined
        ? { kind: "transforms", operations: [{ scale: { x: value, y: value } }] }
        : undefined;
    // A clip to the box with one corner radius.
    case "roundedClip": {
      if (unit !== "dp" || value < 0) return;
      const zero = { value: 0, unit };
      const r = { x: { value, unit }, y: { value, unit } };
      const round = { topLeft: r, topRight: r, bottomRight: r, bottomLeft: r };
      return {
        kind: "clipShape",
        clips: [{ shape: { inset: { top: zero, right: zero, bottom: zero, left: zero, round } } }],
      };
    }
    case "fontWeight":
      if (!Number.isInteger(value) || value < 1 || value > 1000) return;
      break;
    case "positiveInteger":
      if (!Number.isInteger(value) || value < 1) return;
      break;
    case "nonnegativeInteger":
      if (!Number.isInteger(value) || value < 0) return;
      break;
    case "number":
      value *= options.factor ?? 1;
      break;
    case "opacity":
      value *= options.factor ?? 1;
      if (value < 0 || value > 1) return;
      break;
    // A zero-based index of a one-based model line.
    case "gridIndex":
      if (!Number.isInteger(value) || value < 0) return;
      value += 1;
      break;
    case "positive":
      if (value <= 0) return;
      break;
    case "nonnegative":
      if (value < 0) return;
      break;
    default:
      throw new Error("Unknown conversion " + kind);
  }
  // A count the model makes from another one, such as the marks of a slider's divisions.
  if (options.add !== undefined) value += options.add;
  // A write may bound a number to the range of its model property, as `[min, max]`.
  if (options.range && (value < options.range[0] || value > options.range[1])) return;
  if (unit === undefined) return { kind: "number", value };
}

const round = (n) => Number(n.toFixed(6));

function strip({ value, unit }) {
  return { value, unit };
}

// The opposite side: `marginEnd` for `marginStart`, `right` for `left`,
// `borderTopRightRadius` for `borderTopLeftRadius`.
const otherSide = (property) => {
  if (/left|right/i.test(property))
    return property.replace(/left|right/i, (side) => ({ left: "right", right: "left", Left: "Right", Right: "Left" })[side]);
  return property.endsWith("Start") ? property.slice(0, -5) + "End" : property.slice(0, -3) + "Start";
};
// Whether the text direction decides the side a write names. `mirrored: "swapped"` marks
// React Native's left and right names: `I18nManager` swaps them in right-to-left layouts, so
// `left` acts as `start`, unless the fact says `swapSides: false`.
function mirrors(write, { swapSides = true }) {
  if (write.mirrored !== "swapped") return !!write.mirrored;
  return /(Start|End)$/.test(write.property) ? !swapSides : swapSides;
}
const MIRRORED_KEYWORDS = { start: "end", end: "start" };

// A write whose property or values another input of the same element chooses: a list extent
// is a width or a height by the scroll direction. `cases` holds the members to add for each
// value of that input, and `null` when the input then draws nothing. A missing or unlisted
// value leaves the write unresolved, unless `missing` names the case of the SDK default and
// `cases.other` holds that of every other value.
function chosen(write, siblings, parent) {
  if (!write.by) return write;
  const { input, cases, missing } = write.by;
  // `@parent` is the layout axis of the parent, which the producer states on the fact.
  const sibling = input === "@parent" ? parent && { value: parent } : siblings?.(input);
  const value = sibling === undefined ? missing : String(sibling.value);
  const key = value === undefined || Object.hasOwn(cases, value) ? value : "other";
  if (key === undefined || !Object.hasOwn(cases, key)) return;
  return cases[key] && { ...write, ...cases[key], by: undefined };
}

// Every form a write can take, for callers that ask what an input may set.
const forms = (write) =>
  write.by ? Object.values(write.by.cases).filter(Boolean).map((c) => ({ ...write, ...c })) : [write];

const fieldsOf = (write) => (write.field === undefined ? [] : [write.field]).concat(
  Object.values(write.fields ?? {}),
);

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
  const known = new Set(rule.writes.flatMap(fieldsOf));
  for (const write of rule.writes) {
    if (write.when) known.add(write.when.field);
    if (write.equal) known.add(write.equal);
    for (const name of Object.keys(write.needs ?? {})) known.add(name);
  }
  for (const name of Object.keys(rule.accepts ?? {})) known.add(name);
  for (const name of rule.ignore ?? []) known.add(name);
  for (const name of (rule.required ?? []).flat()) known.add(name);
  for (const { field, when } of rule.substitute ?? []) known.add(field).add(when.field);
  // An entry without writes reads named arguments when its inert constants are named.
  const whole =
    !rule.accepts &&
    !rule.required &&
    rule.writes.every((write) => write.field === undefined && !write.fields) &&
    (rule.writes.length > 0 || Array.isArray(rule.noEffect ?? []));
  let args;
  if (whole) args = { "": { value: fact.value, unit: fact.unit } };
  else {
    // A call that needs no argument, such as `wrapContentSize()`.
    args = fact.value ?? (rule.writes.some((write) => write.always || write.bare) ? {} : undefined);
    if (fact.unit !== undefined || !hasOnly(args, [...known])) return;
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
  const results = [];
  const missing = [];
  const written = new Map();
  // Whether some argument asked for a visible effect, so writing nothing would lose it.
  let effective = rule.writes.length === 0;
  // A value that the SDK documents to change nothing in this combination.
  let inert = false;
  for (const declared of rule.writes) {
    const write = chosen(declared, fact.siblings, fact.parent);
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
    let value, unit;
    if (write.fields) {
      const set = (name) => Object.hasOwn(args, name) && args[name].value !== null;
      const roles = Object.entries(write.fields).filter(([, name]) => set(name));
      // A `bare` call, such as `ignoresSafeArea()`, takes every default.
      if (roles.length === 0 && !write.bare) continue;
      // An argument left out takes the default its declaration states.
      const defaults = write.defaults ?? {};
      if (Object.keys(write.fields).some((role) => !set(write.fields[role]) && !Object.hasOwn(defaults, role)))
        return;
      value = { ...defaults, ...Object.fromEntries(roles.map(([role, name]) => [role, args[name]])) };
    } else {
      // An `always` constant holds whatever the arguments are.
      const arg = write.always ? { value: true } : args[write.field ?? ""];
      if (!arg) continue;
      ({ value, unit } = arg);
      // A side that the text direction mirrors: a physical side for a logical property, or a
      // logical side for a physical one. With the element's resolved text direction it names
      // one side. Without it, two equal sides still name both.
      const mirrored = mirrors(write, fact);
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
    if (write.skip?.includes(value)) {
      inert = true;
      continue;
    }
    const reads = ANDROID_KINDS.has(write.kind) || VIEW_KINDS.has(write.kind);
    if (value === null && !reads && !(write.values && Object.hasOwn(write.values, "null"))) {
      if (write.unset) continue;
      // `null` asks for the platform's own value, which the SDK does not state.
      if (write.automatic) {
        missing.push(write.property);
        missing.reason ??= write.automatic;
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
        missing.push(write.property);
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
      // A partial write: it has no meaning for the given constant, and another one may.
      if (write.partial && !Object.hasOwn(write.values ?? {}, String(value))) continue;
      return;
    }
    // A platform default that any explicit setting of the property replaces.
    const precedence = write.default ? -Infinity : (write.precedence ?? 0);
    // Within one input, an explicit argument can override a value object it also takes.
    const property =
      mirrors(write, fact) && fact.direction === "rtl" ? otherSide(write.property) : write.property;
    const earlier = written.get(property);
    if (earlier) {
      if (earlier.precedence === precedence) {
        if (same(earlier.value, converted)) continue;
        return;
      }
      if (earlier.precedence > precedence) continue;
      results.splice(results.indexOf(earlier), 1);
    }
    const result = { property, value: converted, precedence };
    if (write.default) result.default = true;
    written.set(property, result);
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
  results.missing = missing;
  return results;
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
export function convertNativeStyle({ platform, path, value, unit, from, owner, container, direction, size, parent, swapSides, yAxis, siblings }) {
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
    const output = results.map(({ property, value, precedence, default: fallback }) => ({
      style: { property, value, from },
      precedence,
      input,
      ...(fallback ? { default: true } : {}),
    }));
    if (results.missing.length) {
      const reason =
        results.missing.reason ??
        "Its SDK default depends on the owning view class, which the registry does not list for this owner";
      for (const property of results.missing)
        output.push({
          style: { property, value: unresolvedValue(from, reason), from },
          precedence: 0,
          input,
          placeholder: true,
        });
      output.push({ unresolvedStyle: { ...from, reason }, input, properties: results.missing });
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

function groupedShadow(entries, sourceForGroup) {
  const { kind, property } = entries[0].rule;
  const android = kind === "androidShadow";
  const unit = android ? "px" : "dp";
  const fields = new Map();
  for (const {
    fact,
    rule: { part },
  } of entries) {
    if (fields.has(part) || fact.unit !== (part === "color" ? undefined : unit)) return;
    fields.set(part, fact.value);
  }
  const from = sourceForGroup
    ? sourceForGroup(entries.map(({ fact }) => fact.from))
    : entries[0].fact.from;
  if (!from) return;
  const result = (layers) => ({
    style: { property, from, value: { kind: "textShadows", layers } },
    precedence: 0,
  });
  // An explicitly nil UILabel ink clears the shadow regardless of offset.
  const label = kind === "labelShadow";
  if (label && fields.get("color") === null) return result([]);
  let x = fields.get("x"),
    y = fields.get("y");
  if (!android) {
    const offset = fields.get("offset");
    if (!hasOnly(offset, ["width", "height"])) return;
    ({ width: x, height: y } = offset);
  }
  const layer = shadowLayer(x, y, label ? 0 : fields.get("blur"), unit, fields.get("color"));
  if (!layer) return;
  // TextView removes the shadow when the radius is zero.
  return result(android && layer.blur.value === 0 ? [] : [layer]);
}

// View transforms set by separate properties of one view. Translation moves the laid-out
// view afterwards (Android `translationX`: "added post-layout"; Qt `x`/`y` are separate),
// so it comes first in the model's list. Rotation and scale turn about the same pivot,
// which `transformOriginX/Y` carry when an origin property moves it. They commute only
// when the scale is uniform; otherwise the SDK reference does not state their order and
// the group stays unresolved. The parts are separate assignments, so they combine across
// source locations, and a later assignment of a part replaces the earlier one.
function groupedTransform(entries, sourceForGroup) {
  const parts = new Map();
  for (const { fact, rule } of entries) parts.set(rule.part, fact);
  const from = sourceForGroup
    ? sourceForGroup(entries.map(({ fact }) => fact.from))
    : entries.at(-1).fact.from;
  if (!from) return;
  const number = (name, fallback) => {
    const fact = parts.get(name);
    if (!fact) return fallback;
    return fact.unit === undefined && Number.isFinite(fact.value) ? fact.value : undefined;
  };
  const length = (name) => {
    const fact = parts.get(name);
    if (!fact) return { value: 0, unit: "px" };
    const value = convertValue("signedDimension", fact.value, fact.unit);
    return value && strip(value);
  };
  // A view scales first and moves last.
  const operations = [];
  if (["scale", "scaleX", "scaleY"].some((name) => parts.has(name))) {
    if (parts.has("scale") && (parts.has("scaleX") || parts.has("scaleY"))) return;
    const uniform = number("scale", 1);
    const [x, y] = [number("scaleX", uniform), number("scaleY", uniform)];
    if (x === undefined || y === undefined) return;
    if (parts.has("rotate") && x !== y) return;
    operations.push({ scale: { x, y } });
  }
  const rotate = number("rotate");
  if (parts.has("rotate")) {
    if (rotate === undefined) return;
    operations.push({ rotate: { degrees: rotate } });
  }
  if (parts.has("translateX") || parts.has("translateY")) {
    const [x, y] = [length("translateX"), length("translateY")];
    if (!x || !y) return;
    operations.push({ translate: { x, y } });
  }
  return {
    style: { property: "transform", from, value: { kind: "transforms", operations } },
    precedence: 0,
  };
}

// GTK multiplies the clamped CSS opacity by the widget's own opacity
// (gtk/gtkwidget.c: `opacity = CLAMP (css_opacity, 0.0, 1.0) * priv->user_alpha / 255.0`).
// A missing part is 1; a later value of a part replaces the earlier one.
function groupedOpacity(entries, sourceForGroup) {
  const parts = new Map();
  for (const { fact, rule } of entries) parts.set(rule.part, fact);
  let product = 1;
  for (const { value, unit } of parts.values()) {
    if (unit !== undefined || !Number.isFinite(value) || value < 0 || value > 1) return;
    product *= value;
  }
  const from = sourceForGroup
    ? sourceForGroup(entries.map(({ fact }) => fact.from))
    : entries.at(-1).fact.from;
  if (!from) return;
  return { style: { property: "opacity", from, value: { kind: "number", value: product } }, precedence: 0 };
}

// Variation axes that several inputs of one text set. A later value of an axis wins, so an
// icon's fill and weight keep each other. A `*` part supplies a whole `{tag: value}` map.
function groupedAxes(entries, sourceForGroup) {
  const axes = new Map();
  for (const { fact, rule } of entries) {
    if (rule.part !== "*") {
      const amount = rule.values?.[fact.value] ?? fact.value;
      if (fact.unit !== undefined || !Number.isFinite(amount)) return;
      axes.set(rule.part, amount);
      continue;
    }
    const map = convertShape("fontAxes", fact.value, fact.unit, {});
    if (!map) return;
    for (const { tag, value } of map.axes ?? []) axes.set(tag, value);
  }
  const from = sourceForGroup
    ? sourceForGroup(entries.map(({ fact }) => fact.from))
    : entries.at(-1).fact.from;
  const value = from && convertShape("fontAxes", Object.fromEntries(axes), undefined, {});
  return value && { style: { property: "fontVariationAxes", from, value }, precedence: 0 };
}

// Groups whose parts are separate properties and whose combiner returns the styles alone.
const PROPERTY_GROUPS = { ...NATIVE_GROUPS, ...SET_GROUPS, ...ANDROID_GROUPS, ...FOREGROUND_GROUPS, ...ANCHORED_GROUPS, ...OPEN_PROPERTY_GROUPS, ...RELATIVE_GROUPS, ...AUTO_LAYOUT_GROUPS, ...OPEN_FLUTTER_GROUPS, ...DECORATION_GROUPS };
const GROUPS = {
  fontAxisSet: [groupedAxes, "A font variation axis is invalid"],
  androidShadow: [groupedShadow, "Incomplete, ambiguous or invalid native text shadow"],
  reactNativeShadow: [groupedShadow, "Incomplete, ambiguous or invalid native text shadow"],
  labelShadow: [groupedShadow, "Incomplete, ambiguous or invalid native text shadow"],
  viewTransform: [
    groupedTransform,
    "Native transform parts are invalid or compose in an undocumented order",
  ],
  opacityProduct: [groupedOpacity, "A native opacity factor is invalid"],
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
  const converts = (other) => {
    const results = convertNativeStyle(other);
    return results.every((r) => !r.unresolvedStyle);
  };
  for (const condition of rule.context ?? []) {
    if (condition.values && !condition.values.includes(fact.value)) continue;
    const inputs = [condition.input].flat();
    const reason = condition.reason ?? "Its meaning depends on " + inputs.join(" and ");
    if (condition.scope === "parent") return { reason };
    const refs = inputs
      .map((input) => facts.findLast((f) => definingInput(f.platform + "/" + f.path) === input))
      .filter(Boolean);
    const known = refs.filter(converts);
    if (condition.when === "missing") {
      if (known.length === 0) return { reason };
      continue;
    }
    if (condition.when === "present") {
      if (refs.some((other) => other.value !== null)) return { reason };
      continue;
    }
    if (known.length < refs.length)
      return { reason: "Its meaning depends on " + inputs.join(" and ") + ", which is unresolved" };
    const { any, atLeast } = condition.when;
    const holds = known.some(({ value }) =>
      any ? any.includes(value) : Number.isFinite(value) && value >= atLeast,
    );
    if (!holds) continue;
    if (Object.hasOwn(condition, "as")) return { as: condition.as };
    return { reason };
  }
}

// The argument names an entry reads, or nothing when it takes one plain value.
export function argumentNames(rule) {
  if (!rule?.writes) return;
  const names = rule.writes.flatMap((write) => [...fieldsOf(write), ...(write.when ? [write.when.field] : [])]);
  return names.length ? new Set([...names, ...Object.keys(rule.accepts ?? {}), ...(rule.ignore ?? [])]) : undefined;
}

// Results keep their registry precedence and input for callers whose source order
// carries no meaning, such as XML attributes.
// `others` holds the facts of the elements and states this part lies in, which a `by` write may read.
export function convertNativeStyles(facts, sourceForGroup, others = []) {
  const groups = new Map();
  const siblings = (input, { own = false } = {}) => {
    const inputs = [input].flat();
    const named = (f) => inputs.includes(definingInput(f.platform + "/" + f.path)) && f.value !== undefined;
    return facts.findLast(named) ?? (own ? undefined : others.findLast(named));
  };
  const results = facts.map((fact, index) => {
    fact = { ...fact, siblings };
    const input = fact.platform + "/" + fact.path;
    const rule = ruleFor(input);
    if (fact.problem) return failed(rule, input, fact.from, fact.problem);
    const context = rule && contextOf(rule, fact, facts);
    if (context?.reason) return failed(rule, input, fact.from, "Not converted here: " + context.reason);
    if (context) fact = { ...fact, value: context.as };
    if (!rule?.part) return convertNativeStyle(fact);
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
        results[index] = [{ unresolvedStyle: { ...fact.from, reason } }];
      }
    }
  }
  // Each result keeps the position of the fact that produced it.
  return results.flatMap((list, index) => list.map((result) => ({ ...result, index })));
}

// The properties an input can write, with the precedence its SDK documents. A constant
// write also names its constant, which does not depend on the fact's value. An assessed
// gap lists the properties it makes incomplete, ranked above every write.
export function inputWrites(input) {
  const rule = ruleFor(input);
  if (!rule) return (gapAffects.get(familyInput(input)) ?? []).map((property) => ({ property, precedence: Infinity }));
  const writes = (rule.writes ?? [rule]).concat(rule.list ?? []).flatMap(forms);
  const unique = new Map();
  for (const write of writes) {
    const precedence = write.default ? -Infinity : (write.precedence ?? 0);
    const entry = { property: write.property, precedence };
    if (write.kind === "constant") entry.constant = constant(write.constant);
    for (const property of write.mirrored ? [write.property, otherSide(write.property)] : [write.property]) {
      const earlier = unique.get(property);
      if (!earlier || earlier.precedence < precedence) unique.set(property, { ...entry, property });
    }
  }
  return [...unique.values()];
}
