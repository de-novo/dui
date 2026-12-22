// One sample fact per registry write, built from the value shape its kind accepts.
// `--write` records what the converter makes of each sample in
// fixtures/native-styles/samples.json. The Rust model test checks every recorded value
// against the model's value rules, and the converter test checks that the file is current.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { convertElement } from "./convert.mjs";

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
      return { value: "Inter" };
    case "quotedText":
      return { value: "en" };
    case "constant":
      return { value: true };
    case "dashes":
      return { value: [2, 1], unit: "dp" };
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
  if (kind === "scale") return { value: name === "x" ? 2 : 3 };
  if (kind === "alignmentPosition") return { value: name === "x" ? -1 : 1 };
  if (kind === "translate") return dp(name === "x" ? 0 : 2);
  return dp(4);
}

// The arguments one write needs, plus those its conditions name.
function argumentsFor(entry, write) {
  const args = {};
  if (write.fields)
    for (const [name, field] of Object.entries(write.fields)) args[field] = role(write.kind, name);
  else {
    // A constant written from an argument takes that argument's sample from its other use.
    const other = entry.writes.find((w) => w.field === write.field && w.kind !== "constant");
    args[write.field] = scalar(write.kind === "constant" && other ? other : write);
  }
  if (write.equal) args[write.equal] = args[write.field];
  if (write.when) args[write.when.field] = { value: write.when.any[0] };
  for (const [name, allowed] of Object.entries(write.needs ?? {})) {
    const source = entry.writes.find((w) => w.field === name);
    args[name] = allowed === true ? scalar(source) : { value: allowed[0] };
  }
  for (const [name, allowed] of Object.entries(entry.accepts ?? {}))
    if (Object.hasOwn(args, name)) args[name] = { ...args[name], value: allowed[0] };
  return args;
}

function factsFor(entry) {
  const [platform, path] = [entry.input.split("/")[0], entry.input.slice(entry.input.indexOf("/") + 1)];
  if (!entry.writes) {
    if (entry.part) return [];
    const { value, unit } =
      {
        composeShadow: { value: { offset: { x: -2, y: 1 }, color: rgba, blurRadius: 5 }, unit: "px" },
        flutterShadows: { value: [{ offset: { dx: -2, dy: 1 }, color: rgba, blurSigma: 2.5 }], unit: "dp" },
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
    for (const name of entry.required ?? []) args[name] = { value: entry.accepts?.[name]?.[0] ?? null };
    for (const [name, values] of Object.entries(entry.noEffect)) args[name] = { value: values[0] };
    return [{ platform, path, value: args, from }];
  }
  const writes = whole
    ? entry.writes.filter((w) => w.kind !== "constant" && w.kind !== "owner")
    : entry.writes;
  const facts = (writes.length ? writes : entry.writes).map((write) => {
    if (whole) return { platform, path, ...scalar(write), from };
    return { platform, path, value: argumentsFor(entry, write), from };
  });
  const seen = new Set();
  return facts.filter((fact) => {
    const key = JSON.stringify(fact);
    return !seen.has(key) && seen.add(key);
  });
}

// Facts that an entry's context requires on the same element, such as the Flutter
// `leadingDistribution` that a bare `height` needs.
function companions(entry) {
  return (entry.context ?? [])
    .filter((c) => c.when === "missing")
    .flatMap((c) => [c.input].flat())
    .map((input) => factsFor(registry.entries.find((e) => e.input === input))[0]);
}

export function samples() {
  return registry.entries.flatMap((entry) =>
    factsFor(entry).map(({ platform, path, value, unit }) => {
      const fact = { platform, path, value, unit, from };
      const { style, unresolvedStyle } = convertElement([...companions(entry), fact]);
      return {
        input: entry.input,
        value: value === undefined ? null : value,
        ...(unit === undefined ? {} : { unit }),
        style: style.map(({ property, value }) => [property, value]),
        unresolved: unresolvedStyle.length,
      };
    }),
  );
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const text = JSON.stringify(samples(), null, 1) + "\n";
  if (process.argv.includes("--write")) writeFileSync(SAMPLES, text);
  else if (readFileSync(SAMPLES, "utf8") !== text) {
    console.error("fixtures/native-styles/samples.json is stale; run with --write");
    process.exit(1);
  }
}
