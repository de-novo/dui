// Node keeps the live sets returned to callers. Rust chooses the lookup key,
// loads ancestors in order and assembles queries for the shared palette.
import { readFileSync } from "node:fs";
import { androidLook, call, checkedProject } from "./rust.mts";
const ports = {
  loaded: new Set<string>(),
  sets: new Map<string, Set<string>>(),
  call,
  parse: JSON.parse,
  read: (path: string) => readFileSync(new URL(path, import.meta.url), "utf8"),
  has: (s: Set<string>, name: string) => s.has(name),
  add: (s: Set<string>, name: string) => s.add(name),
  get: (m: Map<string, Set<string>>, key: string) => m.get(key),
  store: (m: Map<string, Set<string>>, key: string, v: Set<string>) => m.set(key, v),
  set: (values: string[]) => new Set(values),
  overflow: (message: string) => {
    throw new RangeError(message);
  },
};
export function colorIn(look: string, name: string, scheme?: string): string | undefined {
  return checkedProject("look_palette_query", "color", look, name, scheme, ports);
}
export function colorsOf(look: string, kind: string, variant?: string | null): Set<string> {
  return checkedProject("look_palette_query", "tokens", look, kind, variant, ports);
}
export function tokens(look: string, names: unknown[], constants?: object) {
  return checkedProject("look_palette_query", "schemes", look, names, constants, ports);
}
if (import.meta.main) androidLook("cli", process.argv);
