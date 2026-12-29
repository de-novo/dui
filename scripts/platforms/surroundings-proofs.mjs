// The inputs whose meaning comes from what stands around the element, with their proofs. Each
// case of fixtures/native-surroundings gives the facts of an element and those around it. An
// input is proven when the element converts whole, when it converts to something else without
// that input, and when each fact around it is needed: without it the converter says what is
// missing. `surroundings-proofs.mjs --write` records what the cases give.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { convertDrawing } from "./drawing.mjs";

const folder = new URL("../../fixtures/native-surroundings/", import.meta.url);
const from = { syntax: "inline", text: "app", location: { file: "app", line: 1, column: 1, start: 0, end: 1 } };

const reasonsIn = (value) => {
  if (value === null || typeof value !== "object") return [];
  return value.op === "unsupported" ? [value.reason] : Object.values(value).flatMap(reasonsIn);
};

/** The drawing of recorded calls, on a surface of `size`. */
function convertCalls({ platform, facts, size }) {
  if (facts.length === 0) return [];
  let commands;
  try {
    ({ commands } = convertDrawing(facts.map(([path, value]) => ({ platform, path, value })), size));
  } catch (error) {
    // A call without one of its values makes a drawing that the model does not allow.
    return [{ commands: [], open: [error.message] }];
  }
  const open = reasonsIn(commands);
  // As the record holds it, which knows no negative zero.
  return JSON.parse(JSON.stringify([{ commands, ...(open.length ? { open } : {}) }]));
}

/** What an element converts to, in a short form: its declarations and the reasons of the rest.
 * A case with a `size` is a drawing of that size. */
export function convertCase(entry) {
  if (entry.size) return convertCalls(entry);
  const { platform, facts, around = [] } = entry;
  const full = ([path, value, more]) => ({ platform, path, value, from, ...more });
  const short = ({ on, state, style, unresolvedStyle }) => ({
    ...(on ? { on } : {}),
    ...(state ? { state } : {}),
    style: style.map(({ property, value }) => [property, value]),
    ...(unresolvedStyle.length ? { open: unresolvedStyle.map(({ reason }) => reason) } : {}),
  });
  const { parts = [], ...element } = convertElement(facts.map(full), undefined, { around: around.map(full) });
  return [element, ...parts].map(short).filter(({ style, open }) => style.length || open);
}

/** The case without the fact, or the member of its value, at `place` such as `facts/0/1/left`. */
function without(entry, place) {
  const copy = structuredClone(entry);
  const keys = place.split("/");
  const last = keys.pop();
  const holder = keys.reduce((inner, key) => inner?.[key], copy);
  if (!holder || !Object.hasOwn(holder, last)) return;
  if (Array.isArray(holder)) holder.splice(Number(last), 1);
  else delete holder[last];
  return copy;
}

const openIn = (result) => result.flatMap(({ open = [] }) => open)[0];

/** Why a case does not prove the input at one of its places, or nothing when it does. */
export function problemOf(entry, place) {
  const whole = convertCase(entry);
  const reason = openIn(whole);
  if (reason) return reason;
  const rest = without(entry, place);
  if (!rest) return `the case has no ${place}`;
  if (isDeepStrictEqual(convertCase(rest), whole)) return "it changes nothing";
  const idle = (entry.around ?? []).find((_, index) => !openIn(convertCase(without(entry, `around/${index}`))));
  return idle && `nothing is missing without ${idle[0]}`;
}

export const surroundingFiles = () => readdirSync(folder).filter((name) => name.endsWith(".json")).sort();
export const readSurroundings = (name) => JSON.parse(readFileSync(new URL(name, folder), "utf8"));

/** Every input that a case names, as `platform<TAB>input`, to why one of its cases does not
 * prove it. */
export function surroundingProofs() {
  const found = new Map();
  for (const name of surroundingFiles()) {
    const { platform, cases } = readSurroundings(name);
    for (const entry of cases)
      for (const [place, input] of Object.entries(entry.proves)) {
        const key = `${platform}\t${input}`;
        const problem = problemOf({ platform, ...entry }, place);
        if (!found.get(key)) found.set(key, problem);
      }
  }
  return found;
}

function record() {
  for (const name of surroundingFiles()) {
    const { cases, ...head } = readSurroundings(name);
    const line = (entry) => `    ${JSON.stringify({ ...entry, gives: convertCase({ ...head, ...entry }) })}`;
    const start = JSON.stringify(head, null, 2).slice(0, -2);
    writeFileSync(new URL(name, folder), `${start},\n  "cases": [\n${cases.map(line).join(",\n")}\n  ]\n}\n`);
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (process.argv.includes("--write")) record();
  const proofs = [...surroundingProofs()];
  for (const [input, problem] of proofs) if (problem) console.log(`${input}\t${problem}`);
  console.log(`${proofs.length} inputs, ${proofs.filter(([, problem]) => problem).length} not proven`);
}
