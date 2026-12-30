// Parse the sources that dui names with the parser of the project's Vite, and read which
// dev-server features its configuration adds. `crates/dui/src/vite_routes` selects the files and
// reads the routes from the nodes. No application module is imported.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

const [requestFile, replyFile] = process.argv.slice(2);
const request = JSON.parse(readFileSync(requestFile, "utf8")) as {
  app: string;
  /** The manifest from which the project resolves `vite`. */
  vite: string;
  sources: { file: string; path: string; nodes: boolean }[];
};
const vite = await import(pathToFileURL(createRequire(request.vite).resolve("vite")).href);

/** List nodes in visit order. A number refers to a node by its index; other numbers are dropped. */
function parse({ file, path, nodes: wanted }: (typeof request.sources)[number]) {
  const { program, errors } = vite.parseSync(file, readFileSync(path, "utf8"));
  if (errors.length || !wanted) return { invalid: errors.length > 0 };
  const nodes: Record<string, unknown>[] = [];
  const put = (value: unknown): unknown => {
    // Unpaired surrogates are not valid JSON text for the reader.
    if (typeof value === "string") return value.replace(/\p{Surrogate}/gu, "\ufffd");
    if (typeof value === "boolean" || value === null) return value;
    if (typeof value !== "object") return undefined;
    if (Array.isArray(value)) return value.map(put);
    const node: Record<string, unknown> = {};
    const index = nodes.push(node) - 1;
    for (const [name, field] of Object.entries(value))
      if (name !== "start" && name !== "end" && name !== "raw") node[name] = put(field);
    return index;
  };
  return { invalid: false, body: put(program.body), nodes };
}

async function devServer() {
  try {
    const loaded = await vite.loadConfigFromFile(
      { command: "serve", mode: "development", isSsrBuild: false, isPreview: false },
      undefined,
      request.app,
      "silent",
    );
    // A plugin entry may be a promise or a nested list.
    const settle = async (item: unknown): Promise<unknown[]> => {
      const value = await item;
      return Array.isArray(value) ? (await Promise.all(value.map(settle))).flat() : [value];
    };
    const plugins = (await settle(loaded?.config.plugins ?? [])) as {
      name?: unknown;
      configureServer?: unknown;
    }[];
    return {
      plugins: plugins
        .filter((plugin) => plugin?.configureServer)
        .map((plugin) => String(plugin.name ?? "unnamed plugin")),
      proxy: Object.keys(loaded?.config.server?.proxy ?? {}),
    };
  } catch {
    return undefined;
  }
}

// Vite 7 has no parser. Without an answer dui asks the project's official TypeScript.
const files = typeof vite.parseSync === "function" ? request.sources.map(parse) : undefined;
writeFileSync(replyFile, JSON.stringify({ files, devServer: await devServer() }));
