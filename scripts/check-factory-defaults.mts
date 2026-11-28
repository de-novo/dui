// Public fixture: the mounted card draws factory error titles and retry buttons
// at 1440×920 and 390×844, including ten source saves.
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
const widths = [
  [1440, 920, "desktop-1440"],
  [390, 844, "mobile-390"],
] as const;
const fallbackTitle = "Could not load the list";

type Button = { type: string | null; text: string };
type Section = {
  caseId: string | null;
  title: string;
  detail: string;
  buttons: Button[];
  placeholders: number;
};
type Card = { placeholders: number; sections: Section[] };

const stage = mkdtempSync(join(tmpdir(), "dui-factory-defaults-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/factory-defaults"), project, { recursive: true });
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
    within66Ms: samples.filter((sample) => sample <= 66).length,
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

function cardExpression(mounted: boolean) {
  const rootExpr = mounted
    ? `document.querySelector('.approximate-model-content')?.shadowRoot`
    : `document`;
  return `(() => {
    const root = ${rootExpr};
    if (!root) return null;
    const text = (el) => (el ? (el.textContent || "").replace(/\\s+/g, " ").trim() : "");
    const sections = [...root.querySelectorAll("section")].map((section) => ({
      caseId: section.getAttribute("data-case"),
      title: text(section.querySelector("h1")),
      detail: text(section.querySelector("p")),
      buttons: [...section.querySelectorAll("button")].map((button) => ({
        type: button.getAttribute("type"),
        text: text(button),
      })),
      placeholders: section.querySelectorAll(".dui-placeholder").length,
    }));
    return {
      placeholders: root.querySelectorAll(".dui-placeholder").length,
      sections,
    };
  })()`;
}

function section(card: Card, caseId: string) {
  const found = card.sections.find((item) => item.caseId === caseId);
  assert.ok(found, `missing ${caseId}: ${JSON.stringify(card)}`);
  return found;
}

function assertCard(card: Card, title: string) {
  assert.equal(card.placeholders, 0, JSON.stringify(card));
  assert.equal(card.sections.length, 3, JSON.stringify(card));
  const fallback = section(card, "fallback");
  const explicit = section(card, "explicit");
  const empty = section(card, "empty");
  assert.equal(fallback.title, title);
  assert.equal(fallback.detail, "The request did not finish.");
  assert.equal(fallback.placeholders, 0);
  assert.deepEqual(fallback.buttons, [{ type: "button", text: "Retry" }]);
  assert.equal(explicit.title, "Custom title");
  assert.equal(explicit.detail, "Custom detail");
  assert.equal(explicit.placeholders, 0);
  assert.deepEqual(explicit.buttons, [{ type: "button", text: "Open" }]);
  assert.equal(empty.title, "Nothing is waiting");
  assert.equal(empty.detail, "There are no rows in this view.");
  assert.equal(empty.placeholders, 0);
  assert.deepEqual(empty.buttons, []);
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

async function waitMounted(page: ChromiumPage, title: string, timeout: number) {
  const start = performance.now();
  let card: Card | null = null;
  for (;;) {
    card = await evaluate<Card | null>(page, cardExpression(true));
    const fallback = card?.sections.find((item) => item.caseId === "fallback");
    if (card && fallback?.title === title && card.placeholders === 0) return card;
    if (performance.now() - start > timeout) {
      throw new Error(`mounted card did not show ${title}; last=${JSON.stringify(card)}`);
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
  const framesDir = mkdtempSync(join(tmpdir(), "dui-factory-frames-"));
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
    components?: { name?: string; slots?: { name?: string; kind?: string; initial?: { kind?: string } }[] }[];
  };
  const status = model.components?.find((component) => component.name === "Status");
  const base = status?.slots?.find((item) => item.name === "base");
  assert.equal(base?.kind, "local", "mounted model must lower the factory binding");
  assert.equal(base?.initial?.kind, "index");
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
    mounted: Card;
    hot: Card;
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
      const native = await evaluate<Card | null>(page, cardExpression(false));
      assert.ok(native, "native page has no card");
      assertCard(native, fallbackTitle);
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `native-${name}.png`));
      }

      await openViewer(page, url, screen, width, height);
      const mounted = await waitMounted(page, fallbackTitle, 20_000);
      assertCard(mounted, fallbackTitle);
      if (evidence) await screenshot(page, join(evidence, `${name}.png`));

      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      let hot = mounted;
      for (let index = 0; index < 10; index += 1) {
        const marker = `${fallbackTitle} ${String(index).padStart(2, "0")}`;
        const next = original.replace(
          `title: "${fallbackTitle}"`,
          `title: "${marker}"`,
        );
        const started = performance.now();
        writeFileSync(sourcePath, next);
        hot = await waitMounted(page, marker, 6_000);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
        assertCard(hot, marker);
      }
      await video?.stop();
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
    fixture: "fixtures/factory-defaults",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Indexed factory error title and retry",
      "",
      "Public fixture `fixtures/factory-defaults`. The mounted card was checked at both viewports against the native page. Ten source saves were timed on the same card. The save series is the raw measurement, including how many finished within 66 ms.",
      "",
      "| Viewport | Fallback title | Retry | Explicit | Empty button | Saves ≤66 ms | Median / p95 |",
      "| --- | --- | --- | --- | --- | ---: | ---: |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | ${section(run.mounted, "fallback").title} | Retry type=button | Custom title / Open | none | ${run.saves.within66Ms}/10 | ${run.saves.medianMs} / ${run.saves.p95Ms} ms |`,
      );
    }
    lines.push(
      "",
      "An omitted optional title uses the factory string. An explicit title and button stay in front of that fallback. The empty status has no action field, so it draws no button and no placeholder.",
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
