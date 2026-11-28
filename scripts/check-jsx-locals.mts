// Public fixture: a function-local immutable JSX const stays inside both
// conditional arms. Native Chrome and the mounted archive show the caller
// text in the actual submit buttons at 1440×920 and 390×844.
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
const RAW_TRIAL_LIMIT = 66;

type ButtonView = {
  type: string | null;
  text: string;
  smalls: number;
  strong: string | null;
};

type PageView = {
  buttons: ButtonView[];
};

const stage = mkdtempSync(join(tmpdir(), "dui-jsx-locals-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/jsx-locals"), project, { recursive: true });
const sourcePath = join(project, "src/App.tsx");
const original = readFileSync(sourcePath, "utf8");
const nativeUrl = pathToFileURL(join(project, "native.html")).href;
const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;
let rawTrials = 0;

function trial(kind: string) {
  rawTrials += 1;
  assert.ok(
    rawTrials <= RAW_TRIAL_LIMIT,
    `raw trial ${rawTrials} (${kind}) exceeds ${RAW_TRIAL_LIMIT}`,
  );
  return rawTrials;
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

function buttonExpression(mounted: boolean) {
  const rootExpr = mounted
    ? `document.querySelector('.approximate-model-content')?.shadowRoot`
    : `document`;
  return `(() => {
    const root = ${rootExpr};
    if (!root) return null;
    const buttons = [...root.querySelectorAll('button')].map((button) => ({
      type: button.getAttribute('type'),
      text: button.textContent || '',
      smalls: button.querySelectorAll('small').length,
      strong: button.querySelector('strong') ? button.querySelector('strong').textContent : null,
    }));
    return { buttons };
  })()`;
}

function expectButtons(view: PageView | null, caller: string, where: string) {
  assert.ok(view, `${where} has no buttons`);
  assert.equal(view.buttons.length, 2, where);
  const plain = `${caller}!`;
  const stacked = `${caller}!${caller}!`;
  assert.deepEqual(view.buttons[0], { type: "submit", text: plain, smalls: 1, strong: null });
  assert.deepEqual(view.buttons[1], {
    type: "submit",
    text: stacked,
    smalls: 2,
    strong: stacked,
  });
  for (const button of view.buttons) {
    assert.equal(button.text.includes("["), false, `${where} placeholder: ${button.text}`);
    assert.equal(button.text.includes(caller), true, `${where} missing caller text`);
  }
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
  trial(`navigate ${width}x${height}`);
  await page.call("Page.navigate", { url: String(target) });
}

async function waitMounted(page: ChromiumPage, caller: string, timeout: number) {
  const start = performance.now();
  let last: PageView | null = null;
  for (;;) {
    last = await evaluate<PageView | null>(page, buttonExpression(true));
    if (
      last?.buttons.length === 2 &&
      last.buttons.every((button) => button.text.includes(caller))
    ) {
      return last;
    }
    if (performance.now() - start > timeout) {
      throw new Error(`mounted buttons did not show ${caller}; last=${JSON.stringify(last)}`);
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
  const framesDir = mkdtempSync(join(tmpdir(), "dui-jsx-frames-"));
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
  assert.equal(
    serialized.includes("[label]"),
    false,
    "archived model still has the label placeholder",
  );
  assert.ok(serialized.includes("Send notice"), "archived model is missing the caller text");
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
    native: PageView;
    before: PageView;
    after: PageView;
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
      trial(`native ${name}`);
      await page.call("Page.navigate", { url: nativeUrl });
      const native = await evaluate<PageView | null>(page, buttonExpression(false));
      expectButtons(native, "Send notice", `${name} native`);
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `reference-${name}.png`));
      }

      await openViewer(page, url, screen, width, height);
      const before = await waitMounted(page, "Send notice", 20_000);
      expectButtons(before, "Send notice", `${name} mounted`);
      if (evidence) await screenshot(page, join(evidence, `before-${name}.png`));

      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      let after = before;
      for (let index = 0; index < 10; index += 1) {
        const caller = `Notice ${String(index).padStart(2, "0")}`;
        const next = original.replaceAll(">Send notice<", `>${caller}<`);
        trial(`save ${name} ${caller}`);
        const started = performance.now();
        writeFileSync(sourcePath, next);
        after = await waitMounted(page, caller, 8_000);
        expectButtons(after, caller, `${name} save ${index}`);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
      }
      await video?.stop();
      assert.equal(samples.length, 10);
      if (evidence && video) {
        await screenshot(page, join(evidence, `after-${name}.png`));
        assert.ok(video.frames.length > 0, `${name} recording has no frames`);
        encodeVideo(video.frames, join(evidence, `${name}.webm`));
      }
      runs.push({ name, width, height, native: native!, before, after, saves: summarize(samples) });
      writeFileSync(sourcePath, original);
    }
  });

  assert.ok(rawTrials <= RAW_TRIAL_LIMIT, `raw trials ${rawTrials}`);
  const report = {
    ok: true,
    fixture: "fixtures/jsx-locals",
    rawTrials,
    rawTrialLimit: RAW_TRIAL_LIMIT,
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Function-local JSX constants",
      "",
      "Public fixture `fixtures/jsx-locals`. Native Chrome and the mounted archive were compared at both viewports. Ten caller-text saves were observed inside both submit buttons.",
      "",
      "| Viewport | Plain button | Stacked button | Saves inside the button | Median / p95 |",
      "| --- | --- | --- | ---: | ---: |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | ${run.after.buttons[0].text} | ${run.after.buttons[1].text} | ${run.saves.count}/10 | ${run.saves.medianMs} / ${run.saves.p95Ms} ms |`,
      );
    }
    lines.push(
      "",
      `Raw trials: ${rawTrials} (limit ${RAW_TRIAL_LIMIT}). The caller text is the button's own text, with the fragment's \`small\` mark, on both the false arm and the strong true arm.`,
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
