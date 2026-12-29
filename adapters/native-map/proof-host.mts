// File access, JS identity, native Map/Set and iterator interfaces for the
// installed content proof callers. Rust owns the case and look rules.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { bindingFor, content } from "./content-host.mts";
import { checkedProject } from "./rust.mts";
export const proofPorts = {
  changeRules: (platform: string) => content("catalog.changes", platform),
  contentRule: (...args: unknown[]) => content("catalog.argument", ...args),
  bindingFor,
  controlScreen: (...args: unknown[]) => content("screen.screen", ...args),
  callRule: (...args: unknown[]) => content("tree.call", ...args),
  holds: (rule: object, given: object) => content("widgets.holds", rule, given),
  colorsOf: (...args: unknown[]) => content("looks.tokens", ...args),
  fixtures: new URL("../../fixtures/native-content/", import.meta.url),
  controls: new URL("../../rules/controls/", import.meta.url),
  list: (folder: URL) => readdirSync(folder),
  read: (folder: URL, file: string) => JSON.parse(readFileSync(new URL(file, folder), "utf8")),
  write: (folder: URL, file: string, value: string) => writeFileSync(new URL(file, folder), value),
  sort: (names: string[]) => names.sort(),
  same: isDeepStrictEqual,
  clone: structuredClone,
  serialize: JSON.stringify,
  print: console.log,
  map: () => new Map(),
  put: (m: Map<unknown, unknown>, k: unknown, v: unknown) => m.set(k, v),
  find: (m: Map<unknown, unknown>, k: unknown) => m.get(k),
  drop: (m: Map<unknown, unknown>, k: unknown) => m.delete(k),
  has: (s: Set<unknown>, k: unknown) => s.has(k),
  values: (m: Map<unknown, unknown>) => [...m.values()],
  join: (items: unknown[], sep: string) => items.join(sep),
  splice: (items: unknown[], key: string) => items.splice(Number(key), 1),
  remove: (value: Record<string, unknown>, key: string) => delete value[key],
  empty: () => ({ style: [], unresolvedStyle: [] }),
  location: { file: "app", line: 1, column: 1 },
  cache: {},
  tables: undefined as unknown,
};
function project(op: string, a?: unknown, b?: unknown, c?: unknown): any {
  return checkedProject("content_proofs", op, a, b, c, proofPorts);
}
export const lookTables = () => project("tables");
proofPorts.tables = lookTables();
export const controlOf = (tables: object, look: string, kind: string) =>
  project("control", tables, look, kind);
export const placesOfItems = (control: object) => new Set<string>(project("itemPlaces", control));
type Widget = { type: string; arguments?: object; facts?: object[] };
type ShortChild = string | ShortNode;
type ShortNode = {
  tag: string;
  control?: { kind: string; state?: string[]; parts?: object[] };
  slots?: Record<string, ShortChild[]>;
  symbol?: string;
  image?: string;
  style?: Record<string, unknown>;
  content?: ShortChild[];
  open?: string[];
};

export const convertWidget = (
  platform: string,
  widget: Widget,
): ShortNode & { textSelection?: object } =>
  project("widget", platform, widget);
export const proofOf = (entry: object, path: string) => project("proof", entry, path);
export const proofFiles = (): string[] => project("files");
export const readCases = (name: string) => project("cases", name);
export const provenInputs = () => project("proven");
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  project("run", process.argv.includes("--write"));
