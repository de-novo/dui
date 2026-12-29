// One sample fact per registry write, built from the value shape its kind accepts.
// `--write` records what the converter makes of each sample in
// fixtures/native-styles/samples.json. The Rust model test checks every recorded value
// against the model's value rules, and the converter test checks that the file is current.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { convertElements } from "../../adapters/native-map/offline-styles.mts";
import { androidFacts, androidRole, androidSample } from "./android-samples.mjs";
import { moreFacts } from "./more-samples.mjs";
import { appleCompanions, appleRole, appleSample, appleSize, structureFor } from "./apple-samples.mjs";

export const SAMPLES = new URL("../../fixtures/native-styles/samples.json", import.meta.url);
const from = {
  syntax: "inline",
  text: "sample",
  location: { file: "sample", line: 1, column: 1, start: 0, end: 6 },
};
const rgba = [0, 1, 254, 255];
const dp = (value) => ({ value, unit: "dp" });

// A registry key spells a constant as text. Facts carry the constant itself.
function constantFact(key) {
  if (key === "true" || key === "false") return key === "true";
  if (key === "null") return null;
  if (/^-?[0-9]+$/.test(key)) return Number(key);
  return key;
}

function scalar(write) {
  const own = appleSample(write.kind) ?? androidSample(write);
  if (own) return own;
  if (write.values) {
    const keys = Object.keys(write.values);
    if (write.kind === "keywordSet") return { value: [keys.find((k) => k !== "none") ?? keys[0]] };
    // A constant whose meaning depends on other facts of the element is not a sample.
    const free = keys.filter(
      (k) => !(write.context ?? []).some((c) => c.values?.includes(constantFact(k))),
    );
    if (free.length) return { value: constantFact(free[0]) };
  }
  switch (write.kind) {
    case "rgba":
      return { value: rgba };
    case "dp":
    case "signedDp":
    case "positiveDp":
    case "dimension":
    case "signedDimension":
    case "roundedClip":
    case "flutterBlurRadius":
      return dp(2);
    case "length":
      return { value: 2, unit: write.units[0] };
    case "userUnits":
      return { value: 1.5 };
    case "textUnit":
      return { value: 2, unit: "sp" };
    case "em":
      return { value: 0.05 };
    case "opacity":
    case "number":
      return { value: 0.5 };
    case "reactNativeAspectRatio":
    case "positive":
    case "uniformScale":
      return { value: 1.5 };
    case "nonnegative":
    case "nonnegativeInteger":
      return { value: 1 };
    case "fontWeight":
      return { value: 700 };
    case "positiveInteger":
    case "flexWeight":
      return { value: 2 };
    case "signedInteger":
      return { value: 3 };
    case "degrees":
      return { value: 45 };
    case "family":
    case "composeFamily":
      return { value: "Inter" };
    case "quotedFamily":
    case "quotedText":
      return { value: "en" };
    case "constant":
      return { value: true };
    case "fraction":
      return { value: 0.25 };
    case "alignmentPercent":
      return { value: -0.5 };
    case "gridIndex":
      return { value: 1 };
    case "maskGlyph":
      return { value: "*" };
    case "flutterShadows":
      return { value: [{ offset: { dx: -2, dy: 1 }, color: rgba, blurSigma: 2.5 }], unit: "dp" };
    case "families":
      return { value: ["Noto Sans", "serif"] };
    case "fontFeatures":
      return { value: { smcp: true, ss01: 2 } };
    case "reactNativeFontAxes":
    case "fontAxes":
      return { value: { wght: 450 } };
    case "fontAxis":
      return { value: 75 };
    case "equalTracks":
      return { value: 2 };
    case "tracks":
      return { value: [{ value: 10, unit: "dp" }, { fr: 2 }, "auto"] };
    case "track":
      return dp(10);
    case "matrix":
      return { value: [2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 1, 0, 5, 6, 0, 1] };
    case "transforms":
      return { value: [{ rotate: { value: 90, unit: "deg" } }, { translate: { x: dp(1), y: dp(2) } }] };
    case "flutterFilter":
      return { value: { sigmaX: 2, sigmaY: 2, tileMode: "decal" } };
    case "filters":
      return { value: [{ blur: dp(2) }, { brightness: 0.5 }] };
    case "scaledPx":
      return { value: write.factor < 0.01 ? 1024 : 12 };
    case "objectTransforms":
      return write.sdk === "qt"
        ? { value: [{ type: "Rotation", angle: 90, origin: { x: 4, y: 5 } }, { type: "Translate", x: 1, y: 2 }] }
        : { value: { type: "CompositeTransform", Rotation: 90, CenterX: 4, CenterY: 5, TranslateX: 1 } };
    case "lineOrSpan":
      return { value: write.property.endsWith("End") ? { span: 2 } : 3 };
    case "flexShare":
      return { value: 1 };
    case "clipRect":
      return { value: { x: 1, y: 2, width: 30, height: 40 } };
    // What the app's own clipper returns, which the caller runs.
    case "givenOutline":
      return { value: { result: { segments: [["moveTo", 0, 0], ["lineTo", 9, 0], ["lineTo", 9, 9]].map(([op, x, y]) => ({ op, x, y })) } } };
    case "castDepth":
      return { value: "ThemeShadow" };
    case "fill":
      return { value: { angle: 90, stops: [{ color: rgba }, { color: [0, 0, 255, 255] }], space: "oklab" } };
    case "lengthOrNumber":
      return { value: 1.5 };
    case "fontLeading":
      return dp(1.5);
    case "circle":
      return { value: "circle" };
    case "surfaceTint":
      return { value: rgba };
    case "fills":
      return { value: [{ color: rgba }] };
    case "boxShadows":
      return { value: [{ x: 1, y: 2, blur: 3, ...(write.spread === false ? {} : { spread: 4 }), color: rgba }] };
    case "dashes":
      return { value: [2, 1], unit: "dp" };
    case "alphaGradient":
    case "axisGradient":
      return {
        value: {
          colors: [
            [255, 0, 0, 255],
            [0, 0, 255, 255],
          ],
          stops: null,
          ...(write.coordinates === "alignment"
            ? { begin: { x: 0, y: -1 }, end: { x: 0, y: 1 } }
            : { begin: { x: 0.5, y: 0 }, end: { x: 0.5, y: 1 } }),
        },
      };
    default:
      throw new Error("No sample for kind " + write.kind);
  }
}

