// Opt-in external verifier. Running this file is the only way it starts Chrome.
// It serves its own two-card page on 127.0.0.1. It does not open a product path.
// node verify.mjs DUI RENDERER EVIDENCE_DIR
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { CARD_WIDTH, cardIndex, matchWidth, pixel, redProfile, rowHash, SAMPLE_Y, VIEW_HEIGHT, VIEW_WIDTH } from "./oracle.mjs";
import { encodePng } from "./png.mjs";
import { decodePng } from "./png.mjs";
import {
  applyEdit,
  closeProject,
  createProject,
  INITIAL_WIDTH,
  TIMED_EDITS,
  WARMUP_EDITS,
  watchChange,
  writeCss,
} from "./pipeline.mjs";

const DEADLINE_MS = 2000;
const CONTROL_MARKS_MS = [0, 500, 2000];
const SCREENSHOT_BOUND =
  "screenshotAcquisitionMs is the node clock from writeFileSync return until the matching Page.captureScreenshot PNG was received and decoded. fromSurface true reads the compositor surface. pollIntervalMs is 0, so captures run back to back. deadlineMs is 2000 from write return. The stamp is an upper bound: it includes capture, PNG encode, CDP transfer, and decode. The exact paint time is unknown. It is not a viz BeginFrame timestamp and not physical display scanout.";
const RAF_BOUND =
  "rafReadyMs is the node clock from writeFileSync return until the CDP call that inserted the exact SVG and awaited one requestAnimationFrame resolves. It includes replacement, CDP, and the callback. pageRafDeltaMs is the page clock from DOMParser insertion to that callback and excludes extraction. Neither value is a compositor frame or a display timestamp.";
const CONTROL_BOUND =
  "Stability samples are compositor-surface screenshots aimed at 0, 500, and 2000 ms after write return. Actual stamps are recorded. A change between samples can be missed. These rows are not latency samples.";
const SCANOUT = {
  measured: false,
  reason: "Headless Chrome was not attached to a physical display. No scanout, vsync, or presentation timestamp was collected.",
};

const PAGE = `<!doctype html><meta charset=utf-8>
<title>renderer-geometry cards</title>
<style>
  html,body{margin:0;background:#fff;overflow:hidden}
  #row{display:flex;width:${VIEW_WIDTH}px;height:${VIEW_HEIGHT}px}
  .card{width:${CARD_WIDTH}px;height:${VIEW_HEIGHT}px;flex:none}
  .card svg{display:block;width:${CARD_WIDTH}px;height:${VIEW_HEIGHT}px}
</style>
<div id=row><div id=Alpha class=card></div><div id=Beta class=card></div></div>`;

function nearestRank(values, fraction) {
  const sorted = [...values].sort((a, b) => a - b);
  const index = Math.ceil(fraction * sorted.length) - 1;
  return sorted[Math.min(sorted.length - 1, Math.max(0, index))];
}

function sha256File(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function text(command, args) {
  try {
    return execFileSync(command, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  } catch (error) {
    return `unavailable: ${error.message}`;
  }
}

function chromeCandidates() {
  return [
    process.env.CHROME,
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  ].filter((path) => path && existsSync(path));
}

async function launchChrome(chromePath, gpuDisabled) {
  const profile = join(tmpdir(), `dui-geometry-visible-${process.pid}-${Date.now()}`);
  mkdirSync(profile, { recursive: true });
  const args = [
    "--headless=new",
    "--no-sandbox",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--remote-debugging-port=0",
    "--remote-debugging-address=127.0.0.1",
    `--user-data-dir=${profile}`,
    "about:blank",
  ];
  if (gpuDisabled) args.splice(1, 0, "--disable-gpu");
  let debugLog = "";
  const browser = spawn(chromePath, args, { stdio: ["ignore", "ignore", "pipe"] });
  let settled = false;
  const wsUrl = await new Promise((resolve, reject) => {
    let timer;
    const fail = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      try { browser.kill("SIGTERM"); } catch {}
      rmSync(profile, { recursive: true, force: true });
      reject(error);
    };
    timer = setTimeout(() => fail(Error(`chrome debugging port did not open\n${debugLog.slice(-2000)}`)), 20000);
    const onExit = (code) => fail(Error(`chrome exited ${code}\n${debugLog.slice(-2000)}`));
    browser.on("exit", onExit);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      if (debugLog.length > 16000) debugLog = debugLog.slice(-8000);
      const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (!match || settled) return;
      settled = true;
      clearTimeout(timer);
      browser.removeListener("exit", onExit);
      resolve(match[0]);
    });
  });
  const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(Error("devtools socket"));
  });
  let seq = 0;
  const pending = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (!message.id || !pending.has(message.id)) return;
    const waiter = pending.get(message.id);
    pending.delete(message.id);
    message.error ? waiter.reject(Error(JSON.stringify(message.error))) : waiter.resolve(message.result);
  };
  const send = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify(sessionId ? { id, method, params, sessionId } : { id, method, params }));
  });
  return { browser, profile, args, version, socket, send };
}

