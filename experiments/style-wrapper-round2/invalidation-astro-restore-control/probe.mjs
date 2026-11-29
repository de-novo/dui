// One full-lane AstroPaper page, two arms. Does not edit a donor checkout.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { chromium } from "playwright-core";
import { installSourceModelProbe } from "./hooks.mjs";
import { judge, priorTimings } from "./summarize.mjs";

const project = path.resolve(process.env.PROJECT || "");
const binary = process.env.BIN;
const outDir = path.resolve(process.env.OUT || "");
const expectedBinary = priorTimings.binarySha256;
const expectedRev = priorTimings.astroPaper;
const screen = "route:/";
const width = 1440;
const height = 920;
const editsPerArm = 7;
const pauseMs = 150;
const deadline = 8000;
const needle = "Mingalaba";
const fileRel = "src/pages/index.astro";
const forbidden = [
  "/home/user/dui",
  "/home/user/astro-paper",
  "/home/user/h3-invalidation-workloads",
  "/home/user/h3-invalidation-paired/checkout",
];

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function compactTrace(event) {
  if (!event || typeof event !== "object" || !event.kind) return null;
  const out = { kind: event.kind };
  for (const key of ["extractionMs", "diffMs", "projectionMs", "publishMs", "scanMs", "reusedFiles", "lane", "reason", "revision"]) {
    if (event[key] != null && typeof event[key] !== "object") out[key] = event[key];
  }
  if (Array.isArray(event.changedFiles)) out.changedFiles = event.changedFiles.slice(0, 8);
  if (Array.isArray(event.parsedFiles)) out.parsedFiles = event.parsedFiles.length;
  else if (typeof event.parsedFiles === "number") out.parsedFiles = event.parsedFiles;
  if (Array.isArray(event.affectedComponents)) out.affectedCount = event.affectedComponents.length;
  if (Array.isArray(event.affectedScreens)) out.screenCount = event.affectedScreens.length;
  return out;
}

function pairHotEdits(samples, events) {
  const edits = events.filter((event) => event.kind === "hot-edit");
  const paired = edits.length === samples.length * 2;
  if (!paired) return { paired, count: edits.length };
  samples.forEach((sample, index) => {
    sample.editTrace = compactTrace(edits[index * 2]);
    sample.restoreTrace = compactTrace(edits[index * 2 + 1]);
  });
  return { paired, count: edits.length };
}

const home = path.join(outDir, "home");
fs.mkdirSync(home, { recursive: true });
const abs = path.join(project, fileRel);
const original = fs.readFileSync(abs);
const report = {
  role: "invalidation-astro-restore-control",
  priorTimings,
  pins: {
    project,
    binary,
    expectedBinarySha256: expectedBinary,
    binarySha256: sha256(fs.readFileSync(binary)),
    revision: execFileSync("git", ["-C", project, "rev-parse", "HEAD"], { encoding: "utf8" }).trim(),
    porcelain: execFileSync("git", ["-C", project, "status", "--porcelain"], { encoding: "utf8" }),
    indexSha256: sha256(original),
    needle,
    file: fileRel,
    lane: "full",
    width,
    height,
    editsPerArm,
    pauseMs,
    deadlineMs: deadline,
    node: process.version,
  },
  arms: [],
  failure: null,
  restored: false,
};
report.pins.binaryAgrees = report.pins.binarySha256 === expectedBinary;
report.pins.revisionAgrees = report.pins.revision === expectedRev;

function failPins() {
  if (forbidden.some((root) => project === root || project.startsWith(`${root}/`))) {
    throw new Error(`refusing to edit donor path ${project}`);
  }
  if (!report.pins.binaryAgrees) throw new Error(`binary ${report.pins.binarySha256} is not the pinned renderer`);
  if (!report.pins.revisionAgrees) throw new Error(`fixture ${report.pins.revision} is not the pinned AstroPaper revision`);
  if (report.pins.porcelain.trim()) throw new Error("fixture porcelain is not empty");
  if (original.toString("utf8").split(needle).length - 1 !== 1) throw new Error("Mingalaba needle count is not 1");
}

