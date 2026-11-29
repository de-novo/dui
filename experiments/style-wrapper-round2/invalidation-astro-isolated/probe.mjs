// Full, route, and neutral on one AstroPaper scratch.
// Each warm edit is armed only after the previous restore is in the model and on screen.
// Direct renderDom records come from the renderer-entry binary. No donor checkout is written.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { chromium } from "playwright-core";
import { installSourceModelProbe } from "./hooks.mjs";
import {
  priorTimings,
  rendererEntryBinarySha256,
  lanes,
  widths,
  editsPerPage,
  changedInstance,
  editSchedule,
  compactOverlay,
  compactWire,
  compactInvocations,
  judge,
  modelHash,
  modelDiff,
  strip,
  serverEvent,
} from "./score.mjs";

const project = path.resolve(process.env.PROJECT || "");
const binary = process.env.BIN;
const outDir = path.resolve(process.env.OUT || "");
const astroModel = process.env.ASTRO_MODEL || "";
const overlayPath = process.env.OVERLAY || "/home/user/h3-invalidation-paired/experiment/overlay.py";
const hotPath = process.env.HOT || "/home/user/h3-renderer-entry/checkout/crates/dui/src/viewer/hot_reload.rs";
const deadline = 8000;
const fileRel = "src/pages/index.astro";
const needle = "Mingalaba";
const forbidden = [
  "/home/user/dui",
  "/home/user/astro-paper",
  "/home/user/h3-invalidation-workloads",
  "/home/user/h3-invalidation-paired/checkout",
  "/home/user/h3-renderer-entry/checkout",
];

function sha256File(file) {
  const hash = crypto.createHash("sha256");
  hash.update(fs.readFileSync(file));
  return hash.digest("hex");
}

function sha256Text(text) {
  return crypto.createHash("sha256").update(text).digest("hex");
}

