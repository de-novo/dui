import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

test("Vue navigation keeps setup and click-driven pages in the graph input", (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "dui-vue-discovery-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.writeFileSync(path.join(root, "package.json"), "{}");
  const pages = path.join(root, "src/pages");
  fs.mkdirSync(pages, { recursive: true });
  for (const [file, source] of Object.entries({
    index: `<script setup>router.push({name: '/start'})</script><template>Loading</template>`,
    start: `<template><button @click="$router.push('/end')">Continue</button></template>`,
    end: `<script setup>router.replace('/start')</script>`,
    layout: "<template><RouterView /></template>",
  }))
    fs.writeFileSync(path.join(pages, file + ".vue"), source);
  const script = fileURLToPath(new URL("../adapters/vue/discover.mts", import.meta.url));
  const result = JSON.parse(execFileSync(process.execPath, [script, root], { encoding: "utf8" }));
  assert.equal(result.path, "/");
  assert.deepEqual(
    result.scenarios.map((s: { path: string }) => s.path),
    ["/end", "/start"],
  );
  assert.deepEqual(result.screenDiscovery.navigationTargets["/"], {
    source: "src/pages/index.vue",
    to: "/start",
  });
  assert.equal(result.screenDiscovery.redirects, undefined);
  assert.equal(result.screenDiscovery.navigationTargets["/start"].to, "/end");
  assert.equal(result.screenDiscovery.sources["/start"], "src/pages/start.vue");
  assert.equal(result.screenDiscovery.layouts["/layout"].source, "src/pages/layout.vue");
});
