// Compare the vector icon in the expanded model and shared layout with native Chrome.
// The GPUI screenshot includes viewer controls, so it is not a native pixel diff.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync, type ChildProcess } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { pngHasInk } from "./png-ink.mts";
import { findChrome, type ChromiumPage } from "./chromium-page.mts";
import { withGpuiChromium, gpuiViewports } from "./verify-gpui-viewer.mts";
import { openFixture, nodes, attr, text, layoutBoxes, type ModelNode } from "./gpui-fixture.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const evidence = process.env.EVIDENCE_DIR;

const widths = [
  [1440, 920, "desktop-1440"],
  [390, 844, "mobile-390"],
] as const;

type Geometry = {
  svg: number;
  g: number;
  circle: number;
  path: number;
  foreignObject: number;
  namespace: string | null;
  viewBox: string | null;
  cx: string | null;
  r: string | null;
  circleFill: string | null;
  d: string | null;
  stroke: string | null;
  strokeWidth: string | null;
  bbox: { x: number; y: number; width: number; height: number } | null;
  rect: { x: number; y: number; width: number; height: number } | null;
};

const stage = mkdtempSync(join(tmpdir(), "dui-svg-card-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/vector-icon"), project, { recursive: true });
const sourcePath = join(project, "index.html");
const original = readFileSync(sourcePath, "utf8");
const nativeUrl = pathToFileURL(sourcePath).href;
const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;

function pngSize(bytes: Buffer) {
  return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) };
}

function nearestRank(sorted: number[], percentile: number) {
  return sorted[Math.ceil((percentile / 100) * sorted.length) - 1];
}

function summarize(samples: number[]) {
  const sorted = [...samples].sort((a, b) => a - b);
  const mid = sorted.length / 2;
  const median =
    sorted.length % 2 === 0 ? (sorted[mid - 1] + sorted[mid]) / 2 : sorted[Math.floor(mid)];
  return {
    count: samples.length,
    medianMs: Number(median.toFixed(1)),
    p95Ms: Number(nearestRank(sorted, 95).toFixed(1)),
    maxMs: Number(sorted[sorted.length - 1].toFixed(1)),
    samplesMs: samples.map((sample) => Number(sample.toFixed(1))),
  };
}

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const result = (await page.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })) as { result?: { value?: T }; exceptionDetails?: { text?: string } };
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text ?? "evaluate failed");
  return result.result?.value as T;
}

function nativeGeometry() {
  return `(() => {
    const root = document;
    const svg = root.querySelector("svg");
    const circle = root.querySelector("circle");
    const path = root.querySelector("path");
    const box = circle && circle.getBBox ? circle.getBBox() : null;
    const rect = svg ? svg.getBoundingClientRect() : null;
    return {
      svg: root.querySelectorAll("svg").length,
      g: root.querySelectorAll("g").length,
      circle: root.querySelectorAll("circle").length,
      path: root.querySelectorAll("path").length,
      foreignObject: root.querySelectorAll("foreignObject").length,
      namespace: svg ? svg.namespaceURI : null,
      viewBox: svg ? svg.getAttribute("viewBox") : null,
      cx: circle ? circle.getAttribute("cx") : null,
      r: circle ? circle.getAttribute("r") : null,
      circleFill: circle ? circle.getAttribute("fill") : null,
      d: path ? path.getAttribute("d") : null,
      stroke: path ? path.getAttribute("stroke") : null,
      strokeWidth: path ? path.getAttribute("stroke-width") : null,
      bbox: box ? { x: box.x, y: box.y, width: box.width, height: box.height } : null,
      rect: rect ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height } : null,
    };
  })()`;
}

function modelCounts(model: { components?: { root?: unknown }[] }) {
  const counts = { svg: 0, g: 0, circle: 0, path: 0, foreignObject: 0 };
  const walk = (node: unknown) => {
    if (!node || typeof node !== "object") return;
    const record = node as { tag?: string; children?: unknown[]; root?: unknown };
    if (record.tag === "svg") counts.svg += 1;
    if (record.tag === "g") counts.g += 1;
    if (record.tag === "circle") counts.circle += 1;
    if (record.tag === "path") counts.path += 1;
    if (record.tag === "foreignObject") counts.foreignObject += 1;
    if (record.root) walk(record.root);
    for (const child of record.children ?? []) walk(child);
  };
  for (const component of model.components ?? []) walk(component);
  return counts;
}

async function screenshot(page: ChromiumPage, file: string) {
  const shot = (await page.call("Page.captureScreenshot", { format: "png" })) as { data?: string };
  const bytes = Buffer.from(String(shot.data), "base64");
  writeFileSync(file, bytes);
  return bytes;
}

