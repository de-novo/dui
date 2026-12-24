import { createHash } from "node:crypto";
// Bake the default install ref into the static HTML before uploading Pages.
import { verifyStateBytes } from "./lib/pagesStateModels.ts";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const target = process.argv[2];
assert.ok(target, "Pass a fresh output directory");
const sourceOnly = process.argv[3] === "--source-only";
assert.equal(process.argv.length, sourceOnly ? 4 : 3, "Unexpected staging arguments");
const installRef = execFileSync("sh", ["scripts/install", "--print-ref"], {
  encoding: "utf8",
}).trim();
const destination = resolve(target);
mkdirSync(destination, { recursive: true });
assert.equal(readdirSync(destination).length, 0, "Pages destination must be empty");
// `npm run build:site` writes the pages; `build:pages-demo` writes the demo beside them.
cpSync("site/dist", destination, { recursive: true });
if (!sourceOnly) {
  cpSync("site/demo", join(destination, "demo"), { recursive: true });
  const archive = join(destination, "demo/archive");
  const runs = JSON.parse(readFileSync(join(archive, "runs.json"), "utf8"));
  assert(Array.isArray(runs) && runs.length > 0, "Expected a nonempty Pages manifest");
  for (const { key, captureOnly, comparisonOnly } of runs) {
    if (captureOnly || comparisonOnly) continue;
    const dir = join(archive, key);
    const graph = JSON.parse(readFileSync(join(dir, "graph.json"), "utf8"));
    for (const viewport of graph.viewportModels ?? []) {
      const seen = new Set();
      for (const entry of viewport.stateModels ?? []) {
        const id = JSON.stringify([entry.state, entry.screenId]);
        assert(!seen.has(id), "Duplicate state entry");
        seen.add(id);
        const name =
          "state-" + viewport.width + "-" + createHash("sha256").update(id).digest("hex") + ".json";
        assert.equal(entry.expandedModel, name);
        const { screens } = JSON.parse(readFileSync(join(dir, "source-model.json"), "utf8"));
        const screen = screens.find((s: { id: string }) => s.id === entry.screenId);
        assert(screen, "Missing state screen");
        verifyStateBytes(screen, readFileSync(join(dir, name)), entry.sha256);
      }
    }
  }
}
copyFileSync("scripts/install", join(destination, "install"));
for (const name of readdirSync(destination).filter((file) => file.endsWith(".html"))) {
  const path = join(destination, name);
  let html = readFileSync(path, "utf8");
  html = html.replace(
    /(data-install-guide\s+href="[^"]+\/blob\/)main(\/README\.md")/,
    `$1${installRef}$2`,
  );
  const marker = "data-install-ref>main</span>";
  assert.equal(html.split(marker).length, 2, `${name} needs one default install ref`);
  writeFileSync(path, html.replace(marker, `data-install-ref>${installRef}</span>`));
}
console.log("Pages install ref:", installRef);