function role(kind, name) {
  const own = androidRole(kind, name);
  if (own) return own;
  if (kind === "scale") return { value: name === "x" ? 2 : 3 };
  if (kind === "alignmentPosition") return { value: name === "x" ? -1 : 1 };
  if (kind === "translate") return dp(name === "x" ? 0 : 2);
  if (kind === "translateFraction") return { value: name === "x" ? -0.25 : 1 };
  if (kind === "combination") return { value: name === "end" };
  if (kind === "safeAreaIgnore") return { value: name === "regions" ? "container" : "top" };
  if (name === "align") return { value: -1 };
  if (name === "color") return { value: rgba };
  return dp(4);
}

// The arguments one write needs, plus those its conditions name.
function argumentsFor(entry, write) {
  const args = {};
  const structure = structureFor(write);
  if (structure) args[structure[0]] = structure[1];
  else if (write.fields)
    for (const [name, field] of Object.entries(write.fields)) args[field] = appleRole(write.kind, name) ?? role(write.kind, name);
  else {
    // A constant written from an argument takes that argument's sample from its other use.
    const other = entry.writes.find((w) => w.field === write.field && w.kind !== "constant");
    args[write.field] = scalar(write.kind === "constant" && other ? other : write);
  }
  const give = (name, source) => {
    const [whole, value] = structureFor(source) ?? [name, scalar(source)];
    args[whole] ??= value;
  };
  if (write.equal) args[write.equal] = args[write.field];
  if (write.when) args[write.when.field] = { value: write.when.any[0] };
  for (const [name, allowed] of Object.entries(write.needs ?? {})) {
    const source = entry.writes.find((w) => w.field === name);
    if (allowed === true) give(name, source);
    else args[name] = { value: allowed[0] };
  }
  const fixed = new Set(write.when ? [write.when.field] : []);
  for (const names of entry.required ?? []) {
    const [name] = [names].flat();
    if (![names].flat().some((other) => Object.hasOwn(args, other))) {
      const source = entry.writes.find((w) => w.field === name && w.kind !== "constant");
      if (entry.accepts?.[name]) args[name] = { value: entry.accepts[name][0] };
      else give(name, source);
    }
  }
  for (const [name, allowed] of Object.entries(entry.accepts ?? {}))
    if (Object.hasOwn(args, name) && !fixed.has(name)) args[name] = { ...args[name], value: allowed[0] };
  // Arguments that another write reads together with one of these.
  for (const other of entry.writes) {
    if (other.when && !other.when.any.includes(args[other.when.field]?.value)) continue;
    if (other.equal && args[other.field] && !args[other.equal]) args[other.equal] = args[other.field];
    const roles = Object.entries(other.fields ?? {});
    if (!roles.some(([, field]) => Object.hasOwn(args, field))) continue;
    for (const [name, field] of roles) args[field] ??= role(other.kind, name);
  }
  return args;
}