async function openSession(chrome) {
  const { targetId } = await chrome.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await chrome.send("Target.attachToTarget", { targetId, flatten: true });
  await chrome.send("Page.enable", {}, sessionId);
  await chrome.send("Runtime.enable", {}, sessionId);
  await chrome.send("Emulation.setDeviceMetricsOverride", {
    width: VIEW_WIDTH,
    height: VIEW_HEIGHT,
    deviceScaleFactor: 1,
    mobile: false,
  }, sessionId);
  await chrome.send("Emulation.setEmulatedMedia", { features: [
    { name: "prefers-color-scheme", value: "light" },
    { name: "prefers-reduced-motion", value: "reduce" },
  ] }, sessionId);
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await chrome.send("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    }, sessionId);
    if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text || "evaluate failed");
    return result.value;
  };
  const capture = async (clip) => {
    const started = performance.now();
    const { data } = await chrome.send("Page.captureScreenshot", {
      format: "png",
      fromSurface: true,
      ...(clip ? { clip } : {}),
    }, sessionId);
    const png = Buffer.from(data, "base64");
    const image = decodePng(png);
    const received = performance.now();
    return { png, image, acquireMs: received - started, received };
  };
  return { sessionId, evaluate, capture };
}

function clipSpec() {
  return { x: 0, y: SAMPLE_Y, width: VIEW_WIDTH, height: 1, scale: 1 };
}

function requireStrip(image) {
  if (image.width !== VIEW_WIDTH || image.height !== 1) {
    throw Error(`strip png is ${image.width}x${image.height}, expected ${VIEW_WIDTH}x1`);
  }
}

async function pollMatch(capture, writeReturned, screen, width, otherHash, colors) {
  const attempts = [];
  const card = cardIndex(screen);
  const other = card ^ 1;
  while (performance.now() - writeReturned < DEADLINE_MS) {
    const shot = await capture(clipSpec());
    requireStrip(shot.image);
    const verdict = matchWidth(shot.image, card, width, colors);
    const stable = rowHash(shot.image, other) === otherHash;
    const sinceWriteMs = shot.received - writeReturned;
    attempts.push({
      acquireMs: shot.acquireMs,
      sinceWriteMs,
      changed: verdict.ok,
      otherStable: stable,
      interiorMismatch: verdict.interiorMismatch,
      paperMismatch: verdict.paperMismatch,
    });
    if (verdict.ok && stable) {
      return { matched: true, attempts, image: shot.image, png: shot.png, screenshotAcquisitionMs: sinceWriteMs };
    }
  }
  return { matched: false, attempts, screenshotAcquisitionMs: null };
}

