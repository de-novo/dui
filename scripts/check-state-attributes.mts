// Public fixture: native Chrome and the mounted source-model card expose the same
// source-proven state attributes at 1440×920 and 390×844, including a hot render.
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
const note = 'Say "go" <now> & next';
const idle = 'Say "idle" <lane> & done';
const widths = [
  [1440, 920, "desktop-1440"],
  [390, 844, "mobile-390"],
] as const;

type Attrs = {
  ariaBusy: string | null;
  progress: string | null;
  label: string | null;
  note: string | null;
  modelNode: string | null;
  privateAttr: string | null;
  onclick: string | null;
  heading: string;
  sections: number;
  inert?: boolean;
};

const stage = mkdtempSync(join(tmpdir(), "dui-state-attributes-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/state-attributes"), project, { recursive: true });
const sourcePath = join(project, "src/App.tsx");
const original = readFileSync(sourcePath, "utf8");
const nativeUrl = pathToFileURL(join(project, "native.html")).href;
const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;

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
    samplesMs: samples.map((sample) => Number(sample.toFixed(1))),
  };
}

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const result = (await page.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })) as { result?: { value?: T } };
  return result.result?.value as T;
}

function mountedExpression() {
  return `(() => {
    const frame = document.querySelector('.approximate-model-content');
    const root = frame && frame.shadowRoot;
    const section = root && root.querySelector('section');
    if (!frame || !root || !section) return null;
    return {
      ariaBusy: section.getAttribute('aria-busy'),
      progress: section.getAttribute('data-progress-state'),
      label: section.getAttribute('aria-label'),
      note: section.getAttribute('data-note'),
      modelNode: section.getAttribute('data-model-node'),
      privateAttr: section.getAttribute('data-dui-private'),
      onclick: section.getAttribute('onclick'),
      heading: (section.querySelector('h1') || {}).textContent || '',
      sections: root.querySelectorAll('section').length,
      inert: frame.inert === true
    };
  })()`;
}

function nativeExpression() {
  return `(() => {
    const section = document.querySelector('section');
    if (!section) return null;
    return {
      ariaBusy: section.getAttribute('aria-busy'),
      progress: section.getAttribute('data-progress-state'),
      label: section.getAttribute('aria-label'),
      note: section.getAttribute('data-note'),
      modelNode: section.getAttribute('data-model-node'),
      privateAttr: section.getAttribute('data-dui-private'),
      onclick: section.getAttribute('onclick'),
      heading: (section.querySelector('h1') || {}).textContent || '',
      sections: document.querySelectorAll('section').length
    };
  })()`;
}

function assertShared(attrs: Attrs, heading: string) {
  assert.equal(attrs.ariaBusy, "true");
  assert.equal(attrs.progress, "busy");
  assert.equal(attrs.label, "Shipment status");
  assert.equal(attrs.note, note);
  assert.equal(attrs.onclick, null);
  assert.equal(attrs.heading, heading);
  assert.equal(attrs.sections, 1);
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
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
  await page.call("Page.navigate", { url: String(target) });
}