async function setViewport(page: ChromiumPage, width: number, height: number) {
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
}

function record(page: ChromiumPage) {
  const frames: Buffer[] = [];
  const onMessage = (event: MessageEvent) => {
    const message = JSON.parse(String(event.data)) as {
      method?: string;
      params?: { data?: string; sessionId?: number };
    };
    if (message.method !== "Page.screencastFrame" || !message.params?.data) return;
    frames.push(Buffer.from(message.params.data, "base64"));
    void page.call("Page.screencastFrameAck", { sessionId: message.params.sessionId });
  };
  page.ws.addEventListener("message", onMessage);
  return {
    frames,
    async start(width: number, height: number) {
      await page.call("Page.startScreencast", {
        format: "jpeg",
        quality: 70,
        everyNthFrame: 2,
        maxWidth: width,
        maxHeight: height,
      });
    },
    async stop() {
      await page.call("Page.stopScreencast");
      page.ws.removeEventListener("message", onMessage);
    },
  };
}

function encodeVideo(frames: Buffer[], file: string) {
  const framesDir = mkdtempSync(join(tmpdir(), "dui-svg-frames-"));
  try {
    frames.forEach((frame, index) => {
      writeFileSync(join(framesDir, `frame-${String(index).padStart(4, "0")}.jpg`), frame);
    });
    const encoded = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-framerate",
        "8",
        "-i",
        join(framesDir, "frame-%04d.jpg"),
        "-c:v",
        "libvpx",
        "-b:v",
        "1M",
        "-an",
        file,
      ],
      { encoding: "utf8" },
    );
    assert.equal(encoded.status, 0, encoded.stderr || "ffmpeg failed");
  } finally {
    rmSync(framesDir, { recursive: true, force: true });
  }
}

