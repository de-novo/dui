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

const width = Number(option("--width", "390"));
const height = Number(option("--height", "844"));
const output = option(
  "--out",
  path.join(adapterRoot, "evidence", `web-${width}x${height}.png`),
);
const reportOut = option(
  "--report",
  path.join(adapterRoot, "evidence", `web-${width}x${height}.json`),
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
  ws.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.method !== "Runtime.consoleAPICalled") return;
    const text = (message.params?.args ?? [])
      .map((argument) => argument.value ?? argument.description ?? "")
      .join(" ");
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
      if (state.ready === true || state.ready === false) break;
    }
    await delay(100);
  }
  if (!state) throw new Error("timed out waiting for data-dui-gpui readiness state");
  await evaluate(
    call,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
    true,
  );
  await delay(250);
  const environment = await evaluate(
    call,
    `(() => ({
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
  const report = {
    output,
    url: server.url,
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
  if (backend === "unknown") process.exitCode = 1;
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