function fileHas(file, text) {
  const needleBytes = Buffer.from(text);
  const fd = fs.openSync(file, "r");
  try {
    const size = fs.fstatSync(fd).size;
    const chunk = Buffer.alloc(1024 * 1024);
    let carry = Buffer.alloc(0);
    for (let offset = 0; offset < size; offset += chunk.length) {
      const n = fs.readSync(fd, chunk, 0, chunk.length, offset);
      const view = Buffer.concat([carry, chunk.subarray(0, n)]);
      if (view.includes(needleBytes)) return true;
      carry = view.subarray(Math.max(0, view.length - needleBytes.length));
    }
    return false;
  } finally {
    fs.closeSync(fd);
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function optionalHash(file) {
  if (!file || !fs.existsSync(file)) return null;
  return sha256File(file);
}

const home = path.join(outDir, "home");
fs.mkdirSync(home, { recursive: true });
const abs = path.join(project, fileRel);
const original = fs.readFileSync(abs);
const binarySha = sha256File(binary);
const overlaySha = optionalHash(overlayPath);
const hotSha = optionalHash(hotPath);
const astroModelSha = optionalHash(astroModel);

const report = {
  role: "invalidation-astro-isolated",
  question:
    "After the previous restore is confirmed in the model and the DOM, does the next edit window stay one adjacent patch for full, route, and neutral at both widths, with one direct renderDom return per affected instance, a fresh oracle, a visible marker, and the two-frame clock?",
  priorTimings,
  speedClaim: null,
  pins: {
    project,
    binary,
    binarySha256: binarySha,
    rendererEntryBinarySha256,
    rendererEntryHashAgrees: binarySha === rendererEntryBinarySha256,
    historicalBinarySha256: priorTimings.binarySha256,
    usedHistoricalBinary: binarySha === priorTimings.binarySha256,
    hasRendererSink: fileHas(binary, "__duiRendererInvocations"),
    hasLaneEnv: fileHas(binary, "DUI_INVALIDATION_LANE"),
    overlayPath,
    overlaySha256: overlaySha,
    hotPath,
    hotReloadSha256: hotSha,
    hotHasSelect: hotSha ? fs.readFileSync(hotPath, "utf8").includes("fn select_invalidation") : false,
    astroModel: astroModel || null,
    astroModelSha256: astroModelSha,
    revision: execFileSync("git", ["-C", project, "rev-parse", "HEAD"], { encoding: "utf8" }).trim(),
    porcelain: execFileSync("git", ["-C", project, "status", "--porcelain"], { encoding: "utf8" }),
    indexSha256: sha256File(abs),
    needle,
    file: fileRel,
    lanes,
    widths,
    editsPerPage,
    deadlineMs: deadline,
    clock: "two-frame",
    gate: "dom-and-model",
    changedInstance,
    node: process.version,
    scheduleHash: sha256Text(JSON.stringify(
      lanes.flatMap((lane) => widths.flatMap((spec) => {
        const rows = [];
        for (let index = 1; index <= editsPerPage; index += 1) rows.push({ lane, ...editSchedule(spec.width, index) });
        return rows;
      })),
    )),
  },
  arms: [],
  failure: null,
  restored: false,
};
report.pins.revisionAgrees = report.pins.revision === priorTimings.astroPaper;

function failPins() {
  if (forbidden.some((root) => project === root || project.startsWith(`${root}/`))) {
    throw new Error(`refusing to edit donor path ${project}`);
  }
  if (!report.pins.hasRendererSink) throw new Error("binary has no renderer-invocation sink");
  if (!report.pins.revisionAgrees) throw new Error(`fixture ${report.pins.revision} is not the pinned AstroPaper revision`);
  if (report.pins.porcelain.trim()) throw new Error("fixture porcelain is not empty");
  if (original.toString("utf8").split(needle).length - 1 !== 1) throw new Error("Mingalaba needle count is not 1");
}

async function compareOracle(page) {
  const savedState = path.join(outDir, "baseline-source-state.json");
  if (!astroModel || !fs.existsSync(astroModel)) {
    return { missing: true, reason: "astro-model", agrees: false, freshHash: null, watcherHash: null, freshKind: null, watcherRevision: null, diff: [] };
  }
  if (!fs.existsSync(savedState)) {
    return { missing: true, reason: "baseline-state", agrees: false, freshHash: null, watcherHash: null, freshKind: "astro-source-state", watcherRevision: null, diff: [] };
  }
  const raw = execFileSync(process.execPath, [astroModel, project, savedState], {
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
  });
  const freshBody = JSON.parse(raw).model;
  if (!freshBody) {
    return { missing: true, reason: "fresh-no-model", agrees: false, freshHash: null, watcherHash: null, freshKind: "astro-source-state", watcherRevision: null, diff: [] };
  }
  const freshHash = modelHash(freshBody);
  const modelUrl = await page.evaluate(() => globalThis.__modelUrl ?? null);
  if (!modelUrl) {
    return { missing: true, reason: "model-url", agrees: false, freshHash, watcherHash: null, freshKind: "astro-source-state", watcherRevision: null, diff: [] };
  }
  const snapshotUrl = new URL(modelUrl);
  for (const key of [...snapshotUrl.searchParams.keys()]) {
    if (key !== "run") snapshotUrl.searchParams.delete(key);
  }
  const response = await fetch(snapshotUrl);
  if (!response.ok) {
    return { missing: true, reason: `http-${response.status}`, agrees: false, freshHash, watcherHash: null, freshKind: "astro-source-state", watcherRevision: null, diff: [] };
  }
  const snapshot = await response.json();
  if (!snapshot.model) {
    return { missing: true, reason: "no-model", agrees: false, freshHash, watcherHash: null, freshKind: "astro-source-state", watcherRevision: snapshot.revision ?? null, diff: [] };
  }
  const watcherHash = modelHash(snapshot.model);
  const agrees = freshHash === watcherHash;
  return {
    missing: false,
    reason: null,
    agrees,
    freshHash,
    watcherHash,
    freshKind: "astro-source-state",
    watcherRevision: snapshot.revision ?? null,
    diff: agrees ? [] : modelDiff(strip(freshBody), strip(snapshot.model)),
  };
}

let browser;
try {
  failPins();
  browser = await chromium.launch({
    executablePath: "/usr/bin/google-chrome",
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  report.pins.chrome = await browser.version();

  async function openPage(url, width, height) {
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    try {
    await page.addInitScript(installSourceModelProbe);
    const target = new URL(url);
    target.searchParams.set("view", "overview");
    target.searchParams.set("screen", changedInstance);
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
    }, changedInstance);
    await sleep(200);
    await page.waitForFunction((screenId) => window.__probeVisible("Mingalaba", screenId), changedInstance, {
      timeout: 180000,
    });
    const opened = await page.evaluate(() => {
      const sink = window.__duiRendererInvocations;
      const invocations = Array.isArray(sink) ? sink.slice() : null;
      if (Array.isArray(sink)) sink.length = 0;
      const mounted = [
        ...document.querySelectorAll("[data-id], [data-screen-id], .screen-card, .mobile-deck-card"),
      ].map(
        (node) =>
          node.closest("[data-id]")?.getAttribute("data-id") ??
          node.getAttribute("data-id") ??
          node.dataset.screenId ??
          "",
      );
      return {
        startup: window.__wire.map(window.__probeSnap),
        invocations,
        mounted: [...new Set(mounted.filter(Boolean))],
      };
    });
    return { page, ...opened };
    } catch (error) {
      await page.close();
      throw error;
    }
  }

  async function runWidth(url, lane, spec, traces) {
    const arm = {
      lane,
      width: spec.width,
      height: spec.height,
      binarySha256: binarySha,
      overlaySha256: overlaySha,
      hotReloadSha256: hotSha,
      scheduled: editsPerPage,
      startup: null,
      startupInvocations: null,
      pageInstrumented: false,
      mounted: [],
      samples: [],
      drained: false,
      failure: null,
    };
    report.arms.push(arm);
    let page;
    let opened;
    try {
      opened = await openPage(url, spec.width, spec.height);
      page = opened.page;
    } catch (error) {
      arm.failure = String(error && error.stack ? error.stack : error);
      fs.writeFileSync(abs, original);
      return arm;
    }
    const { startup, invocations, mounted } = opened;
    arm.startup = (startup ?? []).map((entry) => ({
      kind: entry.kind,
      revision: entry.revision,
      baseRevision: entry.baseRevision,
      lane: entry.lane,
      affectedCount: entry.affectedCount,
      hasModel: entry.hasModel,
      hasPatch: entry.hasPatch,
      watch: entry.watch,
    }));
    arm.startupInvocations = compactInvocations(invocations);
    arm.pageInstrumented = Boolean(invocations && invocations.length > 0);
    arm.mounted = mounted;
    let pendingRestoreAt = null;
    try {
      for (let index = 1; index <= editsPerPage; index += 1) {
        const scheduled = editSchedule(spec.width, index);
        const source = fs.readFileSync(abs, "utf8");
        if (source.split(needle).length - 1 !== 1) throw new Error(`needle count before ${lane} ${scheduled.marker} is not 1`);
        if (index > 1) {
          const previous = arm.samples[arm.samples.length - 1];
          if (!previous.restoreGate?.confirmed || !previous.restoreGate.model || !previous.restoreGate.dom) {
            throw new Error(`${lane} ${spec.width} refused edit ${index}: previous restore was not confirmed in the model and the DOM`);
          }
        }
        const armed = await page.evaluate(
          ({ pendingRestoreAt: since, marker: text, screenId, timeout }) => {
            const gapInvocations = Array.isArray(window.__duiRendererInvocations)
              ? window.__duiRendererInvocations.slice()
              : null;
            if (Array.isArray(window.__duiRendererInvocations)) window.__duiRendererInvocations.length = 0;
            const result = window.__armEdit({ pendingRestoreAt: since, marker: text, screenId, timeout });
            return { ...result, gapInvocations };
          },
          { pendingRestoreAt, marker: scheduled.marker, screenId: changedInstance, timeout: deadline },
        );
        if (arm.samples.length) {
          const previous = arm.samples[arm.samples.length - 1];
          previous.gap = compactWire(armed.gap);
          previous.gapOverlay = compactOverlay(armed.gapRenderIds);
          previous.gapInvocations = compactInvocations(armed.gapInvocations);
        }
        const editLog = traces.length;
        const editWriteAt = Date.now();
        fs.writeFileSync(abs, source.replace(needle, scheduled.marker));
        const result = await page
          .waitForFunction(() => window.__result, null, { timeout: deadline + 4000 })
          .then((handle) => handle.jsonValue());
        let oracle = { missing: true, reason: "not-run", agrees: false, freshHash: null, watcherHash: null, freshKind: null, watcherRevision: null, diff: [] };
        if (result?.visible) {
          try {
            oracle = await compareOracle(page);
          } catch (error) {
            oracle = {
              missing: true,
              reason: String(error && error.message ? error.message : error).slice(0, 240),
              agrees: false,
              freshHash: null,
              watcherHash: null,
              freshKind: null,
              watcherRevision: null,
              diff: [],
            };
          }
        }
        const restoreLog = traces.length;
        const restoreWriteAt = Date.now();
        fs.writeFileSync(abs, original);
        const sample = {
          index,
          warm: index > 1,
          marker: scheduled.marker,
          visible: Boolean(result?.visible),
          twoFrame: Boolean(result?.visible && result?.domAt != null),
          heading: result?.heading ?? "",
          armedAt: armed.armedAt,
          editWriteAt,
          visibleAt: result?.at ?? null,
          domAt: result?.domAt ?? null,
          restoreWriteAt,
          window: compactWire(result?.windowResponses),
          overlay: compactOverlay(result?.renderIds),
          invocations: compactInvocations(result?.invocations),
          oracle,
          editServer: serverEvent(traces.slice(editLog, restoreLog).find((event) => event.kind === "hot-edit")),
          restoreServer: null,
          gap: null,
          gapOverlay: null,
          gapInvocations: null,
          restoreGate: null,
        };
        arm.samples.push(sample);
        if (!sample.visible) throw new Error(`${lane} ${scheduled.marker} was not visible`);
        await page.waitForFunction(
          ({ since, screenId }) => window.__restoreReady(since, screenId),
          { since: restoreWriteAt, screenId: changedInstance },
          { timeout: deadline },
        );
        sample.restoreGate = await page.evaluate(
          ({ since, screenId }) => window.__restoreEvidence(since, screenId),
          { since: restoreWriteAt, screenId: changedInstance },
        );
        sample.restoreServer = serverEvent(traces.slice(restoreLog).find((event) => event.kind === "hot-edit"));
        pendingRestoreAt = restoreWriteAt - 30;
        console.error(
          `${lane} ${spec.width} ${sample.index} visible=${sample.visible} patches=${sample.window?.patchCount} returns=${sample.invocations.returns} oracle=${sample.oracle.agrees} gate=${sample.restoreGate?.confirmed}`,
        );
      }
      const tail = await page.evaluate(
        (since) => ({
          gap: window.__wire.filter((entry) => entry.parsedAt >= since).map(window.__probeSnap),
          renders: window.__renderEvents.filter((entry) => entry.at >= since).map((entry) => entry.id),
          invocations: Array.isArray(window.__duiRendererInvocations) ? window.__duiRendererInvocations.slice() : null,
        }),
        pendingRestoreAt,
      );
      const last = arm.samples[arm.samples.length - 1];
      if (last && last.gap == null) {
        last.gap = compactWire(tail.gap);
        last.gapOverlay = compactOverlay(tail.renders);
        last.gapInvocations = compactInvocations(tail.invocations);
      }
      arm.drained = arm.samples.length === editsPerPage && arm.samples.every((sample) => sample.restoreGate?.confirmed === true);
      return arm;
    } catch (error) {
      arm.failure = String(error && error.stack ? error.stack : error);
      return arm;
    } finally {
      fs.writeFileSync(abs, original);
      await page.close();
    }
  }

  for (const lane of lanes) {
    if (!fs.readFileSync(abs).equals(original)) throw new Error(`fixture dirty before ${lane}`);
    const mapEnv = { ...process.env, HOME: path.join(home, lane), DUI_CHROMIUM: "/unavailable", DUI_HOT_TIMING: "" };
    fs.mkdirSync(mapEnv.HOME, { recursive: true });
    const mappedRaw = execFileSync(binary, ["map", project], {
      env: mapEnv,
      encoding: "utf8",
      maxBuffer: 512 * 1024 * 1024,
    });
    const start = mappedRaw.indexOf("{");
    const end = mappedRaw.lastIndexOf("}");
    if (start < 0 || end < start) throw new Error(`map output is not JSON: ${mappedRaw.slice(-400)}`);
    const mapped = JSON.parse(mappedRaw.slice(start, end + 1));
    const baselineState = path.join(mapped.output, "astro-source-state.json");
    if (fs.existsSync(baselineState)) fs.copyFileSync(baselineState, path.join(outDir, "baseline-source-state.json"));
    const modelFile = path.join(mapped.output, "source-model.json");
    const baseHash = fs.existsSync(modelFile) ? sha256File(modelFile) : null;
    const traces = [];
    const server = spawn(binary, ["serve", mapped.output], {
      env: {
        ...process.env,
        HOME: mapEnv.HOME,
        DUI_CHROMIUM: "/unavailable",
        DUI_HOT_TIMING: "1",
        DUI_INVALIDATION_LANE: lane,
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
          if (event.kind === "hot-edit") traces.push(event);
        } catch {
          /* server diagnostics are not all JSON */
        }
      }
    });
    let url;
    try {
      for (let i = 0; i < 400 && !url; i += 1) {
        url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
        if (!url) await sleep(50);
      }
      if (!url) throw new Error(`${lane} serve URL missing: ${stdout.slice(-400)}`);
      if (!report.pins.serveUrls) report.pins.serveUrls = [];
      report.pins.serveUrls.push(url);
      for (const spec of widths) {
        const arm = await runWidth(url, lane, spec, traces);
        arm.baseFileSha256 = baseHash;
        arm.archiveAgrees = baseHash === priorTimings.archiveSha256;
        console.error(`${lane} ${spec.width} drained=${arm.drained} failure=${arm.failure ? "yes" : "no"}`);
      }
    } catch (error) {
      report.arms.push({
        lane,
        width: null,
        binarySha256: binarySha,
        overlaySha256: overlaySha,
        hotReloadSha256: hotSha,
        scheduled: editsPerPage,
        samples: [],
        failure: String(error && error.stack ? error.stack : error),
      });
    } finally {
      fs.writeFileSync(abs, original);
      server.kill("SIGTERM");
      await Promise.race([new Promise((resolve) => server.once("exit", resolve)), sleep(2000)]);
      if (server.exitCode == null && server.signalCode == null) server.kill("SIGKILL");
    }
  }
  report.pins.overlaySha256After = optionalHash(overlayPath);
  report.pins.hotReloadSha256After = optionalHash(hotPath);
  report.pins.binarySha256After = sha256File(binary);
  report.verdict = judge(report);
} catch (error) {
  report.failure = String(error && error.stack ? error.stack : error);
  if (report.arms.length && !report.verdict) {
    try {
      report.verdict = judge(report);
    } catch {
      /* partial arms stay without a verdict */
    }
  }
} finally {
  try {
    fs.writeFileSync(abs, original);
  } catch (error) {
    report.failure = `${report.failure ?? ""}\nrestore write failed: ${error}`;
  }
  report.restored = fs.readFileSync(abs).equals(original);
  report.pins.indexSha256After = sha256File(abs);
  if (!report.verdict && report.arms.length) {
    try {
      report.verdict = judge(report);
    } catch {
      /* leave the partial file */
    }
  }
  await browser?.close();
  fs.writeFileSync(path.join(outDir, "result.json"), `${JSON.stringify(report, null, 2)}\n`);
}

const line = {
  failure: report.failure,
  restored: report.restored,
  sameBinary: report.verdict?.sameBinary ?? null,
  sameOverlay: report.verdict?.sameOverlay ?? null,
  rendererEntryHashAgrees: report.pins.rendererEntryHashAgrees,
  cold: report.verdict?.cold ?? null,
  warm: report.verdict?.warm ?? null,
  missing: report.verdict?.missing?.length ?? null,
  speedClaim: null,
};
console.log(JSON.stringify(line));
if (report.failure || !report.restored || report.arms.some((arm) => arm.failure)) process.exit(1);
