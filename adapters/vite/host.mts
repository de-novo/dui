// Hand the project's own Vite the build that dui prepared in `crates/dui/src/host/build.rs`.
// Vite takes its plugins as JavaScript objects, so the two hooks live here.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { assertSupportedViteVersion, resolveViteEntry, viteVersion } from "./module-resolution.mjs";

const request: {
  app: string;
  config: object;
  /** Sources with the state probes in them. An error waits until Vite loads the file. */
  sources: Record<string, { code: string } | { error: string }>;
  offlineFonts?: unknown;
  result: string;
  nitro?: {
    directory: string;
    environment: Record<string, string> | null;
    preload: string | null;
    server: string;
  };
} = JSON.parse(readFileSync(process.argv[2], "utf8"));
const { app, config, nitro } = request;
const entry = resolveViteEntry(app);
assertSupportedViteVersion(viteVersion(app, entry));
const load = (file: string) => import(pathToFileURL(file).href);
const vite = await load(entry);
const sources = new Map(Object.entries(request.sources));

const probes = {
  name: "dui-state-probes",
  enforce: "pre",
  load(id: string) {
    if (id.includes("?") || id.startsWith("\0")) return;
    const source = sources.get(id);
    if (source && "error" in source) throw Error(source.error);
    if (source) return source.code;
    if (id.endsWith(".css") && request.offlineFonts)
      return readFileSync(id, "utf8").replace(/^@import url\("https:[^\n]+$/gm, "");
  },
};

if (nitro) {
  Object.assign(process.env, nitro.environment);
  process.chdir(nitro.directory);
  await (await vite.createBuilder({ ...config, plugins: [probes] })).buildApp();
  if (nitro.preload) await load(nitro.preload);
  // The built server reads its address from the environment and prints the port it chose.
  Object.assign(process.env, { NITRO_HOST: "127.0.0.1", NITRO_PORT: "0" });
  await load(nitro.server);
  process.stdin.resume();
  process.stdin.on("end", () => process.exit(0));
} else {
  let base = "/";
  const report = {
    name: "dui-base",
    configResolved(resolved: { base: string }) {
      base = resolved.base;
    },
  };
  await vite.build({ ...config, plugins: [probes, report] });
  writeFileSync(request.result, JSON.stringify({ base }));
  process.exit(0);
}
