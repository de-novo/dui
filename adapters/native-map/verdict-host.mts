// Bind Node I/O and live converter functions. Rust loads the inventories,
// evaluates proofs and controls output order and exit status.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { contentRule, contentRules, inputs } from "./content.mts";
import { bindingFor } from "./controls.mts";
import { content } from "./content-host.mts";
import { motionTable, ruleOf } from "./motion-facts.mts";
import { lookTables, provenInputs, SILENT } from "./proof-host.mts";
import { checkedProject } from "./rust.mts";
const ports = {
  read: (file: string) => JSON.parse(readFileSync(new URL(file, import.meta.url), "utf8")),
  lookTables,
  readInput: (path: string) => readFileSync(path, "utf8"),
  write: writeFileSync,
  table: console.table,
  print: console.log,
  serialize: JSON.stringify,
  process,
  contentRule,
  contentRules,
  inputs,
  bindingFor,
  iconSymbol: (...args: unknown[]) => content("icons.iconSymbol", ...args),
  motionTable,
  ruleOf,
  silent: SILENT.test,
  proven: provenInputs,
  find: (map: Map<string, unknown>, key: string) => map.get(key),
  typeError: (message: string) => ({ failed: true, error: new TypeError(message) }),
  error: console.error,
};
function project(op: string, a?: unknown, b?: unknown): any {
  return checkedProject("platform_verdict", op, a, b, undefined, ports);
}
project("install");
export const verdictOf = (platform: string, path: string) => project("motion", platform, path);
export const verdicts = (rows: string[][], proven?: ReturnType<typeof provenInputs>) =>
  project("content", rows, proven);
export function run(url: string, motion: boolean) {
  if (!process.argv[1] || pathToFileURL(process.argv[1]).href !== url) return;
  project("run", motion);
}
run(import.meta.url, false);
