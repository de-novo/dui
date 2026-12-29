// Compare shadow projections with the shared layout of the executed model at both sizes.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync, type ChildProcess } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { findChrome, type ChromiumPage } from "./chromium-page.mts";
import { withGpuiChromium, gpuiViewports } from "./verify-gpui-viewer.mts";
import { openFixture, layoutBoxes } from "./gpui-fixture.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const evidence = process.env.EVIDENCE_DIR;
const widths = [
  [1440, 920, "desktop-1440x920"],
  [390, 844, "mobile-390x844"],
] as const;

const stage = mkdtempSync(join(tmpdir(), "dui-shadow-boundaries-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/shadow-host-boundaries"), project, { recursive: true });
const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const result = (await page.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })) as { result?: { value?: T } };
  return result.result?.value as T;
}

type Card = { text: string; status: string; placeholders: number };

async function screenshot(page: ChromiumPage, file: string) {
  const shot = (await page.call("Page.captureScreenshot", { format: "png" })) as { data?: string };
  writeFileSync(file, Buffer.from(String(shot.data), "base64"));
}

type Frame = { data: Buffer; at: number };

function record(page: ChromiumPage) {
  const frames: Frame[] = [];
  let stoppedAt = 0;
  const onMessage = (event: MessageEvent) => {
    const message = JSON.parse(String(event.data)) as {
      method?: string;
      params?: { data?: string; sessionId?: number };
    };
    if (message.method !== "Page.screencastFrame" || !message.params?.data) return;
    frames.push({ data: Buffer.from(message.params.data, "base64"), at: performance.now() });
    void page.call("Page.screencastFrameAck", { sessionId: message.params.sessionId });
  };
  page.ws.addEventListener("message", onMessage);
  return {
    frames,
    async start(width: number, height: number) {
      await page.call("Page.startScreencast", {
        format: "jpeg",
        quality: 70,
        everyNthFrame: 1,
        maxWidth: width,
        maxHeight: height,
      });
    },
    async stop() {
      await page.call("Page.stopScreencast");
      stoppedAt = performance.now();
      page.ws.removeEventListener("message", onMessage);
    },
    stopAt: () => stoppedAt,
  };
}