async function install(evaluate, screen, svg) {
  const started = performance.now();
  const page = await evaluate(`(() => {
    const svg = ${JSON.stringify(svg)};
    const screen = ${JSON.stringify(screen)};
    const el = document.getElementById(screen);
    const t0 = performance.now();
    const parsed = new DOMParser().parseFromString(svg, "image/svg+xml");
    const root = parsed.documentElement;
    if (!root || root.namespaceURI !== "http://www.w3.org/2000/svg" || parsed.querySelector("parsererror")) {
      throw Error("SVG parse failed");
    }
    el.replaceChildren(document.importNode(root, true));
    const dom = performance.now();
    const rect = el.querySelector("rect");
    const box = el.getBoundingClientRect();
    return new Promise((resolve) => {
      requestAnimationFrame(() => {
        resolve({
          domDeltaMs: dom - t0,
          rafDeltaMs: performance.now() - t0,
          attr: rect ? rect.getAttribute("width") : null,
          namespace: el.querySelector("svg")?.namespaceURI || null,
          box: { x: box.x, y: box.y, width: box.width, height: box.height },
        });
      });
    });
  })()`);
  return { ...page, rafReadyAt: performance.now(), installStarted: started };
}

function learnColors(image) {
  const interior = pixel(image, 0, 8);
  const paper = pixel(image, 0, 200);
  if (interior.every((channel, index) => channel === paper[index])) {
    throw Error(`interior and paper are the same ${interior.join(",")}`);
  }
  return { interior, paper };
}

async function stabilityWindow(capture, state, writeReturned, before, colors) {
  const shots = [];
  for (const mark of CONTROL_MARKS_MS) {
    const wait = mark - (performance.now() - writeReturned);
    if (wait > 0) await delay(wait);
    const shot = await capture(clipSpec());
    requireStrip(shot.image);
    shots.push({
      aimedMs: mark,
      sinceWriteMs: shot.received - writeReturned,
      alphaHash: rowHash(shot.image, 0),
      betaHash: rowHash(shot.image, 1),
      alphaStable: rowHash(shot.image, 0) === before.alpha,
      betaStable: rowHash(shot.image, 1) === before.beta,
    });
  }
  return shots;
}

function chart(samples) {
  const series = [
    ["replacement", samples.map((row) => row.replacementMs)],
    ["raf", samples.map((row) => row.rafReadyMs)],
    ["screenshot", samples.map((row) => row.screenshotAcquisitionMs)],
  ];
  const max = Math.max(...series.flatMap(([, values]) => values));
  const width = 640;
  const height = 280;
  const left = 48;
  const top = 16;
  const plotW = width - left - 16;
  const plotH = height - top - 36;
  const colors = { replacement: "#1d4e89", raf: "#b45309", screenshot: "#0f766e" };
  const polylines = series.map(([name, values]) => {
    const points = values.map((value, index) => {
      const x = left + (index / Math.max(1, values.length - 1)) * plotW;
      const y = top + plotH - (value / max) * plotH;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    }).join(" ");
    return `<polyline fill="none" stroke="${colors[name]}" stroke-width="2" points="${points}"/>`;
  }).join("");
  const legend = series.map(([name], index) => `<text x="${left + index * 140}" y="${height - 10}" fill="${colors[name]}" font-size="12">${name}</text>`).join("");
  return `<!doctype html><meta charset=utf-8><title>visible card latency</title>
<style>body{font-family:ui-sans-serif,sans-serif;margin:24px;background:#fff;color:#111}p{max-width:640px}</style>
<h1>Write return to visible card</h1>
<p>21 warm alternating edits. Replacement, rAF readiness, and compositor-surface screenshot acquisition. Physical display scanout was not measured.</p>
<svg width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">
  <rect width="${width}" height="${height}" fill="#fff"/>
  <line x1="${left}" y1="${top}" x2="${left}" y2="${top + plotH}" stroke="#ccc"/>
  <line x1="${left}" y1="${top + plotH}" x2="${left + plotW}" y2="${top + plotH}" stroke="#ccc"/>
  <text x="4" y="${top + 8}" font-size="11" fill="#444">${max.toFixed(0)} ms</text>
  ${polylines}
  ${legend}
</svg>`;
}