// Each form of an entry whose writes depend on another input, with the fact that selects it.
export function formsOf(entry) {
  const chosen = entry.writes?.find((write) => write.by)?.by;
  if (!chosen) return [{ entry, others: [] }];
  return Object.entries(chosen.cases)
    .filter(([, members]) => members && !(members.values && Object.keys(members.values).length === 0))
    .map(([key]) => ({
      entry: {
        ...entry,
        writes: entry.writes
          .filter((w) => !w.by || w.by.cases[key])
          .map((w) => (w.by ? { ...w, ...w.by.cases[key], by: undefined } : w)),
      },
      ...(chosen.input === "@parent"
        ? { others: [], parent: key }
        : { others: [factOf(chosen.input, { value: constantFact(key) })] }),
    }));
}

const factOf = (input, { value, unit }) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
  value,
  unit,
  from,
});

export function factsFor(entry) {
  const [platform, path] = [entry.input.split("/")[0], entry.input.slice(entry.input.indexOf("/") + 1)];
  const own = androidFacts(entry.input) ?? moreFacts(entry);
  if (own) return own.map((fact) => ({ platform, path, from, ...fact }));
  if (!entry.writes) {
    if (entry.part) return [];
    const { value, unit } =
      {
        composeShadow: { value: { offset: { x: -2, y: 1 }, color: rgba, blurRadius: 5 }, unit: "px" },
        cssShadows: { value: [{ x: -2, y: 1, color: rgba, blur: 5 }], unit: "px" },
        attributedShadow: {
          value: { shadowOffset: { width: -2, height: 1 }, shadowColor: rgba, shadowBlurRadius: 5 },
          unit: "dp",
        },
      }[entry.kind] ?? scalar(entry);
    return [{ platform, path, value, unit, from }];
  }
  const whole = entry.writes.every((write) => write.field === undefined && !write.fields);
  if (entry.writes.length === 0) {
    if (Array.isArray(entry.noEffect ?? []))
      return [{ platform, path, value: (entry.noEffect ?? [])[0], from }];
    // Named arguments that draw nothing, with the other required arguments accepted.
    const args = {};
    for (const name of (entry.required ?? []).flat()) args[name] = { value: entry.accepts?.[name]?.[0] ?? null };
    for (const [name, values] of Object.entries(entry.noEffect)) args[name] = { value: values[0] };
    return [{ platform, path, value: args, from }];
  }
  // A call whose constants hold whatever its arguments are.
  const named = entry.writes.filter((write) => !write.always);
  if (!named.length) return [{ platform, path, value: {}, from }];
  const writes = whole
    ? entry.writes.filter((w) => w.kind !== "constant" && w.kind !== "owner")
    : named;
  const facts = (writes.length ? writes : entry.writes).map((write) => {
    if (whole) return { platform, path, ...scalar(write), from };
    return { platform, path, value: argumentsFor(entry, write), ...appleSize(write), from };
  });
  const seen = new Set();
  return facts.filter((fact) => {
    const key = JSON.stringify(fact);
    return !seen.has(key) && seen.add(key);
  });
}

