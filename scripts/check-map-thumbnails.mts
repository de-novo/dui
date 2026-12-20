// `dui map --capture` writes a thumbnail beside each capture PNG and the archive lists it for the
// map cards (docs/en/web-viewer.md#shared-screen-maps, #350). The GPUI WebAssembly viewer paints
// its cards from the model, so on desktop and mobile viewports it opens every card without loading
// a thumbnail or a capture PNG.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { startDuiOpen, type DuiOpenServer } from "./dui-open.mts";
import { readGpuiState } from "./gpui-probe.mts";
import { viewerShell } from "./verify-gpui-viewer.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-thumbnails-"));
const site = join(stage, "site");
const home = join(stage, "home");
mkdirSync(site);
const pages = Array.from({ length: 16 }, (_, i) => i);
for (const i of pages) {
  writeFileSync(
    join(site, i === 0 ? "index.html" : `p${i}.html`),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Page ${i}</title></head>
<body style="font-family:sans-serif;margin:0"><nav style="padding:12px;background:#1d2330">${pages
      .map(
        (p) =>
          `<a style="color:#fff;margin-right:8px" href="/${p ? `p${p}.html` : ""}">Page ${p}</a>`,
      )
      .join("")}</nav>
<main style="padding:24px"><h1>Page ${i}</h1>${"<p>Orders, stock and prices for this page.</p>".repeat(8)}</main></body></html>`,
  );
}

let server: DuiOpenServer | undefined;
try {
  writeFileSync(join(site, "dui.json"), JSON.stringify({ widths: [1280] }));
  const run = spawnSync(binary, ["map", site, "--build-dir", site, "--capture"], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  assert.equal(run.status, 0, run.stderr.slice(-2000));
  const report = JSON.parse(run.stdout) as {
    output: string;
    thumbnails?: { made: number };
    cells: { image?: string }[];
  };
  const images = report.cells.flatMap((c) => (c.image ? [c.image] : []));
  assert.equal(report.thumbnails?.made, images.length, JSON.stringify(report.thumbnails));
  for (const image of images)
    assert.ok(existsSync(join(report.output, "thumb-" + image)), `thumbnail of ${image}`);

  server = await startDuiOpen(binary, report.output, { ...process.env, HOME: home });
  const url = server.url;

  const html = await (await fetch(url + "/")).text();
  assert.equal(viewerShell(html), "gpui", "dui open must serve the GPUI WebAssembly viewer");
  const runs = (await (await fetch(url + "/archive/runs.json")).json()) as { key: string }[];
  assert.equal(runs.length, 1, JSON.stringify(runs));
  const key = runs[0]!.key;
  const graph = (await (await fetch(`${url}/archive/${key}/graph.json`)).json()) as {
    nodes: { kind: string }[];
    overview?: { image?: string; thumbnail?: string }[];
  };
  const listed = (graph.overview ?? []).filter((item) => item.image);
  assert.ok(listed.length > 0, "overview cards with captures");
  for (const item of listed) {
    assert.equal(item.thumbnail, "thumb-" + item.image, `thumbnail listed for ${item.image}`);
    const res = await fetch(`${url}/archive/${key}/${item.thumbnail}`);
    assert.equal(res.status, 200, `GET ${item.thumbnail}`);
    assert.equal(res.headers.get("content-type"), "image/png");
    const png = Buffer.from(await res.arrayBuffer());
    assert.ok(png.readUInt32BE(16) <= 200, `${item.thumbnail} is ${png.readUInt32BE(16)} px wide`);
  }

  const screens = graph.nodes.filter((n) => n.kind === "screen").length;
  const results: Record<string, unknown> = { thumbnails: listed.length };
  for (const [width, height, label] of [
    [1440, 920, "desktop"],
    [390, 844, "mobile"],
  ] as const) {
    // The launcher fails the page on any PNG request, thumbnails included.
    const { state, overflow } = await readGpuiState(
      url + "/?" + new URLSearchParams({ run: key }),
      (probe) => probe.cards === screens && Number(probe.visible) > 0,
      { width, height },
    );
    assert.equal(overflow, 0, `${label}: horizontal overflow`);
    results[label] = { cards: state.cards, visible: state.visible, painted: state.painted };
  }
  console.log(JSON.stringify({ ok: true, ...results }));
} finally {
  server?.stop();
  rmSync(stage, { recursive: true, force: true });
}
