// Check the first fit without touching the map. Input can wake a stalled card.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import type { ChromiumPage } from "./chromium-page.mts";
import { startDuiOpen } from "./dui-open.mts";
import { gpuiViewports, withGpuiChromium } from "./verify-gpui-viewer.mts";

// Stay below the viewer's memory limit even with the whole map in view.
const screens = 8;
// At this fit, rounding the edges of a card used to make its whole picture
// look incomplete. Exercise the fractional scale on the very first paint.
const viewport = { ...gpuiViewports[0], height: 900 };
const quietMs = 3000;
const started = performance.now();
const binary = resolve(process.env.DUI_BIN ?? "target/debug/dui");
const stage = mkdtempSync(join(tmpdir(), "dui-rest-"));
const env = { ...process.env, HOME: stage, DUI_VIEWER: "gpui", DUI_OFFLINE: "1" };

function archive() {
  const site = join(stage, "dist");
  mkdirSync(site);
  for (const image of ["tea.svg", "rice.svg"])
    copyFileSync(join("examples/locale-products/public", image), join(site, image));
  const pages = Array.from({ length: screens }, (_, i) => (i ? `order-${i}.html` : "index.html"));
  const notes =
    "Leave the order at the reception desk. Please keep the tea away from sunlight and store the rice in a cool, dry place. ";
  for (const [i, file] of pages.entries()) {
    const bars = Array.from(
      { length: 40 },
      (_, k) =>
        `<span style="width:6px;height:${((k * 37 + i * 7) % 70) + 10}px;background:teal;transform:rotate(4deg)"></span>`,
    );
    writeFileSync(
      join(site, file),
      `<!doctype html><html lang="en"><head><title>Order ${i}</title></head>
<body><nav><a href="/${pages[(i + 1) % screens]}">Next order</a></nav>
<main><h1>Order ${i}</h1><img width="160" height="120" src="/${i % 2 ? "tea" : "rice"}.svg" alt="Product">
<svg width="280" height="100" viewBox="0 0 280 100"><path d="M0 85 L70 45 L140 ${20 + i} L210 60 L280 10" fill="none" stroke="teal" stroke-width="5"/></svg>
<div style="display:flex;gap:2px;height:86px;align-items:end">${bars.join("")}</div>
<p style="transform:rotate(-1deg)">${notes.repeat(12)}</p></main>
<script>document.querySelector("h1").textContent += " · packed";</script></body></html>`,
    );
  }
  const run = (args: string[]) =>
    JSON.parse(
      execFileSync(binary, args, {
        env,
        encoding: "utf8",
        timeout: Math.max(1, Math.floor(started + 35000 - performance.now())),
      }),
    );
  const { output }: { output: string } = run(["map", site]);
  const expanded = join(output, "expanded-model.json");
  const report = run([
    "expand",
    "--all-screens",
    join(output, "source-model.json"),
    "--width",
    "1440",
    "--height",
    "920",
    "--out",
    expanded,
    "--execute",
  ]);
  assert.equal(report.execution?.executed, screens, JSON.stringify(report));
  assert.equal(report.execution.staticFallback, 0);
  // Use the live model envelope so GPUI draws waiting cards one at a time. Plain
  // archive models lay out eagerly. This small fixture keeps its styles inline.
  const model = JSON.parse(readFileSync(expanded, "utf8"));
  assert.equal(model.components.length, screens);
  for (const component of model.components) {
    const tree = JSON.stringify(component.root);
    assert.match(tree, /· packed/, component.id);
    assert.match(tree, /"assetSrc"/, component.id);
    assert.match(tree, /"tag":"path"/, component.id);
  }
  writeFileSync(expanded, JSON.stringify({ model, sharedStyles: { declarations: [], lists: [] } }));
  return output;
}

