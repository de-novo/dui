// Opt-in /403 latency probe for the pinned replay binary.
// The clock starts when writeFileSync returns and stops at the second frame
// after the marker text range is visible on the selected card. The next write
// waits until that card shows the original heading and the watcher model
// matches the fresh base model, diagnostics included.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { spawn, execFileSync } from "node:child_process";
import { performance } from "node:perf_hooks";
import { chromium } from "playwright-core";
import {
  ARCHIVE_SHA256,
  HISTORICAL_BASE,
  NEEDLE,
  REPLAY_BINARY_SHA256,
  SCREEN,
  TITLE_FILE,
  canonicalText,
  changedCardSet,
  diagnosticView,
  historicalDiagnosticsMatch,
  historicalHits,
  requireOptIn,
} from "./score.mjs";

const deadlineMs = 7000;
const restoreMs = 20000;
const mode = process.argv.includes("verifier") ? "verifier" : process.argv.includes("text") ? "text" : "";
const lane = mode === "verifier" ? "full" : process.argv.find((arg) => ["full", "route", "neutral"].includes(arg)) ?? "";
const project = path.resolve(process.env.PROJECT ?? "");
const binary = process.env.BIN ?? "";
const out = path.resolve(process.env.OUT ?? "");
const forbiddenRoots = [
  "/home/user/dui",
  "/home/user/astro-paper",
  "/home/user/h3-invalidation-paired/checkout",
  "/home/user/h3-invalidation-workloads",
  "/home/user/h3-invalidation-import-replay",
];

if (!requireOptIn(process.argv) || !mode || !lane || !project || !binary || !out) {
  console.error("usage: node probe.mjs --opt-in verifier|text full|route|neutral");
  process.exit(2);
}
if (forbiddenRoots.some((root) => project === root || project.startsWith(`${root}/`))) {
  console.error(`refusing to edit donor path ${project}`);
  process.exit(5);
}

fs.mkdirSync(out, { recursive: true });
const home = path.join(out, "home");
fs.mkdirSync(home, { recursive: true });
const widths = mode === "verifier" ? [{ width: 1440, height: 920, edits: 1 }] : [
  { width: 1440, height: 920, edits: 10 },
  { width: 390, height: 844, edits: 10 },
];

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}
function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
function childEnv(extra = {}) {
  return { PATH: process.env.PATH ?? "", HOME: home, LANG: process.env.LANG || "C.UTF-8", DUI_CHROMIUM: "/unavailable", ...extra };
}
function runModel() {
  const stdout = execFileSync(binary, ["model", project, "src/main.tsx"], {
    env: childEnv(),
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
    timeout: 120000,
  });
  return JSON.parse(stdout);
}
function diffPaths(left, right, prefix, found) {
  if (found.length >= 8) return;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
      found.push({ path: prefix, left: Array.isArray(left) ? left.length : typeof left, right: Array.isArray(right) ? right.length : typeof right });
      return;
    }
    left.forEach((item, index) => diffPaths(item, right[index], `${prefix}[${index}]`, found));
    return;
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    for (const key of [...new Set([...Object.keys(left), ...Object.keys(right)])].sort()) {
      diffPaths(left[key], right[key], prefix ? `${prefix}.${key}` : key, found);
    }
    return;
  }
  if (left !== right) found.push({ path: prefix, left: String(left).slice(0, 80), right: String(right).slice(0, 80) });
}

const binaryBytes = fs.readFileSync(binary);
const binarySha256 = sha256(binaryBytes);
const binaryHasLane = binaryBytes.includes(Buffer.from("DUI_INVALIDATION_LANE"));
const binaryHasRendererSink = binaryBytes.includes(Buffer.from("__duiRendererInvocations"));
const titlePath = path.join(project, TITLE_FILE);
const originalTitle = fs.readFileSync(titlePath);
let failure = null;
let exitCode = 0;
let browser = null;
let server = null;
let chromeVersion = null;
let baseModel = null;
let baseModelHash = null;
let mapFileSha256 = null;
let archiveShaAgrees = false;
let baseModelMatchesPin = false;
const rows = [];

