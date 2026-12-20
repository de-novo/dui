#!/usr/bin/env node
import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const fallback = process.argv.includes("--webgl2");
const prefix = fallback ? "map-webgl2" : "map";
const width = Number(option("--width", "390"));
const height = Number(option("--height", "844"));
const output = option(
  "--out",
  path.join(adapterRoot, "evidence", `${prefix}-${width}x${height}.png`),
);
const reportOut = option(
  "--report",
  path.join(adapterRoot, "evidence", `${prefix}-${width}x${height}.json`),
);
const dist = option("--dist", path.join(adapterRoot, "target/web"));

if (!fs.existsSync(path.join(dist, "index.html"))) {
  console.error(`web dist not found: ${dist}; run node scripts/build-web.mjs first`);
  process.exit(2);
}

function findChrome() {
  const candidates = [
    process.env.DUI_CHROMIUM,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error("Chrome/Chromium binary not found; set DUI_CHROMIUM");
}

async function freePort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitForServer(url, child) {
  const deadline = Date.now() + 10000;
  let lastError = "server did not answer";
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`static server exited with ${child.exitCode}`);
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(1000) });
      if (response.ok) return response;
      lastError = `HTTP ${response.status}`;
    } catch (error) {
      lastError = error.message;
    }
    await delay(100);
  }
  throw new Error(`timed out waiting for static server: ${lastError}`);
}

async function startStaticServer(root) {
  const port = await freePort();
  const child = spawn("python3", ["-m", "http.server", String(port), "--bind", "127.0.0.1"], {
    cwd: root,
    stdio: ["ignore", "ignore", "pipe"],
  });
  const url = `http://127.0.0.1:${port}/index.html`;
  const response = await waitForServer(url, child);
  return { child, port, url, responseHeaders: Object.fromEntries(response.headers.entries()) };
}

async function startChrome() {
  const chromeBin = findChrome();
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-web-chrome-"));
  const chrome = spawn(
    chromeBin,
    [
      "--headless",
      ...(fallback ? ["--disable-features=WebGPUService", "--disable-blink-features=WebGPU"] : []),
      "--no-sandbox",
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--no-startup-window",
      "--disable-dev-shm-usage",
      "--remote-debugging-port=0",
      `--window-size=${width},${height}`,
      "--force-device-scale-factor=1",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  const endpoint = await new Promise((resolve, reject) => {
    let stderr = "";
    const timer = setTimeout(() => fail("timed out starting DevTools"), 30000);
    function fail(reason) {
      clearTimeout(timer);
      reject(new Error(`${chromeBin}: ${reason}\n${stderr.trim()}`));
    }
    chrome.once("error", (error) => fail(error.message));
    chrome.once("close", (code, signal) => fail(`Chrome exited (${signal ?? code})`));
    createInterface({ input: chrome.stderr }).on("line", (line) => {
      stderr = `${stderr + line}\n`.slice(-4096);
      const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
      if (match) {
        clearTimeout(timer);
        resolve(new URL(match[1]));
      }
    });
  });
  return { chrome, chromeBin, endpoint, userDataDir };
}

async function connectPage(endpoint) {
  const response = await fetch(`http://${endpoint.host}/json/new?about:blank`, {
    method: "PUT",
    signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) throw new Error(`could not create Chrome page: ${response.status}`);
  const { webSocketDebuggerUrl } = await response.json();
  const ws = new WebSocket(webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Chrome page WebSocket timed out")), 10000);
    ws.addEventListener(
      "open",
      () => {
        clearTimeout(timer);
        resolve();
      },
      { once: true },
    );
    ws.addEventListener(
      "error",
      () => {
        clearTimeout(timer);
        reject(new Error("Chrome page WebSocket failed"));
      },
      { once: true },
    );
  });
  let nextId = 1;
  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      const onMessage = (event) => {
        const message = JSON.parse(String(event.data));
        if (message.id !== id) return;
        ws.removeEventListener("message", onMessage);
        if (message.error) reject(new Error(message.error.message || method));
        else resolve(message.result ?? {});
      };
      ws.addEventListener("message", onMessage);
      ws.send(JSON.stringify({ id, method, params }));
    });
  return { ws, call };
}