export async function runVisible(dui, renderer, evidenceDir) {
  mkdirSync(evidenceDir, { recursive: true });
  const checks = [];
  const fail = (name, extra = {}) => {
    checks.push({ name, ok: false, ...extra });
    throw Error(name);
  };
  const pass = (name, extra = {}) => checks.push({ name, ok: true, ...extra });
  const chromePath = chromeCandidates()[0];
  if (!chromePath) throw Error("no Chrome binary");
  const server = createServer((req, res) => {
    const url = new URL(req.url, "http://127.0.0.1");
    if (url.pathname !== "/cards.html") {
      res.writeHead(404);
      res.end("missing");
      return;
    }
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.end(PAGE);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = `http://127.0.0.1:${server.address().port}/cards.html`;
  const report = {
    checks,
    warmup: [],
    samples: [],
    controls: {},
    pinned: null,
  };
  let chrome;
  let state;
  let gpuDisabled = false;
  try {
    try {
      chrome = await launchChrome(chromePath, false);
    } catch (error) {
      gpuDisabled = true;
      chrome = await launchChrome(chromePath, true);
      chrome.gpuRetry = String(error.message || error).slice(0, 500);
    }
    state = createProject(dui, renderer);
    const session = await openSession(chrome);
    let gpu = null;
    try {
      gpu = await chrome.send("SystemInfo.getInfo");
    } catch (error) {
      gpu = { error: String(error.message || error) };
    }
    await chrome.send("Page.navigate", { url: origin }, session.sessionId);
    await session.evaluate("document.readyState === 'complete' ? true : new Promise((resolve) => addEventListener('load', () => resolve(true), { once: true }))");
    report.pinned = {
      chrome: chrome.version.Browser,
      chromePath,
      chromeArgs: chrome.args,
      gpuDisabled,
      gpuRetry: chrome.gpuRetry || null,
      gpu: gpu && gpu.gpuDevices ? gpu.gpuDevices.map((device) => ({
        vendor: device.vendorString,
        device: device.deviceString,
        driver: device.driverVendor,
      })) : gpu,
      viewport: { width: VIEW_WIDTH, height: VIEW_HEIGHT, deviceScaleFactor: 1, sampleY: SAMPLE_Y },
      page: "/cards.html",
      loopback: true,
      fromSurface: true,
      deadlineMs: DEADLINE_MS,
      pollIntervalMs: 0,
      node: process.version,
      platform: process.platform,
      arch: process.arch,
      uname: text("uname", ["-srmo"]),
      duiSha256: sha256File(dui),
      rendererSha256: sha256File(renderer),
      screenshotBound: SCREENSHOT_BOUND,
      rafBound: RAF_BOUND,
      controlBound: CONTROL_BOUND,
      physicalDisplayScanout: SCANOUT,
    };
    const shown = {};
    for (const screen of ["Alpha", "Beta"]) {
      const installed = await install(session.evaluate, screen, state.cards.get(screen));
      if (installed.attr !== String(INITIAL_WIDTH) || installed.namespace !== "http://www.w3.org/2000/svg") {
        fail(`setup-dom-${screen}`, installed);
      }
      pass(`setup-dom-${screen}`, { attr: installed.attr, box: installed.box });
      shown[screen] = installed.box;
    }
    const expectedX = { Alpha: 0, Beta: CARD_WIDTH };
    for (const screen of ["Alpha", "Beta"]) {
      const box = shown[screen];
      if (Math.abs(box.x - expectedX[screen]) > 0.5 || Math.abs(box.width - CARD_WIDTH) > 0.5) fail(`setup-box-${screen}`, { box });
      pass(`setup-box-${screen}`, { box });
    }
    const setupStarted = performance.now();
    let setup = null;
    while (performance.now() - setupStarted < DEADLINE_MS) {
      const shot = await session.capture(clipSpec());
      requireStrip(shot.image);
      const colors = learnColors(shot.image);
      const alpha = matchWidth(shot.image, 0, INITIAL_WIDTH, colors);
      const beta = matchWidth(shot.image, 1, INITIAL_WIDTH, colors);
      if (alpha.ok && beta.ok) {
        setup = { image: shot.image, colors };
        break;
      }
      setup = { image: shot.image, colors, alpha, beta };
    }
    if (!setup?.colors || !matchWidth(setup.image, 0, INITIAL_WIDTH, setup.colors).ok) {
      fail("setup-pixels", {
        alpha: redProfile(setup.image, 0),
        beta: redProfile(setup.image, 1),
        colors: setup.colors,
      });
    }
    pass("setup-pixels", { colors: setup.colors });
    const colors = setup.colors;
    const repeatA = await session.capture(clipSpec());
    const repeatB = await session.capture(clipSpec());
    requireStrip(repeatA.image);
    requireStrip(repeatB.image);
    const coldEqual = rowHash(repeatA.image, 0) === rowHash(repeatB.image, 0) && rowHash(repeatA.image, 1) === rowHash(repeatB.image, 1);
    if (!coldEqual) fail("cold-baseline-repeat");
    pass("cold-baseline-repeat");
    report.controls.coldBaselineRepeat = {
      equal: true,
      firstAcquireMs: repeatA.acquireMs,
      secondAcquireMs: repeatB.acquireMs,
    };
    const beforeCold = { alpha: rowHash(repeatB.image, 0), beta: rowHash(repeatB.image, 1) };
    const coldWatch = watchChange(state, DEADLINE_MS);
    const coldWrite = performance.now();
    writeFileSyncNotes(state);
    const coldReturned = performance.now();
    const coldShots = await stabilityWindow(session.capture, state, coldReturned, beforeCold, colors);
    const coldEvent = await coldWatch.event;
    coldWatch.close();
    if (coldShots.some((shot) => !shot.alphaStable || !shot.betaStable) || coldEvent != null) {
      fail("cold-negative", { coldShots, coldEvent });
    }
    pass("cold-negative", { shots: coldShots.length });
    report.controls.coldNegative = { writeCallMs: coldReturned - coldWrite, event: coldEvent, shots: coldShots, bound: CONTROL_BOUND };

    let current = repeatB.image;
    for (const edit of WARMUP_EDITS) {
      current = await oneEdit(session, state, edit, colors, current, report.warmup, false, pass, fail);
    }
    const warmA = await session.capture(clipSpec());
    const warmB = await session.capture(clipSpec());
    requireStrip(warmA.image);
    requireStrip(warmB.image);
    const warmEqual = rowHash(warmA.image, 0) === rowHash(warmB.image, 0) && rowHash(warmA.image, 1) === rowHash(warmB.image, 1);
    if (!warmEqual) fail("warm-baseline-repeat");
    pass("warm-baseline-repeat");
    report.controls.warmBaselineRepeat = { equal: true, firstAcquireMs: warmA.acquireMs, secondAcquireMs: warmB.acquireMs };
    const beforeWarm = { alpha: rowHash(warmB.image, 0), beta: rowHash(warmB.image, 1) };
    const warmWatch = watchChange(state, DEADLINE_MS);
    const warmWrite = performance.now();
    writeFileSyncNotes(state);
    const warmReturned = performance.now();
    const warmShots = await stabilityWindow(session.capture, state, warmReturned, beforeWarm, colors);
    const warmEvent = await warmWatch.event;
    warmWatch.close();
    if (warmShots.some((shot) => !shot.alphaStable || !shot.betaStable) || warmEvent != null) {
      fail("warm-negative", { warmShots, warmEvent });
    }
    pass("warm-negative", { shots: warmShots.length });
    report.controls.warmNegative = { writeCallMs: warmReturned - warmWrite, event: warmEvent, shots: warmShots, bound: CONTROL_BOUND };
    current = warmB.image;

    const strips = [Buffer.from(current.data)];
    for (const edit of TIMED_EDITS) {
      current = await oneEdit(session, state, edit, colors, current, report.samples, true, pass, fail);
      strips.push(Buffer.from(current.data));
    }
    const film = Buffer.alloc(strips.length * VIEW_WIDTH * 4);
    strips.forEach((row, index) => row.copy(film, index * VIEW_WIDTH * 4));
    writeFileSync(join(evidenceDir, "filmstrip.png"), encodePng(VIEW_WIDTH, strips.length, film));

    const last = report.samples.at(-1);
    const sameWatch = watchChange(state, DEADLINE_MS);
    const sameStart = performance.now();
    writeCss(state, last.screen, last.width);
    const sameReturned = performance.now();
    const sameBefore = { alpha: rowHash(current, 0), beta: rowHash(current, 1) };
    const sameShots = await stabilityWindow(session.capture, state, sameReturned, sameBefore, colors);
    const sameEvent = await sameWatch.event;
    sameWatch.close();
    if (sameShots.some((shot) => !shot.alphaStable || !shot.betaStable) || sameEvent != null) {
      fail("identical-write", { sameShots, sameEvent });
    }
    pass("identical-write", { shots: sameShots.length });
    report.controls.identicalWrite = {
      screen: last.screen,
      width: last.width,
      writeCallMs: sameReturned - sameStart,
      event: sameEvent,
      shots: sameShots,
      bound: CONTROL_BOUND,
    };

    const full = await session.capture(null);
    writeFileSync(join(evidenceDir, "final.png"), full.png);
    if (full.image.width !== VIEW_WIDTH || full.image.height !== VIEW_HEIGHT) {
      fail("full-size", { width: full.image.width, height: full.image.height });
    }
    const fullAlpha = rowHash(full.image, 0, SAMPLE_Y) === rowHash(current, 0);
    const fullBeta = rowHash(full.image, 1, SAMPLE_Y) === rowHash(current, 1);
    if (!fullAlpha || !fullBeta) fail("full-agrees-with-strip", { fullAlpha, fullBeta });
    pass("full-agrees-with-strip");
    report.controls.fullFrame = { width: full.image.width, height: full.image.height, agrees: true };

    const replacement = report.samples.map((row) => row.replacementMs);
    const raf = report.samples.map((row) => row.rafReadyMs);
    const shot = report.samples.map((row) => row.screenshotAcquisitionMs);
    const model = report.samples.map((row) => row.modelMs);
    const layout = report.samples.map((row) => row.layoutMs);
    report.summary = {
      edits: report.samples.length,
      warmupExcluded: report.warmup.length,
      verificationCount: checks.filter((item) => item.ok).length,
      verificationFailures: checks.filter((item) => !item.ok).length,
      captureAttempts: report.samples.reduce((sum, row) => sum + row.captureAttempts, 0),
      medianMs: {
        replacement: nearestRank(replacement, 0.5),
        rafReady: nearestRank(raf, 0.5),
        screenshotAcquisition: nearestRank(shot, 0.5),
        model: nearestRank(model, 0.5),
        layout: nearestRank(layout, 0.5),
      },
      p95Ms: {
        replacement: nearestRank(replacement, 0.95),
        rafReady: nearestRank(raf, 0.95),
        screenshotAcquisition: nearestRank(shot, 0.95),
      },
      rawMs: { replacement, rafReady: raf, screenshotAcquisition: shot },
      physicalDisplayScanout: SCANOUT,
    };
    const modelMedian = report.summary.medianMs.model;
    const layoutMedian = report.summary.medianMs.layout;
    report.cause = [
      {
        stage: "replacement",
        clock: "writeFileSync return to in-memory SVG replacement",
        medianMs: report.summary.medianMs.replacement,
        dominantMeasuredPart: modelMedian >= layoutMedian ? "dui model process" : "renderer-geometry process",
        modelMedianMs: modelMedian,
        layoutMedianMs: layoutMedian,
        excludes: "DOM insertion, requestAnimationFrame, compositor surface, display scanout, and the write syscall",
      },
      {
        stage: "raf readiness",
        clock: RAF_BOUND,
        medianMs: report.summary.medianMs.rafReady,
        pageMedianMs: nearestRank(report.samples.map((row) => row.pageRafDeltaMs), 0.5),
        excludes: "compositor frame time and display scanout",
      },
      {
        stage: "screenshot acquisition",
        clock: SCREENSHOT_BOUND,
        medianMs: report.summary.medianMs.screenshotAcquisition,
        attempts: report.summary.captureAttempts,
        excludes: "physical display scanout",
      },
      {
        stage: "physical display scanout",
        clock: SCANOUT.reason,
        medianMs: null,
      },
    ];
  } finally {
    if (state) closeProject(state);
    if (chrome) {
      try { chrome.browser.kill("SIGTERM"); } catch {}
      try { chrome.socket.close(); } catch {}
      rmSync(chrome.profile, { recursive: true, force: true });
    }
    await new Promise((resolve) => server.close(resolve));
    writeFileSync(join(evidenceDir, "samples.json"), JSON.stringify(report, null, 2));
    if (report.samples?.length) writeFileSync(join(evidenceDir, "chart.html"), chart(report.samples));
  }
  if (report.summary?.verificationFailures) throw Error("verification failed");
  return report;
}

function writeFileSyncNotes(state) {
  writeFileSync(join(state.project, "notes.txt"), "unrelated\n");
}

async function oneEdit(session, state, edit, colors, previous, bucket, sensitivity, pass, fail) {
  const card = cardIndex(edit.screen);
  const other = card ^ 1;
  const otherHash = rowHash(previous, other);
  const previousRejects = !matchWidth(previous, card, edit.width, colors).ok;
  if (sensitivity && !previousRejects) fail(`preimage-not-sensitive-${edit.index}`, { width: edit.width });
  if (sensitivity) pass(`preimage-sensitive-${edit.index}`);
  const row = await applyEdit(state, edit.screen, edit.width);
  const installed = await install(session.evaluate, edit.screen, row.svg);
  const rafReadyMs = installed.rafReadyAt - row.writeReturned;
  if (installed.attr !== String(edit.width)) fail(`dom-attr-${edit.index}`, { attr: installed.attr, width: edit.width });
  pass(`dom-attr-${edit.index}`, { attr: installed.attr });
  const polled = await pollMatch(session.capture, row.writeReturned, edit.screen, edit.width, otherHash, colors);
  if (!polled.matched) {
    fail(`pixels-${edit.index}`, {
      attempts: polled.attempts.slice(0, 5),
      attemptCount: polled.attempts.length,
      profile: polled.attempts.length ? null : "no capture",
    });
  }
  pass(`changed-card-${edit.index}`, { attempts: polled.attempts.length });
  pass(`other-card-stable-${edit.index}`);
  const sample = {
    index: edit.index,
    cohort: sensitivity ? "timed" : "warmup",
    screen: row.screen,
    width: row.width,
    other: row.other,
    otherWidth: row.otherWidth,
    watchFile: row.watchFile,
    affected: row.affected,
    otherSvgStable: row.otherSvgStable,
    rect: row.rect,
    writeCallMs: row.writeCallMs,
    watchMs: row.watchMs,
    modelMs: row.modelMs,
    layoutMs: row.layoutMs,
    replacementMs: row.replacementMs,
    rafReadyMs,
    pageDomDeltaMs: installed.domDeltaMs,
    pageRafDeltaMs: installed.rafDeltaMs,
    domAttr: installed.attr,
    screenshotAcquisitionMs: polled.screenshotAcquisitionMs,
    captureAttempts: polled.attempts.length,
    firstCaptureMatched: polled.attempts[0]?.changed === true && polled.attempts[0]?.otherStable === true,
    preimageRejectedNewWidth: previousRejects,
    svg: row.svg,
  };
  bucket.push(sample);
  return polled.image;
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  const [dui, renderer, evidenceDir] = process.argv.slice(2);
  if (!dui || !renderer || !evidenceDir) {
    console.error("usage: node verify.mjs DUI RENDERER EVIDENCE_DIR");
    process.exit(2);
  }
  try {
    const report = await runVisible(dui, renderer, evidenceDir);
    console.log(JSON.stringify(report.summary));
  } catch (error) {
    console.error(error.stack || error.message || error);
    process.exit(1);
  }
}