// Facts that an entry's context requires on the same element, such as the Flutter
// `leadingDistribution` that a bare `height` needs.
export function companions(entry) {
  // Inputs a derived value is computed from.
  const parts = [];
  if (entry.first) parts.push(factOf(entry.first, { value: "Inter" }));
  if (entry.surface) parts.push(factOf(entry.surface[0], { value: [255, 255, 255, 255] }), factOf(entry.height, dp(2)));
  const circle = entry.writes?.find((write) => write.kind === "circle");
  if (circle) parts.push(factOf(circle.width, dp(40)), factOf(circle.height, dp(40)));
  for (const [input, value] of appleCompanions(entry)) parts.push(factOf(input, value));
  return (entry.context ?? [])
    .filter((c) => c.when === "missing")
    .flatMap((c) => [c.input].flat())
    .map((input) => factsFor(registry.entries.find((e) => e.input === input))[0])
    .concat(parts);
}

export function sampleRows() {
  const forms = registry.entries.flatMap(formsOf);
  return forms.flatMap(({ entry, others, parent }) =>
    factsFor(entry).map(({ platform, path, value, unit, with: more = [], owner, container, ...own }) => {
      // A side the text direction mirrors needs that direction.
      const direction = entry.writes?.some((w) => (w.mirrored && !w.equal) || w.mirroredValues) ? { direction: "ltr" } : {};
      if (own.direction) direction.direction = own.direction;
      const place = { ...(own.parent ?? parent ? { parent: own.parent ?? parent } : {}), ...(owner ? { owner } : {}), ...(container ? { container } : {}), ...(own.size ? { size: own.size } : {}) };
      const fact = { platform, path, value, unit, from, ...direction, ...place };
      others = [...others, ...more.map((other) => ({ from, ...direction, ...(owner ? { owner } : {}), ...other }))];
      const facts = [...others, ...companions(entry).map((other) => ({ ...direction, ...other })), fact];
      return { facts, entry, others, place, value, unit };
    }),
  );
}

// foldSelection moves the selectedText part onto the element before samples are recorded.
export function sampleTarget(result, on, state) {
  if (on === "selectedText")
    return {
      style: result.style.filter((item) => item.when?.highlight === "selection"),
      unresolvedStyle: result.unresolvedStyle,
    };
  return on || state
    ? result.parts?.find((part) => part.on === on && part.state === state)
    : result;
}

export function samples() {
  const rows = sampleRows();
  const results = convertElements(rows.map(({ facts }) => facts));
  return rows.map(({ entry, others, place, value, unit }, index) => {
    const { style, unresolvedStyle } = sampleTarget(results[index], entry.on);
    return {
      input: entry.input,
      ...(entry.on ? { on: entry.on } : {}),
      ...(others.length ? { with: others.map((o) => [o.platform + "/" + o.path, o.value]) } : {}),
      ...place,
      value: value === undefined ? null : value,
      ...(unit === undefined ? {} : { unit }),
      style: style.map(({ property, value }) => [property, value]),
      unresolved: unresolvedStyle.length,
    };
  });
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const text = JSON.stringify(samples(), null, 1) + "\n";
  if (process.argv.includes("--write")) writeFileSync(SAMPLES, text);
  else if (readFileSync(SAMPLES, "utf8") !== text) {
    console.error("fixtures/native-styles/samples.json is stale; run with --write");
    process.exit(1);
  }
}
