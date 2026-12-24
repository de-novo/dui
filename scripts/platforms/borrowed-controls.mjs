// The controls that a look draws as another platform does. A look that extends another one
// (`extends` in rules/controls) takes from it what it does not describe itself: without a word, a
// label of UIKit was the label of Flutter. borrowed-controls.json names those that are known, each of
// them still to be measured; borrowed-controls.test.mjs fails on any other.
//
//   node scripts/platforms/borrowed-controls.mjs [--write]
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { lookTables } from "./look-tables.mjs";

const at = (relative) => new URL(`../../${relative}`, import.meta.url);
const read = (url) => JSON.parse(readFileSync(url, "utf8"));
const KNOWN = new URL("borrowed-controls.json", import.meta.url);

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

export const knownBorrowed = () => read(KNOWN);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const found = borrowedControls();
  if (process.argv.includes("--write")) writeFileSync(KNOWN, `${JSON.stringify(found, null, 2)}\n`);
  const tables = lookTables();
  for (const [look, kinds] of Object.entries(found)) console.log(`${look} takes ${kinds.length} from ${tables[look].extends}: ${kinds.join(", ")}`);
}
