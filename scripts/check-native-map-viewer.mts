import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { decodeOverview } from "./lib/overview.ts";
import { startDuiOpen } from "./dui-open.mts";
import { gpuiViewports, openGpuiMap } from "./verify-gpui-viewer.mts";

export async function verifyNativeMapViewer(archiveDir: string) {
  const { screens, screenDiscovery } = decodeOverview(
    JSON.parse(readFileSync(join(archiveDir, "graph.json"), "utf8")),
  );
  assert(screenDiscovery, "Expected source discovery metadata");
  const binary = process.env.DUI_BIN || resolve(import.meta.dirname, "../target/debug/dui");
  const viewer = await startDuiOpen(binary, resolve(archiveDir));
  try {
    const runs = (await (await fetch(`${viewer.url}/archive/runs.json`)).json()) as {
      key: string;
    }[];
    assert.ok(runs[0]?.key, "Expected a run in /archive/runs.json");
    const query = new URLSearchParams({ run: runs[0].key, uiLang: "en" });
    const served = (await (await fetch(`${viewer.url}/archive/graph.json?${query}`)).json()) as {
      screenDiscovery?: { limitations?: string[] };
    };
    assert.deepEqual(served.screenDiscovery?.limitations ?? [], screenDiscovery.limitations);
    for (const viewport of gpuiViewports)
      await openGpuiMap(`${viewer.url}/?${query}`, viewport, screens.length);
  } finally {
    viewer.stop();
  }
}

if (import.meta.main) {
  assert(process.argv.length > 2, "Pass a source-only native map archive directory");
  for (const archiveDir of process.argv.slice(2)) {
    await verifyNativeMapViewer(archiveDir);
    console.log("Verified native map in desktop and mobile Chromium:", archiveDir);
  }
}
