// The Node tools supply the directory listing and hold the joined tables, so
// that a rule keeps its identity. Rust reads the classes, packages,
// constructors and inherited arguments in them.
import { readFileSync, readdirSync } from "node:fs";
import { call, checkedProject } from "./rust.mts";

const folder = new URL("../../rules/input/content/", import.meta.url);
type Rules = Record<string, any>;
type Catalog = { tables: Rules; index: Rules; platforms: Rules; inputs: any };
const ports = {
  call,
  list: () => readdirSync(folder),
  read: (name: string) => JSON.parse(readFileSync(new URL(name, folder), "utf8")),
  catalog: undefined as Catalog | undefined,
};
const read = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `catalog.${name}`, args, undefined, undefined, ports);
export const conceptTables = (): [string, any][] => read("concepts");
export const catalog: Catalog = read("install");
ports.catalog = catalog;
export const { platforms, inputs } = catalog;

export const changeRules = (p: string) => read("changes", p);
export const themeRules = (p: string) => read("themes", p);
export const lookOf = (p: string) => read("look", p);
export const bindingFor = (p: string, type: string) => read("binding", p, type);
export const nameIn = (p: string, type: string, rules: Rules): string =>
  read("name", p, type, rules);
export const composedRule = (p: string, type: string) => read("composed", p, type);
export const contentRules = (p: string, type: string, kind: string) => read("rules", p, type, kind);
export const contentRule = (p: string, type: string, key: string, kind: string) =>
  read("argument", p, type, key, kind);
