// Public fixture: present opaque factory fields stay unresolved, absent fields
// draw nothing, an element value is drawn, and a zero-arg arrow is not.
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
const invented = ["Could not load the list", "Retry", "A note is attached.", "Nothing is waiting"];
const elementMark = "element";

type Button = { type: string | null; text: string };
type Section = {
  caseId: string | null;
  title: string;
  detail: string;
  buttons: Button[];
  placeholders: number;
};
type Card = { placeholders: number; sections: Section[]; text: string };

const stage = mkdtempSync(join(tmpdir(), "dui-field-shape-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/field-shape"), project, { recursive: true });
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
    const textOf = (el) => (el ? (el.textContent || "").replace(/\\s+/g, " ").trim() : "");
    const sections = [...root.querySelectorAll("section")].map((section) => ({
      caseId: section.getAttribute("data-case"),
      title: textOf(section.querySelector("h1")),
      detail: textOf(section.querySelector("p")),
      buttons: [...section.querySelectorAll("button")].map((button) => ({
        type: button.getAttribute("type"),
        text: textOf(button),
      })),
      placeholders: section.querySelectorAll(".dui-placeholder").length,
    }));
    return {
      placeholders: root.querySelectorAll(".dui-placeholder").length,
      sections,
      text: textOf(root),
    };
  })()`;
}

function section(card: Card, caseId: string) {
  const found = card.sections.find((item) => item.caseId === caseId);
  assert.ok(found, `missing ${caseId}: ${JSON.stringify(card)}`);
  return found;
}

function assertNoInventedCopy(card: Card) {
  for (const phrase of invented) {
    assert.equal(card.text.includes(phrase), false, `${phrase} in ${card.text}`);
  }
  assert.equal(card.text.includes("never invoked"), false, card.text);
}

function assertNative(card: Card) {
  assert.equal(card.sections.length, 6, JSON.stringify(card));
  assert.equal(section(card, "element").buttons[0]?.text, elementMark);
  assert.equal(section(card, "callable").buttons[0]?.text, "");
  assert.equal(section(card, "plain-failed").title, "");
  assert.equal(section(card, "plain-failed").detail, "");
  assert.equal(section(card, "plain-noted").detail, "");
  assert.equal(section(card, "plain-empty").buttons[0]?.text, "");
  assertNoInventedCopy(card);
}

function assertMounted(card: Card, mark: string) {
  assert.equal(card.sections.length, 6, JSON.stringify(card));
  const element = section(card, "element");
  const callable = section(card, "callable");
  const failed = section(card, "plain-failed");
  const noted = section(card, "plain-noted");
  const empty = section(card, "plain-empty");
  const typed = section(card, "typed-failed");
  assert.deepEqual(element.buttons, [{ type: "button", text: mark }]);
  assert.equal(element.placeholders, 0);
  assert.equal(callable.buttons[0]?.type, "button");
  assert.equal(callable.buttons[0]?.text.includes("never invoked"), false);
  assert.equal(callable.placeholders > 0, true, JSON.stringify(callable));
  assert.equal(failed.title, "[resolvedTitle]");
  assert.equal(failed.detail, "");
  assert.deepEqual(failed.buttons, [{ type: "button", text: "[shown]" }]);
  assert.equal(noted.title, "[resolvedTitle]");
  assert.equal(noted.detail, "[resolvedDetail]");
  assert.deepEqual(noted.buttons, [{ type: "button", text: "[shown]" }]);
  assert.equal(empty.title, "[resolvedTitle]");
  assert.equal(empty.detail, "");
  assert.deepEqual(empty.buttons, [{ type: "button", text: "" }]);
  assert.equal(empty.placeholders, 1, JSON.stringify(empty));
  assert.equal(typed.title, "[resolvedTitle]");
  assert.deepEqual(typed.buttons, [{ type: "button", text: "[shown]" }]);
  assertNoInventedCopy(card);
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

async function waitMounted(page: ChromiumPage, mark: string, timeout: number) {
  const start = performance.now();
  let card: Card | null = null;
  for (;;) {
    card = await evaluate<Card | null>(page, cardExpression(true));
    const element = card?.sections.find((item) => item.caseId === "element");
    if (card && element?.buttons[0]?.text === mark) return card;
    if (performance.now() - start > timeout) {
      throw new Error(`mounted card did not show ${mark}; last=${JSON.stringify(card)}`);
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
  const framesDir = mkdtempSync(join(tmpdir(), "dui-field-shape-frames-"));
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

type Model = {
  screens?: { id: string }[];
  components?: {
    name?: string;
    slots?: { name?: string; kind?: string; initial?: unknown }[];
    root?: unknown;
  }[];
};

function slotOf(model: Model, component: string, name: string) {
  return model.components
    ?.find((item) => item.name === component)
    ?.slots?.find((item) => item.name === name);
}

function assertModel(model: Model) {
  const base = slotOf(model, "PlainStatus", "base");
  assert.equal(base?.kind, "local");
  const initial = base?.initial as {
    kind?: string;
    object?: {
      properties?: Record<
        string,
        { properties?: Record<string, { kind?: string; text?: string }> }
      >;
    };
  };
  assert.equal(initial?.kind, "index");
  const failed = initial?.object?.properties?.failed?.properties;
  assert.equal(failed?.title?.kind, "opaque");
  assert.equal(failed?.title?.text, 'words["error.title"]()');
  assert.equal(failed?.action?.text, 'words["error.retry"]()');
  assert.equal(failed?.detail, undefined);
  const noted = initial?.object?.properties?.noted?.properties;
  assert.equal(noted?.detail?.text, 'words["noted.detail"]()');
  const fromAsync = slotOf(model, "Boundaries", "fromAsync");
  assert.equal(fromAsync?.kind, "external");
  assert.equal(fromAsync?.initial, undefined);
  const shown = slotOf(model, "Override", "shown")?.initial as {
    kind?: string;
    condition?: { kind?: string; operator?: string; right?: { kind?: string; text?: string } };
  };
  assert.equal(shown?.kind, "conditional");
  assert.equal(shown?.condition?.operator, "===");
  assert.equal(shown?.condition?.right?.kind, "undefined");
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
  const model = JSON.parse(readFileSync(join(archive, "source-model.json"), "utf8")) as Model;
  assertModel(model);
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
      assertNative(native);
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `native-${name}.png`));
      }

      await openViewer(page, url, screen, width, height);
      const mounted = await waitMounted(page, elementMark, 20_000);
      assertMounted(mounted, elementMark);
      if (evidence) await screenshot(page, join(evidence, `${name}.png`));

      const video = evidence ? record(page) : undefined;
      await video?.start(width, height);
      const samples: number[] = [];
      let hot = mounted;
      for (let index = 0; index < 10; index += 1) {
        const mark = `${elementMark} ${String(index).padStart(2, "0")}`;
        const next = original.replace("<i>element</i>", `<i>${mark}</i>`);
        const started = performance.now();
        writeFileSync(sourcePath, next);
        hot = await waitMounted(page, mark, 6_000);
        await evaluate(
          page,
          "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
        );
        samples.push(performance.now() - started);
        assertMounted(hot, mark);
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
    fixture: "fixtures/field-shape",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Present unknown fields and element values",
      "",
      "Public fixture `fixtures/field-shape`. Accessor calls stay opaque. An absent detail draws nothing. An element prop is drawn. A zero-argument arrow is not drawn. Ten source saves were timed. The save series is the raw measurement, including how many finished within 66 ms.",
      "",
      "| Viewport | Element | Callable body | Failed detail | Empty button | Saves ≤66 ms | Median / p95 |",
      "| --- | --- | --- | --- | --- | ---: | ---: |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | ${section(run.mounted, "element").buttons[0]?.text} | hidden | absent | none | ${run.saves.within66Ms}/10 | ${run.saves.medianMs} / ${run.saves.p95Ms} ms |`,
      );
    }
    lines.push(
      "",
      "The mounted card does not substitute the strings returned by the same-file accessor functions. Catalog binding stays downstream of this fixture.",
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
