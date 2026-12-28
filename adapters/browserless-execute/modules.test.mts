// Use the worker bundler's actual import graph. Both TypeScript and JavaScript
// participate in evaluation. Declarations and type-only imports do not.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

const here = path.dirname(fileURLToPath(import.meta.url));
const entries = ["worker.mjs", "server-worker.mjs"];
const modules = readdirSync(here, { recursive: true, encoding: "utf8" })
  .filter(
    (file) =>
      /\.m[jt]s$/.test(file) &&
      !/\.(test|d)\.m[jt]s$/.test(file) &&
      !file.startsWith("test-support"),
  )
  .map((file) => file.split(path.sep).join("/"))
  .sort();
const { inputs } = buildSync({
  absWorkingDir: here,
  entryPoints: entries,
  bundle: true,
  platform: "node",
  format: "esm",
  packages: "external",
  outdir: "unused",
  write: false,
  metafile: true,
}).metafile;

function evaluationOrder(entry: string) {
  const order = new Set<string>();
  const open = new Set<string>();
  function visit(file: string) {
    assert.ok(!open.has(file), `import cycle: ${[...open, file].join(" -> ")}`);
    if (order.has(file)) return;
    open.add(file);
    for (const dependency of inputs[file].imports) {
      if (!dependency.external && dependency.kind === "import-statement") visit(dependency.path);
    }
    open.delete(file);
    order.add(file);
  }
  visit(entry);
  return [...order];
}

test("the worker modules have no import cycle and none is left out", () => {
  const reached = new Set(entries.flatMap(evaluationOrder));
  assert.deepEqual(
    modules.filter((file) => !reached.has(file)),
    [],
  );
});

test("the heap hook is captured before the document of the sandbox exists", () => {
  const order = evaluationOrder("worker.mjs");
  const memory = order.indexOf("host/memory.mjs");
  assert.ok(memory >= 0 && memory < order.indexOf("host/sandbox.mjs"));
});

test("only the entry waits at the top level", () => {
  const waiting = modules.filter((file) =>
    /^(?:await |(?:const|let) [^=\n]+ = await )/m.test(readFileSync(path.join(here, file), "utf8")),
  );
  assert.deepEqual(waiting, [...entries].sort());
});
