// The controls that a look draws as another platform does. A look that extends another one
// (`extends` in rules/controls) takes from it what it does not describe itself: without a word, a
// label of UIKit was the label of Flutter. borrowed-controls.json names those that are known, in two
// parts: `proven` ones, with the cases that the platform's own host drew of that kind, and `unchecked`
// ones, which no picture of the platform shows. borrowed-controls.test.mjs fails on any other, and
// --write adds none to those without a picture.
//
//   node scripts/platforms/borrowed-controls.mjs [--write]
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { lookTables } from "./look-tables.mjs";

const at = (relative) => new URL(`../../${relative}`, import.meta.url);
const read = (url) => JSON.parse(readFileSync(url, "utf8"));
const KNOWN = new URL("borrowed-controls.json", import.meta.url);

/// The records in rules/controls/measured of the hosts that draw each look, and the name that their
/// cases give it where a host draws more than one.
const HOSTS = {
  flutter: { records: ["flutter"], named: "material3" },
  compose: { records: ["compose"], named: "compose" },
  "android-material": { records: ["android-material"] },
  "android-material2": { records: ["android-material2"] },
  uikit: { records: ["uikit", "uikit-phone", "ios-panels", "ipad-panels"] },
};

/// Calls `see` with every object in a value.
function each(value, see) {
  if (!value || typeof value !== "object") return;
  if (!Array.isArray(value)) see(value);
  for (const inner of Object.values(value)) each(inner, see);
}

/// The kinds that the converter gives a look: those its bindings name, those that its proofs give,
/// and those that a control of the look is made of.
export function kindsInUse(tables) {
  const used = new Map(Object.keys(tables).map((look) => [look, new Set()]));
  const add = (look, kind) => typeof kind === "string" && used.get(look)?.add(kind);
  for (const { look, ...binding } of Object.values(read(at("rules/controls/bindings.v1.json")).platforms)) each(binding, ({ kind }) => add(look, kind));
  const proofs = at("fixtures/native-content/");
  for (const name of readdirSync(proofs)) for (const { gives } of read(new URL(name, proofs)).cases) each(gives, ({ control }) => control && add(control.look, control.kind));
  for (const [look, { controls }] of Object.entries(tables)) each(controls, ({ use }) => use && add(look, use.kind));
  return used;
}

/// The kinds in use, by look, that only the look it extends describes.
export function borrowedControls(tables = lookTables()) {
  const borrowed = ([look, kinds]) => {
    const base = tables[tables[look].extends];
    return [look, [...kinds].filter((kind) => base?.controls[kind] && !tables[look].controls[kind]).sort()];
  };
  return Object.fromEntries([...kindsInUse(tables)].map(borrowed).filter(([, kinds]) => kinds.length).sort(([one], [other]) => one.localeCompare(other)));
}

/// The cases of a look that its own host drew.
function casesOf(look) {
  const { records = [], named } = HOSTS[look] ?? {};
  // A record lists its cases, or holds them by name.
  const cases = records.flatMap((name) => Object.entries(read(at(`rules/controls/measured/${name}.v1.json`)).cases).map(([id, one]) => ({ id, ...one })));
  return cases.filter((one) => one.look === named);
}

/// The names of the cases that show each kind, as the control itself or inside of it.
function drawnKinds(cases) {
  const drawn = new Map();
  for (const { id, kind, slots } of cases) {
    const kinds = new Set([kind]);
    each(slots, (inner) => typeof inner.kind === "string" && kinds.add(inner.kind));
    for (const one of kinds) drawn.set(one, [...(drawn.get(one) ?? []), id]);
  }
  return drawn;
}

/// The borrowed kinds of each look, apart by whether the look's own host has a picture of them.
export function splitByProof(borrowed = borrowedControls(), cases = casesOf) {
  const split = ([look, kinds]) => {
    const drawn = drawnKinds(cases(look));
    const proven = Object.fromEntries(kinds.filter((kind) => drawn.has(kind)).map((kind) => [kind, drawn.get(kind)]));
    return [look, { proven, unchecked: kinds.filter((kind) => !drawn.has(kind)) }];
  };
  return Object.fromEntries(Object.entries(borrowed).map(split));
}

/// The kinds without a picture that `known` does not name, as `look: kind`.
export function newlyUnchecked(found, known) {
  return Object.entries(found).flatMap(([look, { unchecked }]) => unchecked.filter((kind) => !known[look]?.unchecked.includes(kind)).map((kind) => `${look}: ${kind}`));
}

export const knownBorrowed = () => read(KNOWN);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const found = splitByProof();
  const added = newlyUnchecked(found, knownBorrowed());
  if (added.length) {
    console.error(`No host of the look has a picture of these; draw one there first: ${added.join(", ")}`);
    process.exit(1);
  }
  if (process.argv.includes("--write")) writeFileSync(KNOWN, `${JSON.stringify(found, null, 2)}\n`);
  const tables = lookTables();
  for (const [look, { proven, unchecked }] of Object.entries(found)) {
    console.log(`${look} takes from ${tables[look].extends}: ${Object.keys(proven).length} proven (${Object.keys(proven).join(", ")}), ${unchecked.length} unchecked (${unchecked.join(", ")})`);
  }
}
