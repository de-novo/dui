// The content inputs that a conversion proves. Each case of fixtures/native-content is a
// widget as an application writes it, the picture facts it gives, and for places inside the
// widget the platform inputs they stand for. An input is proven when the widget converts
// whole, when it converts to something else without that place, and when the look of the
// control draws the difference. `input-proofs.mjs --write` records what the cases give.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { changeRules, contentRule } from "../../adapters/native-map/content-rules.mjs";
import { bindingFor, controlScreen } from "../../adapters/native-map/controls.mjs";
import { callsOn } from "../../adapters/native-map/widget-changes.mjs";
import { holds } from "../../adapters/native-map/rule-conditions.mjs";
import { colorsOf } from "../../adapters/native-map/look-colors.mjs";
import { placesOf, placesOfItems } from "./look-places.mjs";
import { controlOf, lookTables } from "./look-tables.mjs";
import { labelsOf, SILENT } from "./swift-labels.mjs";
import { differences, openReasons, shortForm } from "./model-facts.mjs";

const folder = new URL("../../fixtures/native-content/", import.meta.url);
const tables = lookTables();
const location = { file: "app", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
export function convertWidget(platform, widget) {
  const { node, ...screen } = controlScreen({ platform, ...widget, location }, convert);
  return { ...shortForm(node), ...screen };
}

/** The widget without the value at `path`, such as `arguments/state/arguments/value`, or with
 * another one in its place. */
function without(widget, path, other) {
  const copy = structuredClone(widget);
  const keys = path.split("/");
  const last = keys.pop();
  const holder = keys.reduce((inner, key) => inner?.[key], copy);
  if (!holder || !Object.hasOwn(holder, last)) return;
  if (other !== undefined) holder[last] = other;
  else if (Array.isArray(holder)) holder.splice(Number(last), 1);
  else delete holder[last];
  return copy;
}

// The controls that draw a part of another one around it.
const AROUND = { "list-row": ["list", "list-section"] };
const placesByControl = new Map();
/** The places of a control in a look, with those that the control around it has for it. */
function allPlaces(look, kind) {
  const [found, ...around] = [kind, ...(AROUND[kind] ?? [])].map((one) => controlOf(tables, look, one));
  return found && new Set([...placesOf(found.control), ...around.filter(Boolean).flatMap(({ control }) => [...placesOfItems(control)])]);
}
export function hasPlace([look, kind, place]) {
  // A look draws every control in both schemes, and with the colors of a theme that it uses.
  if (!look || place === "scheme") return true;
  if (place.startsWith("color ")) return colorsOf(look, kind).has(place.slice("color ".length));
  const key = `${look}/${kind}`;
  if (!placesByControl.has(key)) placesByControl.set(key, allPlaces(look, kind));
  const places = placesByControl.get(key);
  // `index-2` is the second of several places that `index` names, and `mark-after-2` is drawn
  // as `mark-after-1` is.
  const first = place.replace(/^(number index)-\d+$/, "$1").replace(/-\d+$/, "-1");
  return Boolean(places) && (place === "kind" || places.has(place) || places.has(first));
}
const inWords = ([look, kind, place]) => (!look ? "child elements" : place === "kind" ? `control ${kind}` : `control ${kind}: ${place}`);

// A whole widget is shown when its look knows the control and has a place for all it is given.
function wholeProof({ control, slots = {}, symbol, image, content }) {
  if (!control) return symbol || image || content ? { where: "child elements" } : { reason: "it shows nothing" };
  const { look, kind, variant, size, state = [], numbers = {} } = control;
  const names = [["variant", variant], ["size", size]].filter(([, name]) => name).map(([field, name]) => `${field} ${name}`);
  const facts = [...names, ...state.map((name) => `state ${name}`), ...Object.keys(numbers).map((name) => `number ${name}`), ...Object.keys(slots).map((name) => `slot ${name}`)];
  const missing = ["kind", ...facts].find((place) => !hasPlace([look, kind, place]));
  if (!missing) return { where: `control ${kind}` };
  if (missing === "kind") return { reason: `the ${look} look has no description of a ${kind}` };
  return { reason: `the ${look} look of a ${kind} has no place for the ${missing}` };
}

/** What one place of a case changes: where it shows, and why it proves nothing if so. A value
 * that is the default of its platform changes nothing by itself: the case names another one
 * (`instead`) that draws something else. */
export function proofOf({ platform, widget, instead, gives }, path) {
  const reason = openReasons(gives)[0];
  if (reason) return { reason };
  if (path === "") return wholeProof(gives);
  const rest = without(widget, path, instead?.[path]);
  if (!rest) return { reason: `the widget has no ${path}` };
  const others = convertWidget(platform, rest);
  if (instead?.[path] !== undefined && openReasons(others)[0]) return { reason: `the other value stays open: ${openReasons(others)[0]}` };
  const changes = [...differences(gives, others)];
  if (!changes.length) return { reason: "it changes nothing" };
  const shown = changes.filter(hasPlace);
  if (shown.length) return { where: [...new Set(shown.map(inWords))].join("; ") };
  const [look, kind] = changes[0];
  if (!hasPlace([look, kind, "kind"])) return { reason: `the ${look} look has no description of a ${kind}` };
  return { reason: `the value reaches the model (${[...new Set(changes.map(inWords))].join("; ")}), but the ${look} look of a ${kind} has no place for it` };
}

// A label that changes no picture, or that says when or where the change happens.
function isQuiet({ platform, widget }, path, label) {
  const change = path === "" ? widget : path.split("/").reduce((inner, key) => inner?.[key], widget);
  if (change.type) {
    const { rule } = contentRule(platform, change.type, label, bindingFor(platform, change.type)?.kind);
    return rule === null || Boolean(rule?.through) || (rule ? !holds(rule, change.arguments) : SILENT.test(label));
  }
  const rules = changeRules(platform);
  const owner = path.split("/").slice(0, -2).reduce((inner, key) => inner?.[key], widget);
  const said = path.includes("modifiers/") ? rules.modifiers?.[change.name] : callsOn(owner?.type, rules)[change.name];
  const when = [...(said?.shown ?? []), ...(said?.silent ?? []), said?.at, said?.named, ...Object.keys(said?.when ?? {})];
  return SILENT.test(label) || label === "animated" || when.includes(label);
}

/** The proof of an input with labels, such as `init(_:value:in:)`, from the places that stand
 * for it (`[case, path]`): each label that shows has to prove itself in one of them. */
export function labelledProof(places, input) {
  for (const label of new Set(labelsOf(input))) {
    const proofs = places
      .filter(([entry, path]) => !isQuiet(entry, path, label))
      .map(([entry, path]) => proofOf(entry, `${path === "" ? "" : `${path}/`}arguments/${label}`));
    if (proofs.length && !proofs.some(({ where }) => where)) return { reason: `${label}: ${proofs[0].reason}` };
  }
  const whole = places.map(([entry, path]) => proofOf(entry, path));
  return whole.find(({ where }) => where) ?? whole[0];
}

export const proofFiles = () => readdirSync(folder).filter((name) => name.endsWith(".json")).sort();
export function readCases(name) {
  const { platform, inventory, cases } = JSON.parse(readFileSync(new URL(name, folder), "utf8"));
  return { inventory, cases: cases.map((entry) => ({ platform, ...entry })) };
}

/** Every input with a case: `platform<TAB>path` to where it shows or why it does not. A case
 * that proves an input of a class also proves that the class is that control. */
export function provenInputs() {
  const places = new Map();
  const add = (key, place) => places.set(key, [...(places.get(key) ?? []), place]);
  for (const { inventory, cases } of proofFiles().map(readCases))
    for (const entry of cases)
      for (const [path, inputs] of Object.entries(entry.proves)) for (const input of inputs) add(`${inventory}\t${input}`, [entry, path]);
  const proven = new Map();
  for (const [key, found] of places) {
    const proof = labelledProof(found, key.split("\t")[1]);
    proven.set(key, proof);
    const { widget, gives } = found[0][0];
    const ofClass = `${key.split("\t")[0]}\t${widget.type}`;
    if (proof.where && gives.control && !places.has(ofClass)) proven.set(ofClass, { where: `control ${gives.control.kind}` });
  }
  return proven;
}

/** A file of cases with each field of a case on its own line. */
function written({ cases, ...head }) {
  const line = (value) => JSON.stringify(value);
  const fields = (entry) => ["widget", "proves", "instead", "gives"].filter((name) => entry[name] !== undefined).map((name) => `      "${name}": ${line(entry[name])}`).join(",\n");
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
