#!/usr/bin/env node
// Linux Chrome runner for the visibility fixture. No new dependencies.
// Coordinates only: pass CHROME_PATH. Writes a public-safe JSON result and exits non-zero on a failed expectation.

import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const fixture = path.join(here, "fixture.html");
const cases = [
  "fully-visible",
  "fully-clipped",
  "one-px",
  "occluded",
  "scrolled",
  "rotated-clip",
  "scaled",
  "pointer-events-cover",
  "inert-cover",
  "transparent-cover",
  "shadow-cover",
  "empty-stack",
  "multiline",
  "multiline-second",
  "replaced-cover",
  "cross-shadow-proven",
  "cross-shadow-unproven",
  "nested-stack-cover",
  "pseudo-cover",
];
const viewports = [
  { id: "desktop", width: 1440, height: 920 },
  { id: "mobile", width: 390, height: 844 },
];

function arg(name, fallback) {
  const index = process.argv.indexOf(name);
  return index === -1 ? fallback : process.argv[index + 1];
}

function chromePath() {
  const candidates = [
    process.env.CHROME_PATH,
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter(Boolean);
  const found = candidates.find((candidate) => fs.existsSync(candidate));
  if (!found) throw new Error(`chrome not found; set CHROME_PATH. tried ${candidates.join(", ")}`);
  return found;
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

class Cdp {
  constructor(ws) {
    this.ws = ws;
    this.next = 1;
    this.pending = new Map();
    ws.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (!message.id || !this.pending.has(message.id)) return;
      const { resolve, reject } = this.pending.get(message.id);
      this.pending.delete(message.id);
      if (message.error) reject(new Error(`${message.error.message ?? "cdp error"} ${JSON.stringify(message.error)}`));
      else resolve(message.result ?? {});
    });
  }

  send(method, params = {}, sessionId) {
    const id = this.next;
    this.next += 1;
    const payload = sessionId ? { id, method, params, sessionId } : { id, method, params };
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify(payload));
    });
  }
}

async function launchChrome(executable, userDataDir) {
  fs.rmSync(userDataDir, { recursive: true, force: true });
  fs.mkdirSync(userDataDir, { recursive: true });
  const child = spawn(
    executable,
    [
      "--headless=new",
      "--disable-gpu",
      "--no-sandbox",
      "--disable-dev-shm-usage",
      "--hide-scrollbars",
      "--force-device-scale-factor=1",
      "--no-first-run",
      "--no-default-browser-check",
      "--use-mock-keychain",
      "--password-store=basic",
      "--disable-extensions",
      "--allow-file-access-from-files",
      "--remote-debugging-address=127.0.0.1",
      "--remote-debugging-port=0",
      `--user-data-dir=${userDataDir}`,
      "--window-size=1440,920",
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"] },
  );
  let stderr = "";
  child.stderr.on("data", (chunk) => {
    stderr += chunk.toString();
    if (stderr.length > 8000) stderr = stderr.slice(-8000);
  });
  const portFile = path.join(userDataDir, "DevToolsActivePort");
  const started = Date.now();
  while (!fs.existsSync(portFile)) {
    if (child.exitCode !== null) throw new Error(`chrome exited ${child.exitCode}: ${stderr}`);
    if (Date.now() - started > 15000) throw new Error(`chrome debugging port missing: ${stderr}`);
    await sleep(50);
  }
  const port = fs.readFileSync(portFile, "utf8").split("\n")[0].trim();
  const version = await fetch(`http://127.0.0.1:${port}/json/version`).then((response) => response.json());
  const ws = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", reject, { once: true });
  });
  return { child, cdp: new Cdp(ws), browser: version.Browser ?? null, stderr: () => stderr };
}

async function openPage(cdp, url, viewport) {
  const created = await cdp.send("Target.createTarget", { url: "about:blank" });
  const attached = await cdp.send("Target.attachToTarget", { targetId: created.targetId, flatten: true });
  const sessionId = attached.sessionId;
  await cdp.send("Page.enable", {}, sessionId);
  await cdp.send(
    "Emulation.setDeviceMetricsOverride",
    {
      width: viewport.width,
      height: viewport.height,
      deviceScaleFactor: 1,
      mobile: false,
    },
    sessionId,
  );
  await cdp.send("Page.navigate", { url }, sessionId);
  const started = Date.now();
  while (Date.now() - started < 15000) {
    const ready = await cdp.send(
      "Runtime.evaluate",
      { expression: "document.documentElement.dataset.visibilityReady || ''", returnByValue: true },
      sessionId,
    );
    if (ready.result?.value === "1") break;
    await sleep(50);
  }
  const evaluated = await cdp.send(
    "Runtime.evaluate",
    { expression: "window.__visibility", returnByValue: true },
    sessionId,
  );
  await cdp.send("Target.closeTarget", { targetId: created.targetId });
  if (!evaluated.result || evaluated.result.subtype === "null" || evaluated.result.value == null) {
    throw new Error(`no measurement for ${url}`);
  }
  return evaluated.result.value;
}

