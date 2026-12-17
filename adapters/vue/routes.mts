// The generated name binds a component file. Only the declared URL identifies a screen.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

export type RouteFact = { name: string; path: string; file?: string };

function isConcrete(path: string): boolean {
  return (
    !path.startsWith("//") &&
    !path.includes("\\") &&
    !path.includes("?") &&
    !path.includes("#") &&
    !path.split("/").some((part) => part === ".." || part === ".") &&
    !path.includes("[") &&
    !path.includes(":") &&
    !path.includes("*")
  );
}

function routeFileForName(name: string): string | undefined {
  if (name === "/") return "src/pages/index.vue";
  const clean = name.replace(/\/+$/, "");
  const parts = clean.split("/").filter(Boolean);
  if (!parts.length || parts.some((part) => part === ".." || part === "." || part.includes("\\")))
    return undefined;
  const last = parts.at(-1)!;
  const directory = parts.slice(0, -1).join("/");
  const base = directory ? `src/pages/${directory}` : "src/pages";
  if (last === "index") return `${base}/index.vue`;
  if (name.endsWith("/")) return `${base}/${last}/index.vue`;
  return `${base}/${last}.vue`;
}

export function generatedRoutes(app: string) {
  const typeFile = ["src/types/route-map.d.ts", "src/route-map.d.ts", "route-map.d.ts"].find(
    (candidate) => existsSync(join(app, candidate)),
  );
  const facts: RouteFact[] = [];
  if (typeFile) {
    const source = readFileSync(join(app, typeFile), "utf8");
    const named = source.match(/export\s+interface\s+RouteNamedMap\s*\{([\s\S]*?)\n\s*\}/);
    const body = named?.[1] ?? "";
    const routePattern =
      /["'](\/[^"']*)["']:\s*RouteRecordInfo<\s*["']\/[^"']*["'],\s*["'](\/[^"']*)["']/gs;
    for (const match of body.matchAll(routePattern)) facts.push({ name: match[1], path: match[2] });
    const filesByName = new Map<string, Set<string>>();
    const filePattern =
      /["']((?:src\/)?pages\/[^"']+\.vue)["']:\s*\{\s*routes:\s*([\s\S]*?)\n\s*views:/g;
    for (const match of source.matchAll(filePattern)) {
      if (match[1].includes("\\") || match[1].split("/").includes("..")) continue;
      for (const [, name] of match[2].matchAll(/["'](\/[^"']*)["']/g)) {
        const pages = filesByName.get(name) ?? new Set<string>();
        pages.add(match[1]);
        filesByName.set(name, pages);
      }
    }
    for (const fact of facts) {
      // Layouts can list descendants too. Prefer an exact file binding and
      // never pick the first of several unrelated files by declaration order.
      const pages = filesByName.get(fact.name);
      const expected = routeFileForName(fact.name);
      if (!pages || (expected && pages.has(expected))) fact.file = expected;
      else if (pages.size === 1) fact.file = pages.values().next().value;
    }
  }
  return { typeFile, facts };
}

export function screenRoutes(facts: RouteFact[]) {
  const byPath = new Map<string, RouteFact>();
  const unresolved = new Set<string>();
  for (const fact of facts) {
    const { path } = fact;
    if (!isConcrete(path) || unresolved.has(path)) {
      unresolved.add(path);
      continue;
    }
    const existing = byPath.get(path);
    if (!existing) {
      byPath.set(path, fact);
      continue;
    }
    // A parent and its index can declare one URL. The leaf component
    // already includes its parent. Unrelated records cannot prove a winner.
    if (existing.name + "/" === fact.name) byPath.set(path, fact);
    else if (fact.name + "/" !== existing.name) {
      byPath.delete(path);
      unresolved.add(path);
    }
  }
  return { byPath, unresolved };
}