let server;
let browser;
const traces = [];
try {
  failPins();
  const mapEnv = { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable", DUI_HOT_TIMING: "" };
  const mappedRaw = execFileSync(binary, ["map", project], {
    env: mapEnv,
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
  });
  const start = mappedRaw.indexOf("{");
  const end = mappedRaw.lastIndexOf("}");
  if (start < 0 || end < start) throw new Error(`map output is not JSON: ${mappedRaw.slice(-400)}`);
  const mapped = JSON.parse(mappedRaw.slice(start, end + 1));
  report.pins.mapOutput = mapped.output;
  server = spawn(binary, ["serve", mapped.output], {
    env: {
      ...process.env,
      HOME: home,
      DUI_CHROMIUM: "/unavailable",
      DUI_HOT_TIMING: "1",
      DUI_INVALIDATION_LANE: "full",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  server.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  server.stderr.on("data", (chunk) => {
    stderr += chunk;
    let endl;
    while ((endl = stderr.indexOf("\n")) >= 0) {
      const line = stderr.slice(0, endl);
      stderr = stderr.slice(endl + 1);
      try {
        const event = JSON.parse(line);
        if (event.kind) traces.push(event);
      } catch {
        /* server diagnostics are not all JSON */
      }
    }
  });
  let url;
  for (let i = 0; i < 400 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error(`serve URL missing: ${stdout.slice(-400)}`);
  report.pins.serveUrl = url;
  browser = await chromium.launch({
    executablePath: "/usr/bin/google-chrome",
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  report.pins.chrome = await browser.version();

  async function openPage() {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    await page.addInitScript(installSourceModelProbe);
    const target = new URL(url);
    target.searchParams.set("view", "overview");
    target.searchParams.set("screen", screen);
    target.searchParams.set("width", String(width));
    target.searchParams.set("height", String(height));
    await page.goto(String(target));
    await page.waitForFunction(
      () => [...document.querySelectorAll(".approximate-model-content")].some((host) => host.shadowRoot?.textContent),
      null,
      { timeout: 180000 },
    );
    await page.evaluate((screenId) => {
      const cards = [...document.querySelectorAll("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")];
      const card = cards.find((node) => {
        const identity =
          node.closest("[data-id]")?.getAttribute("data-id") ??
          node.getAttribute("data-id") ??
          node.dataset.screenId ??
          "";
        return identity === screenId;
      });
      card?.scrollIntoView({ block: "center", inline: "center" });
    }, screen);
    await sleep(200);
    await page.waitForFunction((screenId) => window.__probeVisible("Mingalaba", screenId), screen, { timeout: 180000 });
    const startup = await page.evaluate(() => window.__wire.map(window.__probeSnap));
    return { page, startup };
  }

  async function runArm(arm) {
    const record = { arm, startup: null, samples: [], drained: false };
    report.arms.push(record);
    const { page, startup } = await openPage();
    record.startup = startup.map((entry) => ({
      kind: entry.kind,
      revision: entry.revision,
      baseRevision: entry.baseRevision,
      hasModel: entry.hasModel,
      hasPatch: entry.hasPatch,
      hasGraphPatch: entry.hasGraphPatch,
      watch: entry.watch,
      affectedCount: entry.affectedCount,
      parsedAt: entry.parsedAt,
      applyReturnedAt: entry.applyReturnedAt,
    }));
    const samples = record.samples;
    let pendingRestoreAt = null;
    try {
      for (let index = 0; index < editsPerArm; index += 1) {
        const marker = `Trace ${width} ${String(index + 1).padStart(2, "0")}`;
        const source = fs.readFileSync(abs, "utf8");
        if (source.split(needle).length - 1 !== 1) throw new Error(`needle count before ${arm} ${marker} is not 1`);
        const armed = await page.evaluate(
          ({ pendingRestoreAt: since, marker: text, screenId, timeout }) =>
            window.__armEdit({ pendingRestoreAt: since, marker: text, screenId, timeout }),
          { pendingRestoreAt, marker, screenId: screen, timeout: deadline },
        );
        if (samples.length) {
          const previous = samples[samples.length - 1];
          previous.gapResponses = armed.gap;
          previous.gapRenderIds = armed.gapRenderIds;
          previous.restoreEvents = traces.slice(previous.restoreLog).map(compactTrace).filter(Boolean);
        }
        const editLog = traces.length;
        const editWriteAt = Date.now();
        fs.writeFileSync(abs, source.replace(needle, marker));
        const editWriteDoneAt = Date.now();
        const result = await page
          .waitForFunction(() => window.__result, null, { timeout: deadline + 4000 })
          .then((handle) => handle.jsonValue());
        const restoreLog = traces.length;
        const restoreWriteAt = Date.now();
        fs.writeFileSync(abs, original);
        const restoreWriteDoneAt = Date.now();
        const sample = {
          index: index + 1,
          warm: index > 0,
          marker,
          visible: Boolean(result.visible),
          heading: result.heading,
          armedAt: armed.armedAt,
          editWriteAt,
          editWriteDoneAt,
          visibleAt: result.at,
          domAt: result.domAt ?? null,
          restoreWriteAt,
          restoreWriteDoneAt,
          restoreLog,
          windowResponses: result.windowResponses,
          renderIds: result.renderIds,
          gapResponses: [],
          gapRenderIds: [],
          editEvents: traces.slice(editLog, restoreLog).map(compactTrace).filter(Boolean),
          restoreEvents: [],
          gapMode: arm,
          gapWaitMs: null,
          gateVisible: null,
        };
        samples.push(sample);
        if (!sample.visible) throw new Error(`${arm} ${marker} was not visible`);
        const gapStart = Date.now();
        if (arm === "pause-150") {
          await sleep(pauseMs);
          sample.gapWaitMs = Date.now() - gapStart;
        } else {
          await page.waitForFunction(
            ({ since, screenId }) => window.__restoreReady(since, screenId),
            { since: restoreWriteAt, screenId: screen },
            { timeout: deadline },
          );
          sample.gapWaitMs = Date.now() - gapStart;
          sample.gateVisible = true;
        }
        pendingRestoreAt = restoreWriteAt - 30;
        console.error(
          `${arm} ${sample.index} visible=${sample.visible} window=${sample.windowResponses.length} renders=${sample.renderIds.length} gapWaitMs=${sample.gapWaitMs}`,
        );
      }
      const tail = await page.evaluate(
        (since) => ({
          gap: window.__wire.filter((entry) => entry.parsedAt >= since).map(window.__probeSnap),
          renders: window.__renderEvents.filter((entry) => entry.at >= since).map((entry) => entry.id),
        }),
        pendingRestoreAt,
      );
      const last = samples[samples.length - 1];
      last.gapResponses = tail.gap;
      last.gapRenderIds = tail.renders;
      last.restoreEvents = traces.slice(last.restoreLog).map(compactTrace).filter(Boolean);
      for (const sample of samples) delete sample.restoreLog;
      await page.waitForFunction(
        ({ since, screenId }) => window.__restoreReady(since, screenId),
        { since: pendingRestoreAt, screenId: screen },
        { timeout: deadline },
      );
      record.drained = true;
      return record;
    } finally {
      fs.writeFileSync(abs, original);
      await page.close();
    }
  }

  for (const arm of ["pause-150", "wait-restored"]) {
    await runArm(arm);
  }
  const flat = report.arms.flatMap((arm) => arm.samples);
  report.hotEdits = pairHotEdits(flat, traces);
  report.serverHotEdits = traces.filter((event) => event.kind === "hot-edit").map(compactTrace);
  report.verdict = judge(report.arms);
} catch (error) {
  report.failure = String(error && error.stack ? error.stack : error);
  if (report.arms.length) {
    try {
      report.verdict = judge(report.arms);
    } catch {
      /* the partial arms may not be describable */
    }
  }
} finally {
  try {
    fs.writeFileSync(abs, original);
  } catch (error) {
    report.failure = `${report.failure ?? ""}\nrestore write failed: ${error}`;
  }
  const flat = report.arms.flatMap((arm) => arm.samples);
  report.hotEdits = pairHotEdits(flat, traces);
  report.serverHotEdits = traces.filter((event) => event.kind === "hot-edit").map(compactTrace);
  if (!report.verdict && report.arms.some((arm) => arm.samples.length)) {
    try {
      report.verdict = judge(report.arms);
    } catch {
      /* partial samples stay in the result without a label */
    }
  }
  report.restored = fs.readFileSync(abs).equals(original);
  report.pins.indexSha256After = sha256(fs.readFileSync(abs));
  await browser?.close();
  if (server) {
    server.kill("SIGTERM");
    await Promise.race([new Promise((resolve) => server.once("exit", resolve)), sleep(2000)]);
    if (server.exitCode == null) server.kill("SIGKILL");
  }
  fs.writeFileSync(path.join(outDir, "result.json"), `${JSON.stringify(report, null, 2)}\n`);
}

console.log(
  JSON.stringify({
    failure: report.failure,
    restored: report.restored,
    label: report.verdict?.label ?? null,
    pauseHit: report.verdict?.pauseHit ?? null,
    waitHit: report.verdict?.waitHit ?? null,
    binaryAgrees: report.pins.binaryAgrees,
    revisionAgrees: report.pins.revisionAgrees,
  }),
);
if (report.failure || !report.restored) process.exit(1);
