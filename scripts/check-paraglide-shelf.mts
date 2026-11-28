// Public fixture through dui serve, not the private app. Native Chrome is the
// initial English reference. The mounted card is the source-model preview.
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
const deadlineMs = 66;
const widths = [
  [1440, 920, "desktop-1440"],
  [390, 844, "mobile-390"],
] as const;

type Card = {
  heading: string;
  retry: string;
  buttonType: string | null;
  sections: number;
  inert?: boolean;
};

const stage = mkdtempSync(join(tmpdir(), "dui-paraglide-shelf-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/paraglide-shelf"), project, { recursive: true });
const catalogPath = join(project, "messages/en.json");
const original = readFileSync(catalogPath, "utf8");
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
  const within66 = samples.filter((sample) => sample <= deadlineMs).length;
  return {
    count: samples.length,
    medianMs: Number(median.toFixed(1)),
    p95Ms: Number(nearestRank(sorted, 95).toFixed(1)),
    within66,
    deadlineMs,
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

function cardExpression(mounted: boolean) {
  const rootExpr = mounted
    ? `document.querySelector('.approximate-model-content')`
    : "document";
  return `(() => {
    const host = ${rootExpr};
    const root = ${mounted ? "host && host.shadowRoot" : "host"};
    const section = root && root.querySelector("section");
    const button = section && section.querySelector("button");
    if (!host || !root || !section || !button) return null;
    return {
      heading: (section.querySelector("h1") || {}).textContent || "",
      retry: button.textContent || "",
      buttonType: button.getAttribute("type"),
      sections: root.querySelectorAll("section").length,
      inert: ${mounted ? "host.inert === true" : "false"}
    };
  })()`;
}

function assertCard(card: Card, heading: string) {
  assert.equal(card.heading.trim(), heading);
  assert.equal(card.retry.trim(), "Retry");
  assert.equal(card.buttonType, "button");
  assert.equal(card.sections, 1);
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
    const card = await evaluate<Card | null>(page, cardExpression(true));
    if (card && card.heading.trim() === heading) return card;
    if (performance.now() - start > timeout) {
      throw new Error(`mounted card did not show ${heading}; last=${JSON.stringify(card)}`);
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
  const framesDir = mkdtempSync(join(tmpdir(), "dui-paraglide-frames-"));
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

function caption(index: number) {
  return `The shelf is closed ${String(index).padStart(2, "0")}`;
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
  for (const token of ["The shelf is closed", "Retry", "De plank is gesloten", "Opnieuw"]) {
    assert.ok(serialized.includes(token), `archived model is missing ${token}`);
  }
  assert.ok(!serialized.includes("Hello {name}"), "parameterized copy was projected");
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
    native: Card;
    before: Card;
    after: Card;
    saves: ReturnType<typeof summarize>;
  }[] = [];

  await withChromiumPage(async (page) => {
    for (const [width, height, name] of widths) {
      writeFileSync(catalogPath, original);
      await page.call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: width < 600,
      });
      await page.call("Page.navigate", { url: nativeUrl });
      const native = await evaluate<Card | null>(page, cardExpression(false));
      assert.ok(native, "native page has no section");
      assertCard(native, "The shelf is closed");
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `${name}-native.png`));
      }

      await openViewer(page, url, screen, width, height);
      const before = await waitMounted(page, "The shelf is closed", 20_000);
      assertCard(before, "The shelf is closed");
      assert.equal(before.inert, true);
      if (evidence) await screenshot(page, join(evidence, `${name}-before.png`));

      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      let after = before;
      for (let index = 0; index < 10; index += 1) {
        const heading = caption(index);
        const next = original.replace(
          '"shelf.closed": "The shelf is closed"',
          `"shelf.closed": "${heading}"`,
        );
        const started = performance.now();
        writeFileSync(catalogPath, next);
        after = await waitMounted(page, heading, 6_000);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
      }
      await video?.stop();
      assertCard(after, caption(9));
      assert.equal(samples.length, 10);
      if (evidence && video) {
        assert.ok(video.frames.length > 0, `${name} recording has no frames`);
        await screenshot(page, join(evidence, `${name}-after.png`));
        encodeVideo(video.frames, join(evidence, `${name}.webm`));
      }
      runs.push({ name, width, height, native, before, after, saves: summarize(samples) });
      writeFileSync(catalogPath, original);
    }
  });

  const report = {
    ok: true,
    fixture: "fixtures/paraglide-shelf",
    note: "Public fixture through dui serve. This is not the private app.",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    deadlineMs,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Paraglide shelf preview",
      "",
      "Public fixture `fixtures/paraglide-shelf` served by dui. Native Chrome stays the initial English reference. The mounted card is the source-model preview. Ten catalog saves were observed at each viewport. This is not the private app.",
      "",
      "| Viewport | Native caption / retry | Mounted before | Mounted after | Saves | Median / p95 | Within 66 ms |",
      "| --- | --- | --- | --- | ---: | ---: | ---: |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | The shelf is closed / Retry | The shelf is closed / Retry | ${caption(9)} / Retry | ${run.saves.count}/10 | ${run.saves.medianMs} / ${run.saves.p95Ms} ms | ${run.saves.within66}/10 |`,
      );
    }
    lines.push(
      "",
      "The retry control stays a `button` with type `button` and the English label Retry. Counts above are observed, not a claim that the six-row production gate is closed.",
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
