// The Node generator owns file access and the live Set returned to callers.
// Rust resolves inherited tables and follows text, control and color references.
import { readFileSync } from "node:fs";
import { call } from "./rust.mts";

const loaded = new Set<string>();
function load(look: string) {
  if (loaded.has(look)) return;
  const file = new URL(`../../rules/controls/${look}.v1.json`, import.meta.url);
  const parent = call({
    palette: { op: "register", look },
    value: JSON.parse(readFileSync(file, "utf8")),
  });
  if (parent) load(parent);
  loaded.add(look);
}

export function colorIn(look: string, name: string, scheme?: string): string | undefined {
  load(look);
  return (
    call({ palette: { op: "color", look, name: String(name), dark: scheme === "dark" } }) ??
    undefined
  );
}

const found = new Map<string, Set<string>>();
export function colorsOf(look: string, kind: string, variant?: string | null) {
  const key = `${look}/${kind}/${variant}`;
  const cached = found.get(key);
  if (cached) return cached;
  load(look);
  const palette = {
    op: "tokens",
    look,
    kind: String(kind),
    filtered: variant !== undefined,
    variant,
  };
  const colors = new Set<string>(call({ palette }));
  found.set(key, colors);
  return colors;
}

export function tokens(look: string, names: unknown[], constants?: object) {
  load(look);
  return call({
    palette: {
      op: "schemes",
      look,
      names: names.filter((name) => typeof name === "string"),
      constants,
    },
  });
}