async function waitMounted(page: ChromiumPage, heading: string, timeout: number) {
  const start = performance.now();
  for (;;) {
    const attrs = await evaluate<Attrs | null>(page, mountedExpression());
    if (attrs && attrs.heading.trim() === heading) return attrs;
    if (performance.now() - start > timeout) {
      throw new Error(`mounted card did not show ${heading}; last=${JSON.stringify(attrs)}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
}

async function screenshot(page: ChromiumPage, file: string) {
  const shot = (await page.call("Page.captureScreenshot", { format: "png" })) as { data?: string };
  writeFileSync(file, Buffer.from(String(shot.data), "base64"));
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
  const framesDir = mkdtempSync(join(tmpdir(), "dui-state-frames-"));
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

try {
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
  };
  const serialized = JSON.stringify(model);
  for (const token of [
    "data-progress-state",
    "aria-busy",
    "aria-label",
    "Shipment status",
    "busy",
  ]) {
    assert.ok(serialized.includes(token), `archived model is missing ${token}`);
  }
  const screen = model.screens?.[0]?.id;
  assert.ok(screen, "fixture has no screen");

  server = spawn(binary, ["serve", archive], { env, stdio: ["ignore", "pipe", "pipe"] });
  const url = await new Promise<string>((done, fail) => {
    let settled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const finish = (callback: () => void) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      callback();
    };
    timer = setTimeout(() => finish(() => fail(new Error("dui serve timed out"))), 20_000);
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

  const runs: {
    name: string;
    width: number;
    height: number;
    native: Attrs;
    mounted: Attrs;
    hot: Attrs;
    saves: ReturnType<typeof summarize>;
  }[] = [];

  await withChromiumPage(async (page) => {
    for (const [width, height, name] of widths) {
      writeFileSync(sourcePath, original);
      await page.call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: width < 600,
      });
      await page.call("Page.navigate", { url: nativeUrl });
      const native = await evaluate<Attrs | null>(page, nativeExpression());
      assert.ok(native, "native page has no section");
      assertShared(native, "Dispatching");
      assert.equal(native.modelNode, "reserved");
      assert.equal(native.privateAttr, "hidden");

      await openViewer(page, url, screen, width, height);
      const mounted = await waitMounted(page, "Dispatching", 20_000);
      assertShared(mounted, "Dispatching");
      assert.equal(mounted.inert, true);
      assert.ok(mounted.modelNode && mounted.modelNode !== "reserved");
      assert.equal(mounted.privateAttr, null);
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `${name}.png`));
      }

      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      let hot = mounted;
      for (let index = 0; index < 10; index += 1) {
        const marker = `Dispatching ${String(index).padStart(2, "0")}`;
        let next = original.replace("<h1>Dispatching</h1>", `<h1>${marker}</h1>`);
        if (index === 9) {
          next = next
            .replace('data-progress-state="busy"', `data-progress-state={'${idle}'}`)
            .replace('aria-busy="true"', 'aria-busy="false"');
        }
        const started = performance.now();
        writeFileSync(sourcePath, next);
        hot = await waitMounted(page, marker, 6_000);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
      }
      await video?.stop();
      assert.equal(hot.ariaBusy, "false");
      assert.equal(hot.progress, idle);
      assert.equal(hot.label, "Shipment status");
      assert.equal(hot.note, note);
      assert.equal(hot.sections, 1);
      assert.equal(hot.onclick, null);
      assert.equal(hot.privateAttr, null);
      assert.ok(hot.modelNode && hot.modelNode !== "reserved");
      assert.equal(samples.length, 10);
      if (evidence && video) {
        assert.ok(video.frames.length > 0, `${name} recording has no frames`);
        encodeVideo(video.frames, join(evidence, `${name}.webm`));
      }
      runs.push({ name, width, height, native, mounted, hot, saves: summarize(samples) });
      writeFileSync(sourcePath, original);
    }
  });

  const report = {
    ok: true,
    fixture: "fixtures/state-attributes",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Source-proven state attributes",
      "",
      "Public fixture `fixtures/state-attributes`. Native Chrome and the mounted card were compared at both viewports. Ten source saves were observed on the same card.",
      "",
      "| Viewport | Native and mounted `aria-busy` / `data-progress-state` / label | Hot `aria-busy` | Hot data state | Saves | Median / p95 |",
      "| --- | --- | --- | --- | ---: | ---: |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | true / busy / Shipment status | false | escaped idle text | ${run.saves.count}/10 | ${run.saves.medianMs} / ${run.saves.p95Ms} ms |`,
      );
    }
    lines.push(
      "",
      "Reserved `data-model-*` and `data-dui-*` values from the source stay off the mounted element. The viewer keeps its own `data-model-node`. The shadow host stays inert. Attribute values that contain quotes, `<`, and `&` round-trip through `getAttribute`.",
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