function checkIcon(root: ModelNode, native: Geometry, heading: string) {
  const icon = nodes(root, "svg")[0];
  assert.ok(icon);
  assert.equal(text(nodes(root, "h1")[0]).trim(), heading);
  for (const tag of ["svg", "g", "circle", "path", "foreignObject"] as const) {
    assert.equal(nodes(root, tag).length, native[tag], tag);
  }
  assert.equal(attr(icon, "viewBox"), native.viewBox);
  assert.equal(attr(icon, "href"), null);
  const group = nodes(icon, "g")[0];
  const circle = nodes(group, "circle")[0];
  const path = nodes(group, "path")[0];
  assert.equal(attr(circle, "cx"), native.cx);
  assert.equal(attr(circle, "r"), native.r);
  assert.equal(attr(circle, "fill"), native.circleFill);
  assert.equal(attr(path, "d"), native.d);
  assert.equal(attr(path, "stroke"), native.stroke);
  assert.equal(attr(path, "stroke-width"), native.strokeWidth);
  const cx = Number(attr(circle, "cx"));
  const cy = Number(attr(circle, "cy"));
  const r = Number(attr(circle, "r"));
  assert.deepEqual({ x: cx - r, y: cy - r, width: 2 * r, height: 2 * r }, native.bbox);
  assert.equal(nodes(icon, "script").length, 0);
  for (const node of nodes(icon)) {
    for (const [name, prop] of Object.entries(node.props ?? {})) {
      assert.doesNotMatch(name, /^(?:xlink:)?href$|^on/i);
      assert.doesNotMatch(String(prop.value), /url\s*\(|https?:/i);
    }
  }
  return icon;
}

try {
  if (evidence) mkdirSync(evidence, { recursive: true });
  const mapped = JSON.parse(
    execFileSync(binary, ["map", project], {
      env,
      encoding: "utf8",
      maxBuffer: 20 * 1024 * 1024,
    }),
  ) as { output: string };
  const archive = mapped.output;
  const model = JSON.parse(readFileSync(join(archive, "source-model.json"), "utf8")) as {
    screens?: { id: string }[];
    components?: { root?: unknown }[];
  };
  const sourceNodes = modelCounts(model);
  assert.ok(sourceNodes.svg >= 1, "HTML-to-v1 model dropped the svg element");
  assert.ok(sourceNodes.circle >= 1, "HTML-to-v1 model dropped the circle");
  assert.ok(sourceNodes.path >= 1, "HTML-to-v1 model dropped the path");
  assert.equal(sourceNodes.foreignObject, 0, "fixture must keep the icon outside foreignObject");
  const screen = model.screens?.[0]?.id;
  assert.ok(screen, "fixture has no screen");

  server = spawn(binary, ["serve", archive], { env, stdio: ["ignore", "pipe", "pipe"] });
  const url = await new Promise<string>((done, fail) => {
    let settled = false;
    const finish = (callback: () => void) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      callback();
    };
    const timer = setTimeout(() => finish(() => fail(new Error("dui serve timed out"))), 20_000);
    let stderr = "";
    server?.stderr?.on("data", (chunk: Buffer) => {
      stderr = (stderr + chunk.toString()).slice(-2000);
    });
    createInterface({ input: server!.stdout! }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) finish(() => done(match[0]));
    });
    server?.once("exit", (code) => {
      finish(() => fail(new Error(`dui serve exited ${code}: ${stderr}`)));
    });
  });

  const runs: Record<string, unknown>[] = [];
  await withGpuiChromium(gpuiViewports[0], async (page) => {
    for (const [width, height, name] of widths) {
      writeFileSync(sourcePath, original);
      await setViewport(page, width, height);
      await page.call("Page.navigate", { url: nativeUrl });
      await evaluate(page, "document.fonts.ready");
      const native = await evaluate<Geometry | null>(page, nativeGeometry());
      assert.ok(native, "native page has no document");
      assert.equal(native.svg, sourceNodes.svg);
      assert.equal(native.viewBox, "0 0 24 24");
      assert.equal(native.namespace, "http://www.w3.org/2000/svg");
      assert.equal(native.foreignObject, 0);
      const nativeShot = evidence ? join(evidence, `${name}-native.png`) : "";
      const nativePng = evidence
        ? await screenshot(page, nativeShot)
        : Buffer.from(
            String(
              ((await page.call("Page.captureScreenshot", { format: "png" })) as { data?: string })
                .data,
            ),
            "base64",
          );
      const nativeSize = pngSize(nativePng);
      assert.deepEqual(nativeSize, { width, height });

      const read = await openFixture(page, url, screen, width, height);
      const { root, model: expanded } = await read("Vector icon");
      const icon = checkIcon(root, native, "Vector icon");
      const box = layoutBoxes(binary, stage, expanded, width, height).find((b) => b.id === icon.id);
      assert.ok(box?.visible);
      assert.ok(native.rect);
      for (const key of ["x", "y", "width", "height"] as const) {
        assert.ok(Math.abs(box[key] - native.rect[key]) < 0.01, key);
      }
      const resources = await evaluate<string[]>(
        page,
        'performance.getEntriesByType("resource").map(entry=>entry.name)',
      );
      assert.deepEqual(
        resources.filter(
          (entry) => !entry.startsWith(url + "/") && !/^(data|blob|chrome-extension):/.test(entry),
        ),
        [],
      );
      const viewerPng = evidence
        ? await screenshot(page, join(evidence, `${name}-viewer.png`))
        : Buffer.from(
            String((await page.call("Page.captureScreenshot", { format: "png" })).data),
            "base64",
          );
      assert.ok(pngHasInk(viewerPng), "blank GPUI viewer");
      const viewerSize = pngSize(viewerPng);
      assert.deepEqual(viewerSize, { width, height });
      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      for (let index = 0; index < 10; index += 1) {
        const marker = `Vector icon ${String(index).padStart(2, "0")}`;
        const started = performance.now();
        writeFileSync(sourcePath, original.replace(">Vector icon</h1>", `>${marker}</h1>`));
        const hot = await read(marker, 6000);
        samples.push(performance.now() - started);
        checkIcon(hot.root, native, marker);
      }
      await video?.stop();
      if (evidence && video) {
        assert.ok(video.frames.length > 0, `${name} recording has no frames`);
        encodeVideo(video.frames, join(evidence, `${name}.webm`));
      }
      const saves = summarize(samples);
      runs.push({
        name,
        width,
        height,
        sourceNodes,
        native: {
          svg: native.svg,
          g: native.g,
          circle: native.circle,
          path: native.path,
          viewBox: native.viewBox,
          namespace: native.namespace,
        },
        viewer: { ...modelCounts(expanded), viewBox: attr(icon, "viewBox"), box },
        png: { native: nativeSize, viewer: viewerSize },
        saves,
        within66: saves.samplesMs.filter((sample) => sample <= 66).length,
      });
      if (evidence)
        writeFileSync(join(evidence, "results.json"), JSON.stringify({ ok: false, runs }, null, 2));
      console.log(
        JSON.stringify({
          name,
          saves,
          within66: saves.samplesMs.filter((sample) => sample <= 66).length,
        }),
      );
      writeFileSync(sourcePath, original);
    }
  });

  const report = {
    ok: true,
    fixture: "fixtures/vector-icon",
    measurement: "Source write to expanded model response, excluding GPUI repaint",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    sourceNodes,
    runs,
  };
  console.log(JSON.stringify(report, null, 2));
  if (evidence) writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
} finally {
  server?.kill();
  rmSync(stage, { recursive: true, force: true });
}