function expect(condition, message, failures) {
  if (!condition) failures.push(message);
}

function checkRow(viewport, measurement, failures) {
  const byId = new Map(measurement.observation.targets.map((target) => [target.id, target]));
  const card = byId.get("card-title");
  const native = byId.get("native-control");
  const prefix = `${viewport.id} ${measurement.caseId}`;
  expect(measurement.observation.viewport.innerWidth === viewport.width, `${prefix} width ${measurement.observation.viewport.innerWidth}`, failures);
  expect(measurement.observation.viewport.innerHeight === viewport.height, `${prefix} height ${measurement.observation.viewport.innerHeight}`, failures);
  expect(measurement.observation.viewport.devicePixelRatio === 1, `${prefix} dpr`, failures);
  for (const target of [card, native]) {
    expect(target?.domExists === true, `${prefix} ${target?.id} exists`, failures);
    expect(target?.priorPresenceOnly.present === true, `${prefix} ${target?.id} presence`, failures);
  }
  if (measurement.caseId === "fully-visible" || measurement.caseId === "scaled") {
    for (const target of [card, native]) {
      expect(target.hitTestCandidate === true, `${prefix} ${target.id} hit candidate`, failures);
      expect(target.readableTarget === true, `${prefix} ${target.id} readable`, failures);
      expect(target.readability === "readable", `${prefix} ${target.id} readability ${target.readability}`, failures);
      expect(target.hitTestFalseClear === false, `${prefix} ${target.id} false clear`, failures);
      expect(target.paint.confirmedOpaque === false, `${prefix} ${target.id} painted cover`, failures);
      expect(target.scrolledVisibility === false, `${prefix} ${target.id} not scrolled`, failures);
      expect(target.geometricFraction >= 0.9, `${prefix} ${target.id} fraction ${target.geometricFraction}`, failures);
      expect(target.falsePositive === false, `${prefix} ${target.id} false positive`, failures);
      expect((target.raw.matches[0]?.unsupportedTransforms ?? []).length === 0, `${prefix} ${target.id} transform`, failures);
    }
  }
  if (measurement.caseId === "fully-visible") {
    expect(card.paint.documentRetarget === true, `${prefix} card retarget`, failures);
    expect(native.paint.documentRetarget === false, `${prefix} native retarget`, failures);
    expect(card.paint.lineCount === 1, `${prefix} card lines ${card.paint.lineCount}`, failures);
  }
  if (measurement.caseId === "fully-clipped") {
    for (const target of [card, native]) {
      expect(target.readableTarget === false, `${prefix} ${target.id} readable`, failures);
      expect(target.scrolledVisibility === false, `${prefix} ${target.id} scrolled`, failures);
      expect(target.geometricFraction === 0, `${prefix} ${target.id} fraction`, failures);
      expect(target.raw.matches[0].totalArea > 0, `${prefix} ${target.id} laid out`, failures);
      expect(target.falsePositive === true, `${prefix} ${target.id} presence false positive`, failures);
    }
  }
  if (measurement.caseId === "one-px") {
    const second = byId.get("card-second");
    for (const target of [card, native]) {
      expect(target.readableTarget === false, `${prefix} ${target.id} readable`, failures);
      expect(target.readability === "geometry", `${prefix} ${target.id} readability ${target.readability}`, failures);
      expect(target.hitTestCandidate === false, `${prefix} ${target.id} hit candidate`, failures);
      expect(target.paint.emptyHitStack === true, `${prefix} ${target.id} empty stack`, failures);
      expect(target.maxVisibleCssHeight > 0.5 && target.maxVisibleCssHeight <= 1.05, `${prefix} ${target.id} height ${target.maxVisibleCssHeight}`, failures);
      expect(target.falsePositive === true, `${prefix} ${target.id} presence false positive`, failures);
    }
    expect(second?.domExists === true, `${prefix} second exists`, failures);
    expect(second?.priorPresenceOnly.present === true, `${prefix} second presence`, failures);
    expect(second?.readableTarget === false, `${prefix} second readable`, failures);
    expect(second?.geometricFraction === 0, `${prefix} second fraction`, failures);
    expect(second?.scrolledVisibility === true, `${prefix} second scrolled`, failures);
    expect(second?.falsePositive === true, `${prefix} second presence false positive`, failures);
  }
  if (measurement.caseId === "occluded") {
    for (const target of [card, native]) {
      expect(target.readableTarget === false, `${prefix} ${target.id} readable`, failures);
      expect(target.geometricFraction >= 0.9, `${prefix} ${target.id} geometric ${target.geometricFraction}`, failures);
      expect(target.unoccludedFraction === 0, `${prefix} ${target.id} unoccluded`, failures);
      expect(target.occluded === true, `${prefix} ${target.id} occluded`, failures);
      expect(target.falsePositive === true, `${prefix} ${target.id} presence false positive`, failures);
    }
  }
  if (measurement.caseId === "scrolled") {
    for (const target of [card, native]) {
      expect(target.readableTarget === false, `${prefix} ${target.id} readable`, failures);
      expect(target.geometricFraction === 0, `${prefix} ${target.id} fraction`, failures);
      expect(target.scrolledVisibility === true, `${prefix} ${target.id} scrolled`, failures);
      expect(target.falsePositive === true, `${prefix} ${target.id} presence false positive`, failures);
    }
  }
  if (measurement.caseId === "rotated-clip") {
    for (const target of [card, native]) {
      expect(target.hitTestCandidate === null, `${prefix} ${target.id} hit withheld`, failures);
      expect(target.readableTarget === null, `${prefix} ${target.id} withheld`, failures);
      expect((target.raw.matches[0]?.unsupportedTransforms ?? []).length > 0, `${prefix} ${target.id} unsupported`, failures);
      expect(target.falsePositive === false, `${prefix} ${target.id} not a presence false positive class`, failures);
    }
  }
  if (measurement.caseId === "pointer-events-cover" || measurement.caseId === "inert-cover" || measurement.caseId === "shadow-cover") {
    const coverId = measurement.caseId === "pointer-events-cover" ? "pointer-cover" : measurement.caseId === "inert-cover" ? "inert-cover" : "shadow-cover";
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate ${card.hitTestCandidate}`, failures);
    expect(card.readableTarget === false, `${prefix} card readable`, failures);
    expect(card.readability === "unhittable-opaque", `${prefix} card readability ${card.readability}`, failures);
    expect(card.hitTestFalseClear === true, `${prefix} card false clear`, failures);
    expect(card.paint.confirmedOpaque === true, `${prefix} card opaque`, failures);
    expect(card.paint.coverIds.includes(coverId), `${prefix} card cover ${card.paint.coverIds.join(",")}`, failures);
    expect(card.falsePositive === true, `${prefix} card presence false positive`, failures);
    expect(card.geometricFraction >= 0.9, `${prefix} card fraction`, failures);
    expect(native.hitTestCandidate === true, `${prefix} native hit candidate`, failures);
    expect(native.readableTarget === true, `${prefix} native readable`, failures);
    expect(native.paint.confirmedOpaque === false, `${prefix} native cover`, failures);
  }
  if (measurement.caseId === "shadow-cover") {
    expect(card.paint.documentRetarget === true, `${prefix} shadow retarget`, failures);
    expect(card.raw.matches[0].hitTests.every((point) => point.stack.every((entry) => entry.id !== "shadow-cover")), `${prefix} shadow cover hidden from hit stack`, failures);
  }
  if (measurement.caseId === "transparent-cover") {
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate`, failures);
    expect(card.readableTarget === true, `${prefix} card readable`, failures);
    expect(card.paint.confirmedOpaque === false, `${prefix} transparent counted painted`, failures);
    expect(card.paint.ignoredTransparent === true, `${prefix} transparent seen`, failures);
    expect(card.paint.transparentIds.includes("transparent-cover"), `${prefix} transparent id`, failures);
    expect(card.hitTestFalseClear === false, `${prefix} transparent false clear`, failures);
    expect(native.readableTarget === true, `${prefix} native readable`, failures);
  }
  if (measurement.caseId === "empty-stack") {
    for (const target of [card, native]) {
      expect(target.geometricFraction >= 0.9, `${prefix} ${target.id} fraction ${target.geometricFraction}`, failures);
      expect(target.maxVisibleCssHeight > 1, `${prefix} ${target.id} height`, failures);
      expect(target.hitTestCandidate === true, `${prefix} ${target.id} hit candidate`, failures);
      expect(target.readableTarget === null, `${prefix} ${target.id} readable`, failures);
      expect(target.readability === "withheld-empty-hit-stack", `${prefix} ${target.id} readability ${target.readability}`, failures);
      expect(target.paint.emptyHitStack === true, `${prefix} ${target.id} empty`, failures);
      expect(target.paint.confirmedOpaque === false, `${prefix} ${target.id} opaque`, failures);
      expect(target.hitTestFalseClear === true, `${prefix} ${target.id} false clear`, failures);
      expect(target.falsePositive === false, `${prefix} ${target.id} presence class`, failures);
    }
  }
  if (measurement.caseId === "multiline") {
    expect(card.paint.lineCount >= 2, `${prefix} lines ${card.paint.lineCount}`, failures);
    expect(card.paint.lineIndexes.includes(0) && card.paint.lineIndexes.includes(1), `${prefix} line points ${card.paint.lineIndexes.join(",")}`, failures);
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate`, failures);
    expect(card.readableTarget === true, `${prefix} card readable`, failures);
    expect(native.readableTarget === true, `${prefix} native readable`, failures);
  }
  if (measurement.caseId === "multiline-second") {
    const points = card.raw.matches[0].hitTests;
    expect(card.paint.lineCount >= 2, `${prefix} lines ${card.paint.lineCount}`, failures);
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate ${card.hitTestCandidate}`, failures);
    expect(card.readableTarget === false, `${prefix} card readable`, failures);
    expect(card.readability === "unhittable-opaque", `${prefix} card readability ${card.readability}`, failures);
    expect(card.hitTestFalseClear === true, `${prefix} card false clear`, failures);
    expect(points.some((point) => point.lineIndex === 0 && !point.paintCovers.some((cover) => cover.id === "line-cover" && cover.opaque === true)), `${prefix} first line clear`, failures);
    expect(points.some((point) => point.lineIndex === 1 && point.paintCovers.some((cover) => cover.id === "line-cover" && cover.opaque === true)), `${prefix} second line covered`, failures);
  }
  if (measurement.caseId === "replaced-cover") {
    const points = card.raw.matches[0].hitTests;
    expect(card.geometricFraction >= 0.9, `${prefix} card fraction`, failures);
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate ${card.hitTestCandidate}`, failures);
    expect(card.readableTarget === null, `${prefix} card readable`, failures);
    expect(card.readability === "withheld-unsupported-paint", `${prefix} card readability ${card.readability}`, failures);
    expect(card.paint.confirmedOpaque === false, `${prefix} card opaque`, failures);
    expect(card.paint.unsupportedPaint === true, `${prefix} card unsupported`, failures);
    expect(card.hitTestFalseClear === true, `${prefix} card false clear`, failures);
    expect(card.falsePositive === false, `${prefix} card presence class`, failures);
    for (const id of ["image-cover", "canvas-cover", "svg-cover"]) {
      expect(
        points.some((point) => point.paintCovers.some((cover) => cover.id === id && cover.kind === "replaced-element" && cover.opaque === null && cover.paints === null)),
        `${prefix} ${id} classified`,
        failures,
      );
    }
    expect(native.hitTestCandidate === true, `${prefix} native hit candidate`, failures);
    expect(native.readableTarget === true, `${prefix} native readable`, failures);
  }
  if (measurement.caseId === "cross-shadow-proven") {
    expect(card.geometricFraction >= 0.9, `${prefix} card fraction ${card.geometricFraction}`, failures);
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate ${card.hitTestCandidate}`, failures);
    expect(card.readableTarget === false, `${prefix} card readable`, failures);
    expect(card.readability === "unhittable-opaque", `${prefix} card readability ${card.readability}`, failures);
    expect(card.paint.confirmedOpaque === true, `${prefix} card opaque`, failures);
    expect(card.paint.coverIds.includes("cross-shadow-cover"), `${prefix} card cover ${card.paint.coverIds.join(",")}`, failures);
    expect(card.hitTestFalseClear === true, `${prefix} card false clear`, failures);
    expect(card.falsePositive === true, `${prefix} card presence false positive`, failures);
    expect(native.readableTarget === true, `${prefix} native readable`, failures);
    expect(native.paint.confirmedOpaque === false, `${prefix} native cover`, failures);
  }
  if (measurement.caseId === "cross-shadow-unproven" || measurement.caseId === "nested-stack-cover" || measurement.caseId === "pseudo-cover") {
    const coverId = measurement.caseId === "cross-shadow-unproven" ? "cross-shadow-cover" : measurement.caseId === "nested-stack-cover" ? "nested-cover" : "pseudo-cover";
    const points = card.raw.matches[0].hitTests;
    expect(card.geometricFraction >= 0.9, `${prefix} card fraction ${card.geometricFraction}`, failures);
    expect(card.hitTestCandidate === true, `${prefix} card hit candidate ${card.hitTestCandidate}`, failures);
    expect(card.readableTarget === null, `${prefix} card readable ${card.readableTarget}`, failures);
    expect(card.readability === "withheld-unsupported-paint", `${prefix} card readability ${card.readability}`, failures);
    expect(card.paint.confirmedOpaque === false, `${prefix} card opaque`, failures);
    expect(card.paint.unsupportedPaint === true, `${prefix} card unsupported`, failures);
    expect(card.hitTestFalseClear === true, `${prefix} card false clear`, failures);
    expect(card.falsePositive === false, `${prefix} card presence class`, failures);
    if (measurement.caseId === "pseudo-cover") {
      expect(
        points.some((point) => point.paintCovers.some((cover) => cover.id === coverId && cover.kind === "pseudo-element" && cover.opaque === null)),
        `${prefix} pseudo classified`,
        failures,
      );
    } else {
      expect(
        points.some((point) => point.paintCovers.some((cover) => cover.id === coverId && cover.above !== true)),
        `${prefix} ${coverId} order not proven`,
        failures,
      );
    }
    expect(native.readableTarget === true, `${prefix} native readable ${native.readability}`, failures);
  }
}