async function evaluate(call, expression, awaitPromise = false) {
  const result = await call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise,
  });
  if (result.exceptionDetails) {
    throw new Error(`page evaluation failed: ${JSON.stringify(result.exceptionDetails)}`);
  }
  return result.result?.value;
}

async function exerciseMap(call, initial) {
  const passed = [];
  const center = width / 2;
  const toolbar = height - 32;
  async function check(name, condition) {
    const deadline = Date.now() + 8000;
    let current;
    while (Date.now() < deadline) {
      current = await evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui)");
      if (condition(current)) {
        passed.push(name);
        return current;
      }
      await delay(50);
    }
    throw new Error(`${name} failed: ${JSON.stringify(current)}`);
  }
  const pointer = (type, x, y, buttons = 0) =>
    call("Input.dispatchMouseEvent", {
      type, x, y, buttons, button: "left", clickCount: 1,
    });
  async function click(x, y) {
    await pointer("mouseMoved", x, y);
    await pointer("mousePressed", x, y, 1);
    await pointer("mouseReleased", x, y);
  }
  async function key(key, code) {
    await call("Input.dispatchKeyEvent", {
      type: "keyDown", key, code, text: key.length === 1 ? key : "",
    });
    await call("Input.dispatchKeyEvent", { type: "keyUp", key, code });
  }
  await click(center + 80, toolbar);
  const zoomed = await check("zoom button", (s) => s.zoom > initial.zoom);
  await pointer("mousePressed", center, 240, 1);
  await pointer("mouseMoved", center + 60, 280, 1);
  await pointer("mouseReleased", center + 60, 280);
  await check("drag", (s) => s.pan[0] > zoomed.pan[0] + 40 && s.selected === null);
  await call("Input.dispatchMouseEvent", {
    type: "mouseWheel", x: center, y: 280, deltaX: 0, deltaY: -160,
  });
  await check("wheel", (s) => s.zoom > zoomed.zoom);
  await click(center + 132, toolbar);
  await check("fit", (s) => s.zoom === initial.zoom);
  await click(initial.pan[0] + initial.zoom * 195, initial.pan[1] + initial.zoom * 330);
  await check("inspect node", (s) => s.selected === 0 && s.node);
  await key("s", "KeyS");
  await check("slot", (s) => s.slots?.[0] === "Weekend pass");
  await key("ArrowRight", "ArrowRight");
  await check("arrow", (s) => s.selected === 1);
  await key("Tab", "Tab");
  await check("tab", (s) => s.selected === 2);
  await key("Escape", "Escape");
  await check("close", (s) => s.selected === null && s.zoom === initial.zoom);
  await click(width - 48, 32);
  await check("theme", (s) => s.theme === "dark");
  await click(width - 132, 32);
  await check("viewport", (s) => s.viewport[0] === 1440 && s.painted === 40);
  await key("/", "Slash");
  for (const c of "seoul") await key(c, `Key${c.toUpperCase()}`);
  await check("filter", (s) => s.visible === 5 && s.filter === "seoul");
  await key("Escape", "Escape");
  const reset = await check("clear filter", (s) => s.visible === 40);
  await key("+", "Equal");
  const enlarged = await check("plus", (s) => s.zoom > reset.zoom);
  await key("-", "Minus");
  await check("minus", (s) => s.zoom < enlarged.zoom);
  await key("0", "Digit0");
  await check("reset", (s) => s.zoom === reset.zoom);
  return passed;
}

