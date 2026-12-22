// The content inputs that a conversion proves. Each case of fixtures/native-content is a
// widget as an application writes it, the picture facts it gives, and for places inside the
// widget the platform inputs they stand for. An input is proven when the widget converts
// whole, when it converts to something else without that place, and when the look of the
// control draws the difference. `input-proofs.mjs --write` records what the cases give.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { controlTree } from "../../adapters/native-map/controls.mjs";
import { placesOf } from "./look-places.mjs";
import { controlOf, lookTables } from "./look-tables.mjs";
import { differences, openReasons, shortForm } from "./model-facts.mjs";

const folder = new URL("../../fixtures/native-content/", import.meta.url);
const tables = lookTables();
const location = { file: "app", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
export const convertWidget = (platform, widget) => shortForm(controlTree({ platform, ...widget, location }, convert));

/** The widget without the value at `path`, such as `arguments/state/arguments/value`. */
function without(widget, path) {
  const copy = structuredClone(widget);
  const keys = path.split("/");
  const last = keys.pop();
  const holder = keys.reduce((inner, key) => inner?.[key], copy);
  if (!holder || !Object.hasOwn(holder, last)) return;
  if (Array.isArray(holder)) holder.splice(Number(last), 1);
  else delete holder[last];
  return copy;
}

const placesByControl = new Map();
function hasPlace([look, kind, place]) {
  if (!look) return true;
  const key = `${look}/${kind}`;
  if (!placesByControl.has(key)) {
    const found = controlOf(tables, look, kind);
    placesByControl.set(key, found && placesOf(found.control));
  }
  const places = placesByControl.get(key);
  return Boolean(places) && (place === "kind" || places.has(place));
}
const inWords = ([look, kind, place]) => (!look ? "child elements" : place === "kind" ? `control ${kind}` : `control ${kind}: ${place}`);

/** What one place of a case changes: where it shows, and why it proves nothing if so. */
export function proofOf({ platform, widget, gives }, path) {
  const reason = openReasons(gives)[0];
  if (reason) return { reason };
  if (path === "") {
    const { look, kind, variant, size } = gives.control ?? {};
    if (!gives.control) return gives.symbol || gives.image || gives.content ? { where: "child elements" } : { reason: "it shows nothing" };
    const named = [["variant", variant], ["size", size]].filter(([, name]) => name).map(([field, name]) => `${field} ${name}`);
    const missing = ["kind", ...named].find((place) => !hasPlace([look, kind, place]));
    if (!missing) return { where: `control ${kind}` };
    return { reason: `the ${look} look has no description of a ${kind}` + (missing === "kind" ? "" : ` with the ${missing}`) };
  }
  const rest = without(widget, path);
  if (!rest) return { reason: `the widget has no ${path}` };
  const changes = [...differences(gives, convertWidget(platform, rest))];
  if (!changes.length) return { reason: "it changes nothing" };
  const shown = changes.filter(hasPlace);
  if (shown.length) return { where: [...new Set(shown.map(inWords))].join("; ") };
  const [look, kind] = changes[0];
  if (!hasPlace([look, kind, "kind"])) return { reason: `the ${look} look has no description of a ${kind}` };
  return { reason: `the value reaches the model (${[...new Set(changes.map(inWords))].join("; ")}), but the ${look} look of a ${kind} has no place for it` };
}

export const proofFiles = () => readdirSync(folder).filter((name) => name.endsWith(".json")).sort();
export function readCases(name) {
  const { platform, inventory, cases } = JSON.parse(readFileSync(new URL(name, folder), "utf8"));
  return { inventory, cases: cases.map((entry) => ({ platform, ...entry })) };
}

/** Every input with a case: `platform<TAB>path` to where it shows or why it does not. */
export function provenInputs() {
  const proven = new Map();
  for (const { inventory, cases } of proofFiles().map(readCases))
    for (const entry of cases)
      for (const [path, inputs] of Object.entries(entry.proves)) {
        const proof = proofOf(entry, path);
        for (const input of inputs) {
          const key = `${inventory}\t${input}`;
          if (!proven.get(key)?.where) proven.set(key, proof);
        }
      }
  return proven;
}

/** A file of cases with each field of a case on its own line. */
function written({ cases, ...head }) {
  const line = (value) => JSON.stringify(value);
  const fields = (entry) => ["widget", "proves", "gives"].map((name) => `      "${name}": ${line(entry[name])}`).join(",\n");
  const body = cases.map((entry) => `    {\n${fields(entry)}\n    }`).join(",\n");
  return `${line(head).slice(0, -1).replace(/^\{/, "{\n  ")},\n  "cases": [\n${body}\n  ]\n}\n`;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const write = process.argv.includes("--write");
  for (const name of proofFiles()) {
    const file = JSON.parse(readFileSync(new URL(name, folder), "utf8"));
    const given = file.cases.map(({ gives }) => gives);
    for (const entry of file.cases) entry.gives = convertWidget(file.platform, entry.widget);
    if (write) writeFileSync(new URL(name, folder), written(file));
    const changed = file.cases.filter(({ gives }, index) => !isDeepStrictEqual(gives, given[index])).length;
    console.log(`${name}: ${file.cases.length} cases, ${changed} ${write ? "written anew" : "give something else"}`);
  }
}