// Installed before the viewer loads. Count requests, even ones cancelled before delivery.
// On software-only runners GPUI can use WebGL2 instead of a WebGPU queue.
function countFrames() {
  const counts = { frames: 0, submits: 0, draws: 0, maxWaiting: 0 };
  new MutationObserver(() => {
    const state = JSON.parse(document.documentElement.dataset.duiGpui ?? "{}");
    counts.maxWaiting = Math.max(counts.maxWaiting, state.waiting ?? 0);
  }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-dui-gpui"] });
  Object.assign(window, { duiCounts: counts });
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => {
    counts.frames++;
    return request(callback);
  };
  if (typeof GPUQueue !== "undefined") {
    const submit = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function (commands) {
      counts.submits++;
      return submit.call(this, commands);
    };
  }
  for (const name of [
    "drawArrays",
    "drawElements",
    "drawArraysInstanced",
    "drawElementsInstanced",
  ] as const) {
    const gl = WebGL2RenderingContext.prototype;
    Object.defineProperty(gl, name, {
      value: new Proxy(gl[name], {
        apply(draw, context, args) {
          counts.draws++;
          return Reflect.apply(draw, context, args);
        },
      }),
    });
  }
}

type Sample = {
  width: number;
  height: number;
  maxWaiting: number;
  frames: number;
  submits: number;
  draws: number;
  ready: boolean;
  error?: string;
  zoom: number;
  cards: number;
  visible: number;
  inView: string[];
  painted: number;
  waiting: number;
  inexact: number;
  pendingCard: string | null;
  atMs: number;
};

type Zoom = "fit" | "1:1";

function complete(s: Sample, zoom: Zoom) {
  // visible counts the filter results, even those outside the window at 1:1.
  return (
    s.ready &&
    s.cards === screens &&
    s.visible === screens &&
    (zoom === "fit"
      ? s.zoom > 0 && s.zoom < 1 && s.inView?.length === screens
      : Math.abs(s.zoom - 1) < 0.0001 && s.inView?.length > 0) &&
    s.waiting === 0 &&
    s.inexact === 0 &&
    s.painted === s.inView?.length &&
    Number.isFinite(s.atMs)
  );
}

async function read(page: ChromiumPage): Promise<Sample> {
  const reply = await page.call("Runtime.evaluate", {
    expression:
      '({...window.duiCounts, ...JSON.parse(document.documentElement?.dataset.duiGpui || "{}")})',
    returnByValue: true,
  });
  assert(!reply.exceptionDetails, JSON.stringify(reply.exceptionDetails));
  return (reply.result as { value: Sample }).value;
}

async function atRest(page: ChromiumPage, zoom: Zoom) {
  let s = await read(page);
  const deadline = Math.min(started + 58000, performance.now() + 22000);
  let last = "";
  let pending = s.pendingCard;
  while (!s.error && performance.now() < deadline) {
    pending = s.pendingCard ?? pending;
    if (!complete(s, zoom)) {
      await pause(100);
      s = await read(page);
      continue;
    }
    const before = s;
    await pause(quietMs);
    s = await read(page);
    const frames = s.frames - before.frames;
    const submits = s.submits - before.submits;
    const draws = s.draws - before.draws;
    last = `${frames} frame requests, ${submits} GPU submits, ${draws} GL draws in ${quietMs} ms`;
    if (
      complete(s, zoom) &&
      s.atMs === before.atMs &&
      frames === 0 &&
      submits === 0 &&
      draws === 0
    ) {
      assert(s.frames > 0 && (s.submits > 0 || s.draws > 0), "Inactive GPUI counters");
      console.log(
        `${zoom} (${s.zoom}) painted ${s.painted}/${s.inView?.length}, waiting ${s.waiting}, peak since open ${s.maxWaiting}, inexact ${s.inexact}, ${last}`,
      );
      return;
    }
  }
  throw Error(
    `${zoom} (${s.zoom}) did not rest: last pending card ${s.pendingCard ?? pending ?? "none"}, painted ${s.painted}/${s.inView?.length}, visible ${s.visible}, waiting ${s.waiting}, inexact ${s.inexact}, atMs ${s.atMs}, ${s.frames} frames, ${s.submits} submits, ${s.draws} draws. ${last} ${s.error ?? ""}`,
  );
}

async function check(page: ChromiumPage, url: string) {
  // The browser's own controls can take part of the window size. Set the size of the page,
  // or the 1:1 button is not where it is pressed below.
  await page.call("Emulation.setDeviceMetricsOverride", { ...viewport, deviceScaleFactor: 1 });
  // Make the pictures span multiple frames even on fast runners. Otherwise
  // drawing every replacement within a single paint can hide the loop.
  await page.call("Emulation.setCPUThrottlingRate", { rate: 4 });
  await page.call("Page.addScriptToEvaluateOnNewDocument", { source: `(${countFrames})()` });
  await page.call("Page.navigate", { url });
  await atRest(page, "fit");
  const { width, height } = await read(page);
  assert.deepEqual([width, height], [viewport.width, viewport.height], "GPUI map size");
  // The GPUI 1:1 button sits above the percentage in the bottom left toolbar.
  for (const type of ["mousePressed", "mouseReleased"])
    await page.call("Input.dispatchMouseEvent", {
      type,
      x: 234,
      y: viewport.height - 60,
      button: "left",
      clickCount: 1,
    });
  await atRest(page, "1:1");
}

try {
  const server = await startDuiOpen(binary, archive(), env);
  try {
    // Bound even a hung renderer that stops answering DevTools. The launcher's
    // finally block closes this Chrome and its socket on timeout.
    await withGpuiChromium(viewport, (page) =>
      Promise.race([
        check(page, server.url),
        pause(started + 60000 - performance.now(), undefined, { ref: false }).then(() => {
          throw Error("Viewer at rest exceeded one minute");
        }),
      ]),
    );
    const seconds = ((performance.now() - started) / 1000).toFixed(2);
    console.log(`Viewer at rest on ${screens} executed cards at fit and 1:1 in ${seconds} s`);
  } finally {
    server.stop();
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}