let server;
let chromeSession;
let ws;
try {
  server = await startStaticServer(dist);
  chromeSession = await startChrome();
  const page = await connectPage(chromeSession.endpoint);
  ws = page.ws;
  const call = page.call;
  const consoleMessages = [];
  const errors = [];
  ws.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.method === "Runtime.exceptionThrown") {
      errors.push(message.params.exceptionDetails.exception?.description ?? "Uncaught exception");
    }
    if (message.method !== "Runtime.consoleAPICalled") return;
    const text = (message.params?.args ?? [])
      .map((argument) => argument.value ?? argument.description ?? "")
      .join(" ");
    if (message.params.type === "error") errors.push(text);
    consoleMessages.push(text);
  });
  await call("Page.enable");
  await call("Runtime.enable");
  await call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  // Measure from navigation to the first frame opportunity after GPUI paints.
  await call("Page.addScriptToEvaluateOnNewDocument", {
    source: `addEventListener("TrunkApplicationStarted", event => {
      window.mapMemory = event.detail.wasm.memory;
    }, {once: true});
    new MutationObserver((_, observer) => {
      const state = JSON.parse(document.documentElement?.dataset.duiGpui || "null");
      if (!state?.ready) return;
      observer.disconnect();
      requestAnimationFrame(() => requestAnimationFrame(() => {
        window.firstMapFrame = performance.now();
      }));
    }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-dui-gpui"] });`,
  });
  await call("Page.navigate", { url: server.url });

  let state;
  const deadline = Date.now() + 30000;
  while (Date.now() < deadline) {
    const text = await evaluate(
      call,
      'document.documentElement.getAttribute("data-dui-gpui")',
    );
    if (text) {
      state = JSON.parse(text);
      if (state.ready === true || state.error) break;
    }
    await delay(100);
  }
  if (!state || state.loading) throw new Error("timed out waiting for data-dui-gpui readiness state");
  await evaluate(
    call,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
    true,
  );
  await delay(250);
  const environment = await evaluate(
    call,
    `(() => ({
      firstMapFrameMs: window.firstMapFrame,
      wasmBytes: window.mapMemory?.buffer.byteLength,
      innerWidth: window.innerWidth,
      innerHeight: window.innerHeight,
      devicePixelRatio: window.devicePixelRatio,
      crossOriginIsolated: window.crossOriginIsolated,
      navigatorGpu: Boolean(navigator.gpu),
      canvasCount: document.querySelectorAll("canvas").length,
      userAgent: navigator.userAgent
    }))()`,
  );
  fs.mkdirSync(path.dirname(output), { recursive: true });
  const screenshot = await call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  fs.writeFileSync(output, Buffer.from(screenshot.data, "base64"));
  const graphicsMessage = consoleMessages.find((message) =>
    message.includes("Browser graphics initialized successfully"),
  );
  const backend = /BrowserWebGpu/.test(graphicsMessage ?? "")
    ? "WebGPU"
    : /\bGl\b/.test(graphicsMessage ?? "")
      ? "WebGL2"
      : "unknown";
  const heap = await call("Runtime.getHeapUsage");
  const interactions = state.ready && process.argv.includes("--interact")
    ? await exerciseMap(call, state) : [];
  const report = {
    output: path.basename(output),
    errors,
    heap,
    interactions,
    width,
    height,
    environment,
    state,
    backend,
    graphicsMessage: graphicsMessage ?? null,
    responseHeaders: {
      crossOriginOpenerPolicy: server.responseHeaders["cross-origin-opener-policy"] ?? null,
      crossOriginEmbedderPolicy: server.responseHeaders["cross-origin-embedder-policy"] ?? null,
      server: server.responseHeaders.server ?? null,
    },
    consoleMessages,
  };
  fs.mkdirSync(path.dirname(reportOut), { recursive: true });
  fs.writeFileSync(reportOut, `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify(report));
  if (state.ready !== true) process.exitCode = 1;
  if (backend === "unknown" || (fallback && backend !== "WebGL2")) process.exitCode = 1;
  if (errors.length || environment.crossOriginIsolated || environment.canvasCount !== 1 ||
      state.cards < 40 || state.painted !== state.cards || state.edges < 1 ||
      !environment.firstMapFrameMs) process.exitCode = 1;
} catch (error) {
  console.error(error.stack || error.message);
  process.exitCode = 1;
} finally {
  if (ws) ws.close();
  if (chromeSession) {
    chromeSession.chrome.kill("SIGTERM");
    chromeSession.chrome.stderr.destroy();
    try {
      fs.rmSync(chromeSession.userDataDir, { recursive: true, force: true, maxRetries: 3 });
    } catch {}
  }
  if (server) server.child.kill("SIGTERM");
}