const out = path.resolve(arg("--out", path.join(here, "results", "linux-chrome.json")));
const userDataDir = arg("--user-data-dir", path.join("/tmp", "dui-visibility-chrome"));
fs.mkdirSync(path.dirname(out), { recursive: true });
const executable = chromePath();
const chrome = await launchChrome(executable, userDataDir);
const rows = [];
const failures = [];
try {
  for (const viewport of viewports) {
    for (const caseId of cases) {
      const url = `file://${fixture}?case=${encodeURIComponent(caseId)}`;
      const measurement = await openPage(chrome.cdp, url, viewport);
      if (measurement.error) failures.push(`${viewport.id} ${caseId} ${measurement.error}`);
      else checkRow(viewport, measurement, failures);
      rows.push({ viewport, measurement });
    }
  }
} finally {
  chrome.child.kill("SIGTERM");
}

const falsePositives = [];
const hitTestFalseClears = [];
for (const row of rows) {
  for (const target of row.measurement.observation?.targets ?? []) {
    if (target.hitTestFalseClear) {
      hitTestFalseClears.push({
        viewport: row.viewport.id,
        width: row.viewport.width,
        height: row.viewport.height,
        caseId: row.measurement.caseId,
        target: target.id,
        surface: target.surface,
        hitTestCandidate: target.hitTestCandidate,
        readableTarget: target.readableTarget,
        readability: target.readability,
        paint: target.paint,
      });
    }
    if (!target.falsePositive) continue;
    falsePositives.push({
      viewport: row.viewport.id,
      width: row.viewport.width,
      height: row.viewport.height,
      caseId: row.measurement.caseId,
      target: target.id,
      surface: target.surface,
      priorMetric: target.priorPresenceOnly.name,
      priorPresent: target.priorPresenceOnly.present,
      domExists: target.domExists,
      hitTestCandidate: target.hitTestCandidate,
      readableTarget: target.readableTarget,
      readability: target.readability,
      hitTestFalseClear: target.hitTestFalseClear,
      paint: target.paint,
      scrolledVisibility: target.scrolledVisibility,
      geometricFraction: target.geometricFraction,
      unoccludedFraction: target.unoccludedFraction,
      maxVisibleCssHeight: target.maxVisibleCssHeight,
    });
  }
}

const result = {
  issue: 502,
  calibration: "6e9c499",
  priorPresenceOnlyMetric: {
    name: "shadow-textContent-includes",
    effect:
      "At 6e9c499, mountedVisibleLabelsInOrder counted Benchmark Deep Dive and Benchmark Intro as present in the shadow tree. At 390x844 the first title had a single visible scanline and the second was below the viewport.",
  },
  chrome: { executable, browser: chrome.browser, deviceScaleFactor: 1 },
  node: process.version,
  platform: process.platform,
  failures,
  falsePositives,
  hitTestFalseClears,
  rows,
};
fs.writeFileSync(out, `${JSON.stringify(result, null, 2)}\n`);
console.log(
  JSON.stringify(
    {
      out,
      failures: failures.length,
      falsePositives: falsePositives.length,
      hitTestFalseClears: hitTestFalseClears.length,
      browser: chrome.browser,
    },
    null,
    2,
  ),
);
if (failures.length) {
  for (const failure of failures) console.error(failure);
  process.exit(1);
}
