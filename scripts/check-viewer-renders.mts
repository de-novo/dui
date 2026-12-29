// Verify the GPUI WebAssembly viewer served by `dui open --no-open` renders a 24-page
// map with dialogs and a page of deeply nested elements, and paints non-blank canvas frames
// without errors.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { startDuiOpen } from "./dui-open.mts";
import { gpuiViewports, openGpuiMap } from "./verify-gpui-viewer.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-viewer-renders-"));
const home = join(stage, "home");

async function verifyRenders(output: string) {
  const server = await startDuiOpen(binary, output, { ...process.env, HOME: home });
  try {
    const { state } = await openGpuiMap(server.url, gpuiViewports[0]);
    console.log(JSON.stringify({ ok: true, cards: state.cards, visible: state.visible }));
  } finally {
    server.stop();
  }
}

function outputOf(run: { stdout: string; stderr: string }): string {
  const mapped = JSON.parse(run.stdout) as { output?: string };
  assert.ok(mapped.output, `dui map produced a run: ${run.stderr}`);
  return mapped.output;
}

const site = join(stage, "site");
mkdirSync(site);
const pages = Array.from({ length: 24 }, (_, i) => i);
for (const i of pages) {
  writeFileSync(
    join(site, i === 0 ? "index.html" : `p${i}.html`),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Page ${i}</title></head><body>
<header><button type="button" aria-haspopup="dialog" onclick="profile.showModal()">Profile</button></header>
<nav>${pages.map((p) => `<a href="/p${p}.html">Page ${p}</a>`).join(" ")}</nav>
<main><h1>Page ${i}</h1><button type="button" aria-haspopup="dialog" onclick="create.showModal()">Create item ${i}</button></main>
<dialog id="profile" aria-label="Profile" style="width:420px;height:220px"><h2>Profile</h2></dialog>
<dialog id="create" aria-label="Create item ${i}" style="width:420px;height:220px"><h2>Create item ${i}</h2></dialog>
</body></html>`,
  );
}
try {
  // Exit 5 is fine here: the map only needs to exist.
  const run = spawnSync(binary, ["map", site, "--build-dir", site, "--capture"], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  assert.ok(run.status === 0 || run.status === 5, run.stderr);
  await verifyRenders(outputOf(run));

  // Real pages nest this deep, and the viewer lays them out with one call inside another.
  const depth = 50;
  const deep = join(stage, "deep");
  mkdirSync(deep);
  writeFileSync(
    join(deep, "index.html"),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Deep</title></head><body>
${'<div style="display:flex">'.repeat(depth)}deep${"</div>".repeat(depth)}</body></html>`,
  );
  const nested = spawnSync(binary, ["map", deep], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  await verifyRenders(outputOf(nested));
} finally {
  rmSync(stage, { recursive: true, force: true });
}