// Screencast frames only arrive on repaints, so a constant input frame rate would
// compress long static states and stretch the execution swap. Real wall-clock
// pacing keeps the static fallback visible for as long as it truly painted.
function encodeVideo(frames: Frame[], stopAt: number, width: number, height: number, file: string) {
  const framesDir = mkdtempSync(join(tmpdir(), "dui-shadow-frames-"));
  try {
    const lines = ["ffconcat version 1.0"];
    frames.forEach((frame, index) => {
      const name = `frame-${String(index).padStart(4, "0")}.jpg`;
      writeFileSync(join(framesDir, name), frame.data);
      const next =
        index + 1 < frames.length ? frames[index + 1].at : Math.max(stopAt, frame.at + 900);
      const duration = Math.max(0.12, (next - frame.at) / 1000);
      lines.push(`file '${name}'`, `duration ${duration.toFixed(3)}`);
    });
    lines.push(`file 'frame-${String(frames.length - 1).padStart(4, "0")}.jpg'`);
    const list = join(framesDir, "frames.txt");
    writeFileSync(list, lines.join("\n"));
    const encoded = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-f",
        "concat",
        "-safe",
        "0",
        "-i",
        list,
        "-vf",
        `scale=${width}:${height}`,
        "-c:v",
        "libx264",
        "-preset",
        "medium",
        "-crf",
        "23",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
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

type HostEvidence = {
  control: string;
  mode: string;
  projection: string;
  slots: number;
  sheets: string[];
  omittedCause?: string;
};

function hostEvidence(model: any): HostEvidence[] {
  const hosts: any[] = [];
  const walk = (node: any) => {
    if (node && typeof node === "object") {
      if (node.shadowRoot) hosts.push(node);
      for (const child of node.children ?? []) walk(child);
    }
  };
  walk(model.components[0].root);
  return hosts.map((host) => {
    const props = Object.fromEntries(
      Object.entries(host.props ?? {}).map(([key, value]: [string, any]) => [
        key,
        value && typeof value === "object" && "value" in value ? value.value : value,
      ]),
    );
    const shadow = host.shadowRoot;
    return {
      control: String(props.id ?? "?"),
      mode: shadow.mode,
      projection: shadow.projection,
      slots: Array.isArray(shadow.slots) ? shadow.slots.length : 0,
      sheets: Array.isArray(shadow.styleSheets)
        ? shadow.styleSheets.map((sheet: any) => `${sheet.kind}/${sheet.status}`)
        : [],
      omittedCause: shadow.omittedCause,
    };
  });
}

function assertCard(card: Card, width: number) {
  assert.ok(
    /Exact light child/.test(card.text),
    `${width}: exact default-slot light child must render`,
  );
  assert.ok(
    /No shadow root light child/.test(card.text),
    `${width}: host without a shadow root must render its light child`,
  );
  assert.ok(
    !/Unnamed light child/.test(card.text),
    `${width}: named-slot host light children must not be credited`,
  );
  assert.ok(
    !/Closed host light child/.test(card.text),
    `${width}: closed host light children must not be credited`,
  );
  assert.ok(
    !/Scoped host light child/.test(card.text),
    `${width}: scoped host light children must not be credited`,
  );
  assert.ok(!/closed-secret/.test(card.text), `${width}: closed shadow content must never leak`);
  assert.ok(
    !/Shadow evidence/.test(card.text),
    `${width}: generated shadow content must not be attributed to a source box`,
  );
  assert.ok(
    !/private-live-identifier/.test(card.text),
    `${width}: the visually empty live region stays private`,
  );
  assert.equal(
    card.placeholders,
    4,
    `${width}: exactly the named/nested/closed/scoped hosts need placeholders, saw ${card.placeholders}`,
  );
  assert.ok(
    /shadow-root-unresolved/.test(card.status),
    `${width}: card must be unverified with shadow-root-unresolved, saw ${card.status}`,
  );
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
    placeholders: number;
    hosts: HostEvidence[];
  }[] = [];

  await withGpuiChromium(gpuiViewports[0], async (page) => {
    for (const [width, height, name] of widths) {
      const video = evidence ? record(page) : undefined;
      await page.call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: width < 600,
      });
      await video?.start(width, height);
      const read = await openFixture(page, url, "route:/", width, height);
      const { model, execution } = await read("Exact light child", 60000);
      assert.equal(execution.status, "executed", execution.reason ?? "no execution");
      const boxes = layoutBoxes(binary, stage, model, width, height);
      const card = {
        status: execution.verification?.reason ?? "",
        placeholders: boxes.filter((box) =>
          box.unresolved.includes("shadow root content is unknown"),
        ).length,
        text: boxes
          .filter((box) => box.visible)
          .flatMap((box) => box.textLines.map((line) => line.text))
          .join(" "),
      };
      await evaluate(
        page,
        "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
      );
      await new Promise((resolve) => setTimeout(resolve, 1200));
      await video?.stop();
      assertCard(card, width);
      if (evidence) {
        mkdirSync(evidence, { recursive: true });
        await screenshot(page, join(evidence, `${name}.png`));
        assert.ok(video && video.frames.length > 0, `${name} recording has no frames`);
        encodeVideo(video.frames, video.stopAt(), width, height, join(evidence, `${name}.mp4`));
      }

      const hosts = hostEvidence(model);
      const byControl = new Map(hosts.map((host) => [host.control, host]));
      assert.equal(byControl.get("exact")?.projection, "default-slot", `${width}: exact`);
      assert.equal(byControl.get("named")?.projection, "represented", `${width}: named`);
      assert.equal(byControl.get("named")?.slots, 2, `${width}: named slots`);
      assert.equal(byControl.get("nested")?.projection, "represented", `${width}: nested`);
      assert.equal(byControl.get("closed")?.projection, "omitted", `${width}: closed`);
      assert.equal(byControl.get("closed")?.omittedCause, "closed", `${width}: closed cause`);
      assert.equal(byControl.get("scoped")?.projection, "represented", `${width}: scoped`);
      assert.ok(
        byControl.get("scoped")?.sheets.includes("style/readable"),
        `${width}: scoped tree sheet readable: ${JSON.stringify(byControl.get("scoped"))}`,
      );
      assert.ok(
        byControl.get("scoped")?.sheets.includes("adopted/readable"),
        `${width}: scoped adopted sheet readable: ${JSON.stringify(byControl.get("scoped"))}`,
      );
      assert.equal(byControl.get("live")?.projection, "empty-live-region", `${width}: live region`);
      assert.ok(
        !JSON.stringify(model).includes("closed-secret"),
        `${width}: closed content must not leak into the model`,
      );
      runs.push({ name, width, height, placeholders: card.placeholders, hosts });
    }
  });

  const report = {
    ok: true,
    fixture: "fixtures/shadow-host-boundaries",
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Shadow host boundary controls",
      "",
      "Public fixture `fixtures/shadow-host-boundaries`. Recordings show the GPUI archive. The execution API and shared layout verify projection and the `shadow-root-unresolved` reason at both viewports.",
      "",
      "| Viewport | Placeholders | Exact light child | Closed/scoped light children | Closed content |",
      "| --- | ---: | --- | --- | --- |",
    ];
    for (const run of runs) {
      lines.push(
        `| ${run.width}×${run.height} | ${run.placeholders} | rendered | not credited | absent |`,
      );
    }
    lines.push(
      "",
      "The exact default-slot control keeps its light child in assignment order. Named-slot, nested, scoped and closed hosts render placeholders instead of crediting light children. The closed root stays `omitted` with cause `closed`; its text never appears in the card or the executed model. Scoped sheet evidence records the tree-owned `style` sheet before the adopted `:host` sheet. The empty live-region proof renders no light children and no placeholder.",
      "",
    );
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
  }
  console.log(JSON.stringify(report));
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
