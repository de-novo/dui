// Load installed rule data and supply actual converter callbacks to the
// Rust inventory reporters. Keep Node console and path handling here.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { contentRule, contentRules, inputs } from "./content.mts";
import { bindingFor } from "./controls.mts";
import { iconSymbol } from "./icon-host.mts";
import { motionTable, ruleOf } from "./motion-table.mts";
import { lookTables, provenInputs, SILENT } from "./proof-host.mts";
import { checkedProject } from "./rust.mts";
const read = (name: string) =>
  JSON.parse(readFileSync(new URL("../../rules/" + name + ".v1.json", import.meta.url), "utf8"));
const { reasons, platforms: moving } = read("input/motion-inputs");
const ports = {
  reasons,
  moving,
  gaps: read("input/motion").gaps,
  bindings: read("controls/bindings").platforms,
  tables: lookTables(),
  contentRule,
  contentRules,
  inputs,
  bindingFor,
  iconSymbol,
  motionTable,
  ruleOf,
  silent: SILENT.test,
  proven: provenInputs,
  find: (map: Map<string, unknown>, key: string) => map.get(key),
  typeError: (message: string) => ({ failed: true, error: new TypeError(message) }),
  error: console.error,
};
function project(op: string, a: unknown, b: unknown): any {
  return checkedProject("platform_verdict", op, a, b, undefined, ports);
}
export const verdictOf = (platform: string, path: string) => project("motion", platform, path);
export const verdicts = (rows: string[][], proven = provenInputs()) =>
  project("content", rows, proven);
const program = {
  href: (path: string) => pathToFileURL(path).href,
  readText: (path: string) => readFileSync(path, "utf8"),
  writeText: (path: string, output: string) => writeFileSync(path, output),
  report: (source: string, motion: boolean) => project("report", source, motion),
  table: console.table,
  log: console.log,
  serialize: JSON.stringify,
  exit: (code: number) => {
    process.exitCode = code;
  },
};
export const run = (url: string, motion: boolean): void =>
  checkedProject(
    "live_actions",
    "programs.report",
    [url, motion, process.argv],
    undefined,
    undefined,
    program,
  );
run(import.meta.url, false);
