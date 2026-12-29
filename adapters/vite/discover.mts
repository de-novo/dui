// Parse the sources that dui names with the parser of the project's Vite, and read which
// dev-server features its configuration adds. `crates/dui/src/vite_routes` selects the files and
// reads the routes from the nodes. No application module is imported.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolveViteEntry } from "./module-resolution.mjs";
import { createTypeScriptParser, flatten, type Parser } from "./parser.mjs";

const [requestFile, replyFile] = process.argv.slice(2);
const { app, sources, fields } = JSON.parse(readFileSync(requestFile, "utf8")) as {
  app: string;
  sources: { file: string; path: string; nodes: boolean }[];
  fields: Record<string, string[]>;
};
const vite = await import(pathToFileURL(resolveViteEntry(app)).href);

const estree: Parser = {
  parse(file, text, nodes) {
    const { program, errors } = vite.parseSync(file, text);
    if (errors.length || !nodes) return { invalid: errors.length > 0 };
    return flatten(program.body, (node) =>
      Object.entries(node).filter(([key]) => key !== "start" && key !== "end" && key !== "raw"),
    );
  },
  close() {},
};

async function devServer() {
  try {
    const loaded = await vite.loadConfigFromFile(
      { command: "serve", mode: "development", isSsrBuild: false, isPreview: false },
      undefined,
      app,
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

// Vite 7 has no parser API. The project's official TypeScript parses instead.
const parser =
  typeof vite.parseSync === "function" ? estree : await createTypeScriptParser(fields);
let files;
try {
  files = sources.map(({ file, path, nodes }) =>
    parser.parse(file, readFileSync(path, "utf8"), nodes),
  );
} finally {
  parser.close();
}
writeFileSync(replyFile, JSON.stringify({ files, devServer: await devServer() }));