function restoreTitle() {
  fs.writeFileSync(titlePath, originalTitle);
}

async function watcherModel(page) {
  const rawUrl = await page.evaluate(() => window.__modelUrl || "");
  if (!rawUrl) return null;
  const snapshotUrl = new URL(rawUrl);
  for (const key of [...snapshotUrl.searchParams.keys()]) {
    if (key !== "run") snapshotUrl.searchParams.delete(key);
  }
  const snapshot = await fetch(snapshotUrl, { cache: "no-store" }).then((response) => response.json());
  return snapshot?.model ?? null;
}

async function confirmedBase(page) {
  const dom = await page.evaluate((screenId) => window.__restoreDom(screenId), SCREEN);
  const model = await watcherModel(page);
  const hash = model ? sha256(Buffer.from(canonicalText(model))) : null;
  return { heading: dom.ok === true, model: hash === baseModelHash, hash, headingText: dom.heading ?? "" };
}

try {
  if (binarySha256 !== REPLAY_BINARY_SHA256) throw new Error(`binary sha256 ${binarySha256}`);
  if (!binaryHasLane) throw new Error("replay binary does not contain DUI_INVALIDATION_LANE");
  if (sha256(originalTitle) !== "5451c13f3f0bcdcbfb70283bde8daa1032670d402263ec1bb884c681702bdd3e") {
    throw new Error("forbidden.tsx is not the pinned bytes");
  }
  if (!originalTitle.toString("utf8").includes(NEEDLE) || originalTitle.toString("utf8").split(NEEDLE).length !== 2) {
    throw new Error("title needle count is not 1");
  }
  const mapped = JSON.parse(execFileSync(binary, ["map", project, "--entry", "src/main.tsx"], {
    env: childEnv(),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    timeout: 120000,
  }));
  const modelFile = path.join(mapped.output, "source-model.json");
  const modelBytes = fs.readFileSync(modelFile);
  mapFileSha256 = sha256(modelBytes);
  archiveShaAgrees = mapFileSha256 === ARCHIVE_SHA256;
  baseModel = runModel();
  baseModelHash = sha256(Buffer.from(canonicalText(baseModel)));
  baseModelMatchesPin = baseModelHash === HISTORICAL_BASE;
  const mapModelHash = sha256(Buffer.from(canonicalText(JSON.parse(modelBytes.toString("utf8")))));
  if (!archiveShaAgrees || !baseModelMatchesPin || mapModelHash !== baseModelHash) {
    throw new Error(`pin mismatch archive=${mapFileSha256} model=${baseModelHash} mapModel=${mapModelHash}`);
  }
  if (forbiddenRoots.some((root) => mapped.output === root || mapped.output.startsWith(`${root}/`))) {
    throw new Error(`map output is in a donor tree: ${mapped.output}`);
  }

  server = spawn(binary, ["serve", mapped.output], {
    env: childEnv({ DUI_HOT_TIMING: "1", DUI_INVALIDATION_LANE: lane }),
    stdio: ["ignore", "pipe", "pipe"],
  });
  fs.writeFileSync(path.join(out, "server.pid"), String(server.pid));
  let logs = "";
  let stdout = "";
  const traces = [];
  server.stderr.on("data", (chunk) => {
    logs += chunk;
    let endl;
    while ((endl = logs.indexOf("\n")) >= 0) {
      const line = logs.slice(0, endl);
      logs = logs.slice(endl + 1);
      try {
        const event = JSON.parse(line);
        if (event.kind) traces.push(event);
      } catch {
        /* server diagnostics are not all JSON */
      }
    }
  });
  server.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  let url;
  for (let i = 0; i < 400 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error(`serve URL missing: ${stdout.slice(-400)}`);

  browser = await chromium.launch({
    executablePath: "/usr/bin/google-chrome",
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  chromeVersion = await browser.version();
  for (const spec of widths) {
    const page = await browser.newPage({ viewport: { width: spec.width, height: spec.height }, deviceScaleFactor: 1 });
    await page.addInitScript(() => {
      const native = Response.prototype.json;
      Response.prototype.json = async function json(...args) {
        if (!this.url.includes("/api/source-model")) return native.apply(this, args);
        window.__modelUrl = this.url;
        const text = await this.text();
        const parsedAt = performance.timeOrigin + performance.now();
        const doc = JSON.parse(text);
        if (doc.kind === "patch" || doc.kind === "snapshot" || doc.watch) {
          window.__wire.push({
            revision: doc.revision ?? null,
            kind: doc.kind ?? null,
            parsedAt,
            ready: doc.watch?.status === "ready",
            lane: doc.patch?.invalidationLane ?? null,
            affectedScreens: doc.patch?.affectedScreens ?? [],
            affectedComponents: doc.patch?.affectedComponents ?? [],
          });
        }
        if (window.__wire.length > 80) window.__wire.shift();
        return doc;
      };
      window.__wire = [];
      const selectedHosts = (screenId) => [...document.querySelectorAll(".approximate-model-content")]
        .map((host) => [host, host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")])
        .filter(([host, card]) => host.shadowRoot && card)
        .filter(([, card]) => {
          const identity = card.closest("[data-id]")?.getAttribute("data-id")
            ?? card.getAttribute("data-id")
            ?? card.dataset.screenId
            ?? "";
          return identity === screenId || card.classList.contains("selected") || card.dataset.selected === "true";
        });
      window.__probeVisible = (marker, screenId) => {
        for (const [host, card] of selectedHosts(screenId)) {
          const walker = document.createTreeWalker(host.shadowRoot, NodeFilter.SHOW_TEXT);
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            const found = node.data.indexOf(marker);
            if (found < 0 || node.parentElement?.tagName === "STYLE") continue;
            const range = document.createRange();
            range.setStart(node, found);
            range.setEnd(node, found + marker.length);
            const rect = range.getBoundingClientRect();
            if (!(rect.width > 0 && rect.height > 0)) continue;
            const x = rect.x + rect.width * 0.5;
            const y = rect.y + rect.height * 0.5;
            const top = document.elementFromPoint(x, y);
            if (x >= 0 && y >= 0 && x < innerWidth && y < innerHeight && top && card.contains(top)) return true;
          }
        }
        return false;
      };
      window.__probeHeading = (screenId) => {
        for (const [host] of selectedHosts(screenId)) {
          const heading = host.shadowRoot.querySelector("h1, h2");
          if (heading?.textContent) return heading.textContent;
        }
        return "";
      };
      window.__restoreDom = (screenId) => {
        const selected = window.__readCards().find((card) => card.id === screenId || card.selected);
        const heading = selected?.headingText ?? "";
        const text = selected?.textHead ?? "";
        return {
          ok: window.__probeVisible("Access Forbidden", screenId) && !heading.includes("Trace") && !text.includes("Trace"),
          heading,
          text,
        };
      };
      window.__readCards = () => [...document.querySelectorAll(".approximate-model-content")].map((host) => {
        const card = host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card");
        const shadow = host.shadowRoot;
        const heading = shadow?.querySelector("h1, h2");
        let hash = 2166136261;
        const markup = shadow?.innerHTML ?? "";
        for (let i = 0; i < markup.length; i += 1) {
          hash ^= markup.charCodeAt(i);
          hash = Math.imul(hash, 16777619);
        }
        return {
          id: card?.closest("[data-id]")?.getAttribute("data-id")
            ?? card?.getAttribute("data-id")
            ?? card?.dataset.screenId
            ?? card?.getAttribute("title")
            ?? "",
          selected: Boolean(card?.classList.contains("selected") || card?.dataset.selected === "true" || card?.closest(".selected, [data-selected=true]")),
          markupHash: (hash >>> 0).toString(16),
          headingText: heading?.textContent ?? "",
          headingColor: heading ? getComputedStyle(heading).color : "",
          textHead: (shadow?.textContent ?? "").slice(0, 500),
        };
      });
      window.__armEdit = ({ marker, screenId, timeout }) => {
        window.__result = null;
        const wireStart = window.__wire.length;
        const observers = [];
        let done = false;
        const payload = (visible) => {
          const sink = window.__duiRendererInvocations;
          window.__result = {
            visible,
            paint: performance.timeOrigin + performance.now(),
            heading: window.__probeHeading(screenId),
            windowResponses: window.__wire.slice(wireStart),
            invocations: Array.isArray(sink) ? sink.slice() : null,
          };
        };
        const check = () => {
          if (done || !window.__probeVisible(marker, screenId)) return;
          done = true;
          observers.forEach((observer) => observer.disconnect());
          requestAnimationFrame(() => requestAnimationFrame(() => payload(window.__probeVisible(marker, screenId))));
        };
        for (const [host] of selectedHosts(screenId)) {
          const observer = new MutationObserver(check);
          observer.observe(host.shadowRoot, { subtree: true, childList: true, characterData: true, attributes: true });
          observers.push(observer);
        }
        const tick = () => {
          if (done) return;
          check();
          requestAnimationFrame(tick);
        };
        requestAnimationFrame(tick);
        setTimeout(() => {
          if (done) return;
          done = true;
          observers.forEach((observer) => observer.disconnect());
          payload(false);
        }, timeout);
      };
    });
    const target = new URL(url);
    target.searchParams.set("view", "overview");
    target.searchParams.set("screen", SCREEN);
    target.searchParams.set("width", String(spec.width));
    target.searchParams.set("height", String(spec.height));
    await page.goto(String(target));
    await page.waitForFunction(() => window.__wire.some((event) => event.ready), null, { timeout: 180000 });
    await page.waitForFunction(
      () => [...document.querySelectorAll(".approximate-model-content")].some((host) => host.shadowRoot?.textContent),
      null,
      { timeout: 180000 },
    );
    const scrollSelected = (screenId) => {
      const cards = [...document.querySelectorAll(".screen-card, [data-screen-id], .mobile-deck-card")];
      const card = cards.find((node) => {
        const identity = node.closest("[data-id]")?.getAttribute("data-id")
          ?? node.getAttribute("data-screen-id")
          ?? node.getAttribute("data-id")
          ?? "";
        return identity === screenId || node.classList.contains("selected") || node.dataset.selected === "true";
      });
      card?.scrollIntoView({ block: "center", inline: "center" });
      return Boolean(card);
    };
    await page.evaluate(scrollSelected, SCREEN);
    await sleep(200);
    let mounted = false;
    for (let attempt = 0; attempt < 40 && !mounted; attempt += 1) {
      mounted = await page.evaluate((screenId) => window.__probeVisible("Access Forbidden", screenId), SCREEN);
      if (!mounted) {
        await page.evaluate(scrollSelected, SCREEN);
        await sleep(100);
      }
    }
    if (!mounted) {
      await page.screenshot({ path: path.join(out, `missing-display-${spec.width}.png`) }).catch(() => {});
      const dump = await page.evaluate((screenId) => ({
        visible: window.__probeVisible("Access Forbidden", screenId),
        cards: window.__readCards().map((card) => ({
          id: card.id,
          selected: card.selected,
          heading: card.headingText,
          text: card.textHead.slice(0, 80),
        })),
      }), SCREEN);
      throw new Error(`selected card is not hit-testable at ${spec.width}: ${JSON.stringify(dump).slice(0, 800)}`);
    }
    const samples = [];
    for (let index = 1; index <= spec.edits; index += 1) {
      const ready = await confirmedBase(page);
      if (!ready.heading || !ready.model) {
        throw new Error(`refusing ${spec.width} edit ${index}; heading=${ready.headingText} model=${ready.hash}`);
      }
      const marker = `Trace ${spec.width} ${String(index).padStart(2, "0")}`;
      const source = fs.readFileSync(titlePath, "utf8");
      if (source.split(NEEDLE).length !== 2) throw new Error(`needle count drifted before ${marker}`);
      const before = await page.evaluate(() => window.__readCards());
      const logStart = traces.length;
      await page.evaluate(({ marker: text, timeout, screenId }) => window.__armEdit({ marker: text, timeout, screenId }), {
        marker,
        timeout: deadlineMs,
        screenId: SCREEN,
      });
      fs.writeFileSync(titlePath, source.replace(NEEDLE, `>${marker}<`));
      const write = performance.timeOrigin + performance.now();
      const result = await page.waitForFunction(() => window.__result, null, { timeout: deadlineMs + 4000, polling: 10 }).then((handle) => handle.jsonValue());
      const after = await page.evaluate(() => window.__readCards());
      const cards = changedCardSet(before, after);
      const beforeSelected = before.find((card) => card.id === SCREEN || card.selected);
      const afterSelected = after.find((card) => card.id === SCREEN || card.selected);
      const showed = result.visible === true;
      const clockOk = showed && typeof result.paint === "number" && result.paint >= write;
      let fresh = null;
      let watcher = null;
      let freshError = null;
      try {
        fresh = runModel();
        watcher = await watcherModel(page);
      } catch (error) {
        freshError = String(error && error.message ? error.message : error);
      }
      const freshText = fresh ? canonicalText(fresh) : "";
      const watcherText = watcher ? canonicalText(watcher) : "";
      const freshDiagnostics = Array.isArray(fresh?.diagnostics) ? fresh.diagnostics : [];
      const watcherDiagnostics = Array.isArray(watcher?.diagnostics) ? watcher.diagnostics : [];
      const agrees = freshText !== "" && freshText === watcherText;
      const paths = [];
      if (fresh && watcher && !agrees) diffPaths(JSON.parse(freshText), JSON.parse(watcherText), "", paths);
      const tail = traces.slice(logStart);
      const editTrace = tail.find((event) => event.kind === "hot-edit") ?? null;
      const patches = (result.windowResponses ?? []).filter((event) => event.kind === "patch");
      const returns = Array.isArray(result.invocations)
        ? result.invocations.filter((record) => record?.phase === "return" && typeof record.instance === "string").map((record) => record.instance)
        : null;
      const since = await page.evaluate(() => performance.timeOrigin + performance.now());
      fs.writeFileSync(titlePath, originalTitle);
      const restoreStarted = Date.now();
      let gate = null;
      while (Date.now() - restoreStarted < restoreMs) {
        const dom = await page.evaluate((screenId) => window.__restoreDom(screenId), SCREEN);
        const arrived = await page.evaluate((stamp) => window.__wire.some((entry) => entry.parsedAt >= stamp && (entry.kind === "patch" || entry.kind === "snapshot")), since);
        let hash = null;
        if (arrived) {
          const restored = await watcherModel(page);
          hash = restored ? sha256(Buffer.from(canonicalText(restored))) : null;
        }
        if (dom.ok && hash === baseModelHash) {
          gate = { confirmed: true, heading: true, model: true, watcherHash: hash, headingText: dom.heading, waitedMs: Date.now() - restoreStarted };
          break;
        }
        gate = { confirmed: false, heading: dom.ok === true, model: hash === baseModelHash, watcherHash: hash, headingText: dom.heading, waitedMs: Date.now() - restoreStarted };
        await sleep(50);
      }
      samples.push({
        id: String(index).padStart(2, "0"),
        index,
        marker,
        visible: showed,
        totalMs: clockOk ? result.paint - write : null,
        clockInverted: showed && typeof result.paint === "number" && result.paint < write,
        screenChanged: Boolean(
          showed
          && (
            (afterSelected && (afterSelected.headingText.includes(marker) || afterSelected.textHead.includes(marker)))
            || (cards.instanceAvailable && cards.ids.includes(SCREEN))
          ),
        ),
        baseRestoredBeforeWrite: true,
        headingBefore: beforeSelected?.headingText ?? "",
        headingAfter: afterSelected?.headingText ?? "",
        textBefore: (beforeSelected?.textHead ?? "").slice(0, 180),
        textAfter: (afterSelected?.textHead ?? "").slice(0, 180),
        changedCardIds: cards.instanceAvailable ? cards.ids : null,
        instanceAvailable: cards.instanceAvailable,
        rendererReturnIds: returns,
        serverScreens: patches.at(-1)?.affectedScreens ?? null,
        serverLane: patches.at(-1)?.lane ?? null,
        patchCount: patches.length,
        serverExtractionMs: editTrace?.extractionMs ?? null,
        parsedFiles: editTrace?.parsedFiles ?? null,
        modelAgrees: agrees,
        diagnosticsIncluded: Array.isArray(fresh?.diagnostics) && Array.isArray(watcher?.diagnostics),
        freshDiagnosticCount: freshDiagnostics.length,
        watcherDiagnosticCount: watcherDiagnostics.length,
        historicalDiagnosticsMatch: historicalDiagnosticsMatch(freshDiagnostics, watcherDiagnostics),
        freshHistorical: historicalHits(freshDiagnostics),
        watcherHistorical: historicalHits(watcherDiagnostics),
        freshDiagnostics: freshDiagnostics.map(diagnosticView),
        watcherDiagnostics: watcherDiagnostics.map(diagnosticView),
        freshHash: fresh ? sha256(Buffer.from(freshText)) : null,
        watcherHash: watcher ? sha256(Buffer.from(watcherText)) : null,
        freshError,
        modelDiff: paths,
        restoreGate: gate,
      });
      if (index === 1 && showed) await page.screenshot({ path: path.join(out, `marker-${spec.width}.png`) });
      const progress = JSON.stringify({ lane, width: spec.width, index, visible: showed, agrees, restore: gate?.confirmed === true });
      fs.appendFileSync(path.join(out, "progress.log"), `${progress}\n`);
      console.log(progress);
      if (!gate?.confirmed) throw new Error(`restore was not confirmed after ${marker}`);
    }
    rows.push({ width: spec.width, height: spec.height, samples });
    await page.close();
  }
} catch (error) {
  failure = String(error && error.stack ? error.stack : error);
  exitCode = 1;
} finally {
  restoreTitle();
  await browser?.close().catch(() => {});
  if (server) {
    server.kill("SIGTERM");
    await sleep(200);
  }
  fs.rmSync(path.join(out, "server.pid"), { force: true });
}

const summary = {
  role: "invalidation-admin-replay-timing-run",
  optIn: true,
  mode,
  lane,
  population: mode === "verifier" ? "opt-in-verifier" : "admin-403-text",
  schedule: "Trace {width} NN replaces >Access Forbidden< in src/features/errors/forbidden.tsx on route:/403",
  clock: "writeFileSync return to the second animation frame after the marker range is visible on the selected card",
  oracle: "fresh dui model canonical text, diagnostics included",
  project,
  screen: SCREEN,
  deadlineMs,
  thresholdMs: 66,
  binary: binary,
  binarySha256,
  expectedBinarySha256: REPLAY_BINARY_SHA256,
  binaryAgrees: binarySha256 === REPLAY_BINARY_SHA256,
  binaryHasLane,
  binaryHasRendererSink,
  baseModelHash,
  baseModelMatchesPin,
  mapFileSha256,
  archiveSha256: ARCHIVE_SHA256,
  archiveShaAgrees,
  chrome: chromeVersion,
  node: process.version,
  failure,
  restored: sha256(fs.readFileSync(titlePath)) === sha256(originalTitle),
  rows,
};
fs.writeFileSync(path.join(out, "result.json"), `${JSON.stringify(summary, null, 2)}\n`);
console.log(JSON.stringify({ mode, lane, failure, rows: rows.map((row) => row.samples.length) }));
if (!summary.restored) process.exit(8);
process.exit(exitCode);
