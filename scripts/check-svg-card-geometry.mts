// Public vector-icon fixture: HTML-to-v1 source model, native Chrome, and the card.
// Node counts come from the live viewer shadow. Exact pixel counts are remounted
// markup: that shadow innerHTML is copied into paintCard(#card-host) on about:blank
// after the live viewer screenshot. They are not a production mounted score.
// Production mounted scores use the #521 geometry method on the original viewer host.
// Heading-save timings are a separate observation and are not part of the pixel score.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync, type ChildProcess } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { findChrome, withChromiumPage, type ChromiumPage } from "./chromium-page.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const evidence = process.env.EVIDENCE_DIR;
const phase = process.env.SVG_CARD_PHASE === "before" ? "before" : "after";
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
  href: string | null;
  bbox: { x: number; y: number; width: number; height: number } | null;
  rect: { x: number; y: number; width: number; height: number } | null;
  heading: string;
  resources: string[];
  markupProbe: { url: boolean; http: boolean; script: boolean; foreignObject: boolean };
};

type Pixels = { width: number; height: number; above2: number; above20: number };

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

function geometryExpression(rootExpr: string) {
  return `(() => {
    const root = ${rootExpr};
    if (!root) return null;
    const svg = root.querySelector("svg");
    const circle = root.querySelector("circle");
    const path = root.querySelector("path");
    const box = circle && circle.getBBox ? circle.getBBox() : null;
    const rect = svg ? svg.getBoundingClientRect() : null;
    const markup = "innerHTML" in root ? root.innerHTML : "";
    const fetchedMarkup = markup
      .replaceAll('xmlns="http://www.w3.org/2000/svg"', "")
      .replaceAll("xmlns='http://www.w3.org/2000/svg'", "");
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
      href: svg ? svg.getAttribute("href") : null,
      bbox: box ? { x: box.x, y: box.y, width: box.width, height: box.height } : null,
      rect: rect ? { x: rect.x, y: rect.y, width: rect.width, height: rect.height } : null,
      heading: (root.querySelector("h1")?.textContent || "").trim(),
      resources: performance.getEntriesByType("resource").map((entry) => entry.name),
      markupProbe: {
        url: /url\\s*\\(/i.test(fetchedMarkup),
        http: /https?:/i.test(fetchedMarkup),
        script: /<script/i.test(fetchedMarkup),
        foreignObject: /foreignObject/i.test(fetchedMarkup)
      }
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

async function openViewer(
  page: ChromiumPage,
  url: string,
  screen: string,
  width: number,
  height: number,
) {
  const target = new URL(url);
  target.searchParams.set("view", "overview");
  target.searchParams.set("screen", screen);
  target.searchParams.set("width", String(width));
  target.searchParams.set("height", String(height));
  await setViewport(page, width, height);
  await page.call("Page.navigate", { url: String(target) });
}

async function waitHeading(page: ChromiumPage, heading: string, timeout: number) {
  const start = performance.now();
  for (;;) {
    const card = await evaluate<Geometry | null>(
      page,
      geometryExpression("document.querySelector('.approximate-model-content')?.shadowRoot"),
    );
    if (card && card.heading === heading) return card;
    if (performance.now() - start > timeout) {
      throw new Error(`mounted card did not show ${heading}; last=${JSON.stringify(card)}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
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

function diffExpression(nativeB64: string, cardB64: string, rect: Geometry["rect"]) {
  const clip = rect
    ? `{ x: ${rect.x}, y: ${rect.y}, width: ${rect.width}, height: ${rect.height} }`
    : "null";
  return `new Promise((resolve) => {
    const load = (data) => new Promise((done) => {
      const image = new Image();
      image.onload = () => done(image);
      image.src = "data:image/png;base64," + data;
    });
    Promise.all([load(${JSON.stringify(nativeB64)}), load(${JSON.stringify(cardB64)})]).then(([native, card]) => {
      const count = (image, crop) => {
        const canvas = document.createElement("canvas");
        const width = crop ? Math.max(1, Math.round(crop.width)) : image.width;
        const height = crop ? Math.max(1, Math.round(crop.height)) : image.height;
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d");
        if (crop) context.drawImage(image, crop.x, crop.y, crop.width, crop.height, 0, 0, width, height);
        else context.drawImage(image, 0, 0);
        return context.getImageData(0, 0, width, height).data;
      };
      const crop = ${clip};
      const a = count(native, null);
      const b = count(card, null);
      const iconA = crop ? count(native, crop) : null;
      const iconB = crop ? count(card, crop) : null;
      const tally = (left, right) => {
        let above2 = 0;
        let above20 = 0;
        const length = Math.min(left.length, right.length);
        for (let i = 0; i < length; i += 4) {
          const delta = Math.max(
            Math.abs(left[i] - right[i]),
            Math.abs(left[i + 1] - right[i + 1]),
            Math.abs(left[i + 2] - right[i + 2]),
            Math.abs(left[i + 3] - right[i + 3])
          );
          if (delta > 2) above2 += 1;
          if (delta > 20) above20 += 1;
        }
        return { above2, above20 };
      };
      const full = tally(a, b);
      const icon = iconA && iconB ? tally(iconA, iconB) : null;
      resolve({
        width: native.width,
        height: native.height,
        cardWidth: card.width,
        cardHeight: card.height,
        full,
        icon
      });
    });
  })`;
}

// Copies production shadow markup onto a blank document. The screenshot of this
// host is the remounted pixel sample, not the original viewer host.
async function paintCard(page: ChromiumPage, markup: string) {
  await page.call("Page.navigate", { url: "about:blank" });
  await evaluate(
    page,
    `(() => {
      document.documentElement.style.margin = "0";
      document.body.style.margin = "0";
      document.body.style.background = "#ffffff";
      const host = document.createElement("div");
      host.id = "card-host";
      host.style.width = "100%";
      host.style.minHeight = "100vh";
      document.body.append(host);
      const shadow = host.attachShadow({ mode: "open" });
      shadow.innerHTML = ${JSON.stringify(markup)};
      return true;
    })()`,
  );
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
  await withChromiumPage(async (page) => {
    for (const [width, height, name] of widths) {
      writeFileSync(sourcePath, original);
      await setViewport(page, width, height);
      await page.call("Page.navigate", { url: nativeUrl });
      await evaluate(page, "document.fonts.ready");
      const native = await evaluate<Geometry | null>(page, geometryExpression("document"));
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

      await openViewer(page, url, screen, width, height);
      const card = await waitHeading(page, "Vector icon", 20_000);
      assert.equal(card.foreignObject, 0);
      assert.equal(card.href, null);
      assert.equal(card.markupProbe.url, false);
      assert.equal(card.markupProbe.http, false);
      assert.equal(card.markupProbe.script, false);
      assert.equal(card.markupProbe.foreignObject, false);
      const replayResources = card.resources.filter(
        (entry) =>
          !entry.startsWith(url) &&
          !entry.startsWith("chrome-extension:") &&
          !entry.startsWith("data:") &&
          !entry.startsWith("blob:"),
      );
      assert.deepEqual(replayResources, []);
      if (phase === "before") {
        assert.equal(card.svg, 0, "before renderer unexpectedly painted an svg");
      } else {
        assert.equal(card.svg, native.svg);
        assert.equal(card.g, native.g);
        assert.equal(card.circle, native.circle);
        assert.equal(card.path, native.path);
        assert.equal(card.namespace, native.namespace);
        assert.equal(card.viewBox, native.viewBox);
        assert.equal(card.cx, native.cx);
        assert.equal(card.r, native.r);
        assert.equal(card.circleFill, native.circleFill);
        assert.equal(card.d, native.d);
        assert.equal(card.stroke, native.stroke);
        assert.equal(card.strokeWidth, native.strokeWidth);
        assert.ok(card.bbox && native.bbox);
        for (const key of ["x", "y", "width", "height"] as const) {
          assert.ok(Math.abs(card.bbox![key] - native.bbox![key]) < 0.01, key);
        }
      }

      const markup = await evaluate<string | null>(
        page,
        `document.querySelector(".approximate-model-content")?.shadowRoot?.innerHTML ?? null`,
      );
      assert.ok(markup, "mounted card has no shadow markup");
      if (evidence) await screenshot(page, join(evidence, `${name}-viewer.png`));
      await setViewport(page, width, height);
      await paintCard(page, markup);
      const painted = await evaluate<Geometry | null>(
        page,
        geometryExpression("document.querySelector('#card-host')?.shadowRoot"),
      );
      assert.ok(painted, "exact card host did not paint");
      assert.deepEqual(painted.resources, []);
      const cardPng = evidence
        ? await screenshot(page, join(evidence, `${name}-card.png`))
        : Buffer.from(
            String(
              ((await page.call("Page.captureScreenshot", { format: "png" })) as { data?: string })
                .data,
            ),
            "base64",
          );
      const cardSize = pngSize(cardPng);
      assert.deepEqual(cardSize, { width, height });
      const pixels = await evaluate<{
        width: number;
        height: number;
        cardWidth: number;
        cardHeight: number;
        full: Pixels;
        icon: Pixels | null;
      }>(
        page,
        diffExpression(nativePng.toString("base64"), cardPng.toString("base64"), native.rect),
      );
      console.log(
        JSON.stringify({
          name,
          remountedMarkup: pixels,
          native: { svg: native.svg, viewBox: native.viewBox },
          viewer: { svg: card.svg, viewBox: card.viewBox, namespace: card.namespace },
        }),
      );

      await openViewer(page, url, screen, width, height);
      await waitHeading(page, "Vector icon", 20_000);
      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      for (let index = 0; index < 10; index += 1) {
        const marker = `Vector icon ${String(index).padStart(2, "0")}`;
        const started = performance.now();
        writeFileSync(sourcePath, original.replace(">Vector icon</h1>", `>${marker}</h1>`));
        const hot = await waitHeading(page, marker, 6_000);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
        if (phase === "after") assert.equal(hot.svg, native.svg);
        else assert.equal(hot.svg, 0);
        assert.equal(hot.foreignObject, 0);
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
        phase,
        sourceNodes,
        native: {
          svg: native.svg,
          g: native.g,
          circle: native.circle,
          path: native.path,
          viewBox: native.viewBox,
          namespace: native.namespace,
        },
        viewer: {
          svg: card.svg,
          g: card.g,
          circle: card.circle,
          path: card.path,
          viewBox: card.viewBox,
          namespace: card.namespace,
        },
        png: { native: nativeSize, remountedMarkup: cardSize },
        remountedMarkup: pixels,
        saves,
        within66: saves.samplesMs.filter((sample) => sample <= 66).length,
      });
      if (evidence)
        writeFileSync(
          join(evidence, "results.json"),
          JSON.stringify({ ok: false, phase, runs }, null, 2),
        );
      console.log(
        JSON.stringify({
          name,
          remountedMarkup: pixels,
          saves,
          within66: saves.samplesMs.filter((sample) => sample <= 66).length,
        }),
      );
      writeFileSync(sourcePath, original);
    }
  });

  const report = {
    ok: true,
    phase,
    fixture: "fixtures/vector-icon",
    pixelProvenance: "remounted-markup",
    productionMountedScore:
      "Use pull request 521 geometry on the original viewer host. This script does not score that crop.",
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
