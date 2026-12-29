#!/usr/bin/env node
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { dashboard } from "../fixtures/dashboard.mjs";
import { removeProfileAfter } from "./chromium.mts";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

const fallback = process.argv.includes("--webgl2");
const width = Number(option("--width", "390"));
const dashboardCards = process.argv.includes("--dashboard") ? (width < 760 ? 1 : 3) : 0;
const prefix = (dashboardCards ? "dashboard" : "map") + (fallback ? "-webgl2" : "");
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
  console.error(`web dist not found: ${dist}; run cargo run --locked -p dui-check -- gpui-web-build --viewer from the repository root`);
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
  removeProfileAfter(chrome, userDataDir);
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
  return { chrome, chromeBin, endpoint };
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

// Generate exactly the JSON served by a saved run and the Pages overview decoder.
// Keep the private HOME and all unrelated run files outside the HTTP root.
async function prepareRun(binary) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-run-"));
  const dir = fs.mkdtempSync(path.join(dist, "test-run-"));
  try {
    fs.copyFileSync(path.join(adapterRoot, "fixtures/run/App.tsx"), path.join(home, "App.tsx"));
    const result = JSON.parse(execFileSync(path.resolve(binary), ["map", ".", "--entry", "App.tsx"], {
      cwd: home, env: { ...process.env, HOME: home, DUI_OFFLINE: "1" },
    }));
    for (const file of ["graph.json", "source-model.json", "source-inputs.json"]) {
      const src = path.join(result.output, file);
      if (fs.existsSync(src)) fs.copyFileSync(src, path.join(dir, file));
    }
    const { decodeOverview } = await import("../../../scripts/lib/overview.ts");
    const graph = JSON.parse(fs.readFileSync(path.join(dir, "graph.json")));
    fs.writeFileSync(path.join(dir, "overview.json"), JSON.stringify(decodeOverview(graph)));
    return dir;
  } catch (error) {
    fs.rmSync(dir, { recursive: true, force: true });
    throw error;
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}

async function exerciseMap(call, initial) {
  const passed = [];
  const center = width / 2;
  const toolbar = initial.railWidth + 39;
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
  await click(toolbar, height - 163);
  const zoomed = await check("zoom button", (s) => s.zoom > initial.zoom);
  await pointer("mousePressed", center, 240, 1);
  await pointer("mouseMoved", center + 60, 280, 1);
  await pointer("mouseReleased", center + 60, 280);
  await check("drag", (s) => s.pan[0] > zoomed.pan[0] + 40 && s.selected === null);
  await call("Input.dispatchMouseEvent", {
    type: "mouseWheel", x: center, y: 280, deltaX: 0, deltaY: -160,
  });
  await check("wheel", (s) => s.zoom > zoomed.zoom);
  await click(toolbar, height - 91);
  await check("fit", (s) => s.zoom === initial.zoom);
  await click(initial.pan[0] + initial.zoom * 195, initial.pan[1] + initial.zoom * 330);
  await check("inspect node", (s) => s.selected === 0 && s.node);
  await key("s", "KeyS");
  await check("slot", (s) => s.slots?.[0] === "Weekend pass");
  await key("ArrowRight", "ArrowRight");
  await check("arrow", (s) => s.selected === 1);
  await key("Tab", "Tab");
  await check("inspect focus", (s) => s.selected === 1);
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
  await key("v", "KeyV");
  await check("phone viewport", (s) => s.viewport[0] === 390);
  const { x, y } = await evaluate(call, `(() => {
    const field = document.querySelector("#find");
    window.compositionEvents = [];
    for (const name of ["compositionstart","compositionupdate","compositionend"]) {
      field.addEventListener(name, () => window.compositionEvents.push(name));
    }
    const r = field.getBoundingClientRect();
    return {x: r.x + 12, y: r.y + 20};
  })()`);
  await call("Emulation.setTouchEmulationEnabled", { enabled: true });
  await call("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  await call("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await delay(250);
  assert.equal(await evaluate(call, "document.activeElement.id"), "find");
  for (const text of ["ㅅ", "서", "서울"]) {
    await call("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
    await check("preedit " + text, (s) => s.filter === text);
  }
  await call("Input.insertText", { text: "서울" });
  await check("Korean search", (s) => s.filter === "서울" && s.visible === 5);
  const events = await evaluate(call, "window.compositionEvents");
  assert.equal(events.at(0), "compositionstart");
  assert(events.includes("compositionupdate"));
  assert.equal(events.at(-1), "compositionend");
  await key("Enter", "Enter");
  await key("ArrowRight", "ArrowRight");
  await check("Korean selection", (s) => s.selection?.name === "서울 Explore");
  assert.match(await evaluate(call, 'document.querySelector("#status").textContent'), /서울 Explore, 5 of 40 screens, dark theme, 390×844/);
  await call("Emulation.setTouchEmulationEnabled", { enabled: false });
  const selected = await evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui)");
  await click(selected.pan[0] + 195 * selected.zoom, selected.pan[1] + 120 * selected.zoom);
  await check("selected text", (s) => s.selection?.text === "서울");
  if (width < 760) await key("i", "KeyI");
  await call("Browser.grantPermissions", {
    origin: new URL(server.url).origin, permissions: ["clipboardReadWrite", "clipboardSanitizedWrite"],
  });
  for (const [field, expected] of [["text", "서울"], ["source", "Guide.tsx:16:1"]]) {
    await evaluate(call, `(() => {
      const field = document.querySelector("#field");
      field.value = "${field}";
      field.dispatchEvent(new Event("change"));
      document.querySelector("#copy").click();
    })()`);
    await delay(100);
    assert.equal(await evaluate(call, "navigator.clipboard.readText()", true), expected);
    passed.push("copy " + field);
  }
  // Return keyboard focus from #value/#copy back to GPUI canvas textarea.
  await evaluate(call, 'document.querySelector("textarea").focus()');
  // Slice 3: Inspector tabs (empty diff/comments on City Guide)
  await key("2", "Digit2");
  await check("empty diff tab", (s) => s.tab === "diff" && s.hasDiff === false);
  await key("3", "Digit3");
  await check("empty comments tab", (s) => s.tab === "comments" && s.commentCount === 0);
  await key("1", "Digit1");
  await check("inspect tab", (s) => s.tab === "inspect");

  // Slice 3: Multi-project switcher -> Workspace TSX (real dui map expansion)
  await key("p", "KeyP");
  await check(
    "switch project workspace",
    (s) =>
      s.activeProject === "workspace" &&
      s.cards === 5 &&
      s.painted === 4 &&
      s.hasDiff === true &&
      s.commentCount === 3,
  );
  // Select /overview: must not invent states or overlays
  await evaluate(call, 'window.__duiGpuiDispatch("select", "/overview")');
  await check(
    "overview has no invented states",
    (s) => s.selection?.route === "/overview" && (s.states?.length ?? 0) === 0,
  );
  // Select /orders: switch declared states from source-inputs.json
  await evaluate(call, 'window.__duiGpuiDispatch("select", "/orders")');
  await check(
    "orders declared states",
    (s) =>
      s.selection?.route === "/orders" &&
      s.state === "default" &&
      Array.isArray(s.states) &&
      s.states.includes("empty") &&
      s.states.includes("filter-open"),
  );
  await evaluate(call, 'window.__duiGpuiDispatch("state", "empty")');
  await check("state switch empty", (s) => s.state === "empty");
  await evaluate(call, 'window.__duiGpuiDispatch("state", "filter-open")');
  await check("state switch filter-open", (s) => s.state === "filter open");
  // Diff & Comments tabs on Workspace
  await key("2", "Digit2");
  await check(
    "workspace diff tab",
    (s) => s.tab === "diff" && s.diffSummary?.changed === 2 && s.diffSummary?.added === 1,
  );
  await key("3", "Digit3");
  await check(
    "workspace comments tab",
    (s) => s.tab === "comments" && s.openComments === 2 && s.screenComments === 2,
  );
  // Select /billing: must remain unverified · not-rendered with zero PNG requests
  await evaluate(call, 'window.__duiGpuiDispatch("select", "/billing")');
  await check(
    "unverified missing-model screen",
    (s) =>
      s.selection?.route === "/billing" &&
      String(s.selection?.error || "").includes("unverified · not-rendered"),
  );

  // Slice 3: Multi-project switcher -> Dispatch HTML+CSS with declared <dialog> overlay
  await key("p", "KeyP");
  await check(
    "switch project dispatch",
    (s) => s.activeProject === "dispatch" && s.cards === 3 && s.painted === 3,
  );
  await evaluate(call, 'window.__duiGpuiDispatch("select", "/collection.html")');
  await check(
    "dispatch declared overlay",
    (s) =>
      s.selection?.route === "/collection.html" &&
      Array.isArray(s.overlays) &&
      s.overlays.includes("instructions"),
  );
  await key("o", "KeyO");
  await check("overlay open", (s) => s.overlay === "instructions");
  await key("o", "KeyO");
  await check("overlay closed", (s) => s.overlay === null);
  // Cycle back to City Guide
  await key("p", "KeyP");
  await check("switch project back", (s) => s.activeProject === "city-guide" && s.cards === 40);

  assert.equal(await evaluate(call, "document.documentElement.scrollWidth - innerWidth"), 0);
  return passed;
}

async function verifyManifest(call) {
  const results = [];
  for (const manifestFile of ["showcase/projects.json", "showcase/runs.json"]) {
    const url = new URL(server.url);
    url.searchParams.set("manifest", manifestFile);
    await call("Page.navigate", { url: url.href });
    await delay(150);
    const state = await evaluate(call, `new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("Manifest load timed out")), 15000);
      function read() {
        const s = JSON.parse(document.documentElement.dataset.duiGpui || "{}");
        if (!s.ready && !s.error) return requestAnimationFrame(read);
        clearTimeout(timer);
        resolve({...s, overflow: document.documentElement.scrollWidth - innerWidth});
      }
      read();
    })`, true);
    assert.equal(state.ready, true, JSON.stringify(state));
    assert.equal(state.activeProject, "workspace");
    assert.equal(state.cards, 5);
    assert.equal(state.painted, 4);
    assert.equal(state.hasDiff, true);
    assert.equal(state.commentCount, 3);
    assert.equal(state.overflow, 0);
    results.push({
      manifest: manifestFile,
      projects: state.projects?.length ?? 0,
      activeProject: state.activeProject,
      cards: state.cards,
      painted: state.painted,
      overflow: state.overflow,
    });
  }
  return results;
}

async function verifyRun(call, dir) {
  const results = [];
  for (const file of ["", "/graph.json", "/overview.json", "/source-model.json"]) {
    const url = new URL(server.url);
    url.searchParams.set("archive", path.basename(dir) + file);
    await call("Page.navigate", { url: url.href });
    await delay(150);
    const state = await evaluate(call, `new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("Run load timed out")), 15000);
      function read() {
        const s = JSON.parse(document.documentElement.dataset.duiGpui || "{}");
        if (!s.ready && !s.error) return requestAnimationFrame(read);
        clearTimeout(timer);
        resolve({...s, overflow: document.documentElement.scrollWidth - innerWidth});
      }
      read();
    })`, true);
    assert.equal(state.ready, true, JSON.stringify(state));
    assert.equal(state.cards, 2);
    assert.equal(state.edges, 2);
    assert.equal(state.painted, 2);
    assert.equal(state.layoutMode, "shared");
    assert.equal(state.overflow, 0);
    assert.equal(state.missingByProbe["한국어"], 0);
    assert.equal(state.missingByProbe["中文漢字"], 0);
    assert(state.probeMissing <= 1);
    results.push({ input: file || "directory", painted: state.painted, edges: state.edges, overflow: state.overflow });
  }
  return results;
}

let runDir;
let fixtureDir;
let server;
let chromeSession;
let ws;
try {
  if (option("--dui", null)) runDir = await prepareRun(option("--dui"));
  if (dashboardCards) {
    fixtureDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-dashboard-"));
    fs.cpSync(dist, fixtureDir, { recursive: true });
    fs.writeFileSync(path.join(fixtureDir, "dashboard.json"), JSON.stringify(dashboard(dashboardCards)));
  }
  if (process.argv.includes("--value-sets")) {
    fixtureDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-value-sets-"));
    fs.cpSync(dist, fixtureDir, { recursive: true });
    // Use an explicit fixture filename so source-only archives do not probe
    // for an optional expanded-model.json that the fixture does not ship.
    const workspace = path.join(fixtureDir, "showcase/workspace");
    fs.copyFileSync(path.join(workspace, "source-model.json"), path.join(workspace, "orders.json"));
    const overview = path.join(workspace, "overview.json");
    fs.writeFileSync(overview, fs.readFileSync(overview, "utf8").replaceAll('"source-model.json"', '"orders.json"'));
    fs.cpSync(workspace, path.join(fixtureDir, "second"), { recursive: true });
    fs.mkdirSync(path.join(fixtureDir, "archive"), { recursive: true });
    fs.cpSync(workspace, path.join(fixtureDir, "archive/workspace"), { recursive: true });
    fs.cpSync(path.join(fixtureDir, "showcase/dispatch"), path.join(fixtureDir, "archive/dispatch"), { recursive: true });
    fs.writeFileSync(path.join(fixtureDir, "archive/runs.json"), JSON.stringify({
      projects: [
        { id: "guide", name: "City Guide", builtin: "demo" },
        { id: "workspace", name: "Workspace · TSX", archive: "workspace/overview.json" },
        { id: "dispatch", name: "Dispatch · HTML", archive: "dispatch/graph.json" },
      ],
    }));
  }
  server = await startStaticServer(fixtureDir ?? dist);
  if (dashboardCards) server.url += "?archive=dashboard.json&reports=all";
  chromeSession = await startChrome();
  const page = await connectPage(chromeSession.endpoint);
  ws = page.ws;
  const call = page.call;
  const consoleMessages = [];
  const errors = [];
  ws.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.method === "Network.responseReceived") {
      const response = message.params.response;
      if (response.status >= 400) errors.push(`HTTP ${response.status} ${response.url}`);
      if (response.mimeType === "image/png" || message.params.type === "Image") {
        errors.push(`Unexpected image request ${response.url}`);
      }
    }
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
  await call("Network.enable");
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
      // The gate below reads what the pictures do not show, so every one needs its report.
      const reported = !dashboardCards || state.reported === dashboardCards;
      if ((state.ready === true && reported) || state.error) break;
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
      overflow: document.documentElement.scrollWidth - innerWidth,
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
  if (process.argv.includes("--value-sets")) {
    const status = () => evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui)");
    const frame = async (index) => {
      const result = await call("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(output.replace(/\.png$/, `-${index}.png`), Buffer.from(result.data, "base64"));
    };
    const mobile = width < 760;
    const tap = async (x, y, touch = mobile) => {
      if (touch) {
        await call("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
        await call("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      } else {
        for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) {
          await call("Input.dispatchMouseEvent", {
            type, x, y, button: "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1,
          });
        }
      }
      await delay(220);
      return status();
    };
    const key = async (key, modifiers = 0) => {
      for (const type of ["keyDown", "keyUp"]) {
        await call("Input.dispatchKeyEvent", { type, key, modifiers, code: key === " " ? "Space" : key });
        await delay(85);
      }
      return status();
    };
    const scroll = async () => {
      if (!mobile) return;
      await call("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x: 180, y: 706 }] });
      for (let y = 696; y >= 606; y -= 10) {
        await call("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: 180, y }] });
        await delay(30);
      }
      await delay(200);
      await call("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
      await delay(450);
    };
    const initial = state;
    const select = async () => {
      const focused = await tap(initial.pan[0] + initial.zoom * 195, initial.pan[1] + initial.zoom * 330);
      assert.equal(focused.selected, 0);
      await frame("focus");
      if (!mobile) return focused;
      assert.equal(focused.inspectorOpen, false);
      assert(focused.zoom > 0.75);
      return tap(155, 28);
    };
    await frame("map");
    const inspected = await select();
    assert.equal(inspected.inspectorOpen, true);
    const overview = await key("m");
    assert.equal(overview.selected, inspected.selected);
    assert.equal(overview.inspectorOpen, true);
    assert(overview.zoom < inspected.zoom);
    assert.equal((await key("m")).zoom, inspected.zoom);
    await frame(0);
    const requests = await evaluate(call, "performance.getEntriesByType('resource').length");
    const opened = await tap(mobile ? 99 : 1179, mobile ? 667 : 303);
    assert.equal(opened.slots[1], true);
    await frame(1);
    const pass = await tap(mobile ? 145 : 1225, mobile ? 610 : 240, !mobile);
    assert.equal(pass.slots[0], "Weekend pass");
    await scroll();
    await frame(2);
    for (const [index, count] of ["0", "1", "many"].entries()) {
      const changed = await tap((mobile ? 268 : 1312) + index * 36, mobile ? 620 : 372);
      assert.equal(changed.lists[0].count, count);
      await frame(3 + index);
    }
    const saved = await tap(mobile ? 334 : 1375, mobile ? 658 : 412);
    assert.equal(saved.activeValueSet, "set-1");
    await frame(6);
    await tap(mobile ? 268 : 1312, mobile ? 620 : 372);
    await frame(7);
    assert.equal(await evaluate(call, "performance.getEntriesByType('resource').length"), requests);
    await call("Page.reload");
    await delay(500);
    const reloadDeadline = Date.now() + 30000;
    while (!(await evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui || '{}').ready"))) {
      if (Date.now() > reloadDeadline) throw new Error("viewer reload timed out");
      await delay(100);
    }
    const reloaded = await select();
    assert.equal(reloaded.savedValueSets[0].id, "set-1");
    const beforeApply = await evaluate(call, "performance.getEntriesByType('resource').length");
    await scroll();
    const restored = await tap(mobile ? 160 : 1230, mobile ? 696 : 452);
    assert.equal(restored.activeValueSet, "set-1");
    assert.equal(restored.lists[0].itemCount, 3);
    assert.equal(restored.slotDetails.find((slot) => slot.name === "isOpen").current, true);
    assert.equal(await evaluate(call, "performance.getEntriesByType('resource').length"), beforeApply);
    await frame(8);
    state.valueSetVerification = restored;
    const deleted = await tap(mobile ? 355 : 1401, mobile ? 696 : 452);
    assert.equal(deleted.savedValueSets.length, 0);
    await frame(9);
    await key("Escape");
    await select();
    await key("Tab");
    assert.equal((await key("Enter")).slots[0], "Day pass");
    for (let i = 0; i < 3; i++) await key("Tab");
    await frame(10);
    assert.equal((await key("Enter")).slots[1], false);
    for (let i = 0; i < 2; i++) await key("Tab");
    assert.equal((await key(" ")).lists[0].count, "0");
    for (let i = 0; i < 3; i++) await key("Tab");
    await frame(11);
    assert.equal((await key("Enter")).savedValueSets.length, 1);
    await key("Tab", 8);
    assert.equal((await key("Enter")).lists[0].count, "many");
    await key("Tab");
    await key("Tab");
    assert.equal((await key(" ")).lists[0].count, "0");
    await frame(12);
    await key("Tab");
    assert.equal((await key("Enter")).savedValueSets.length, 0);
    await frame(13);
  }
  const screenshot = await call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  fs.writeFileSync(output, Buffer.from(screenshot.data, "base64"));
  if (process.argv.includes("--value-sets")) {
    // Two same-origin standalone archives share a route and an identical model.
    const command = async (name, value) => {
      await evaluate(call, `window.__duiGpuiDispatch(${JSON.stringify(name)}, ${JSON.stringify(value)})`);
      await delay(180);
      return evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui)");
    };
    const openOrders = async (directory) => {
      const url = new URL(server.url);
      url.searchParams.set("archive", directory + "/overview.json");
      await call("Page.navigate", { url: url.href });
      await delay(500);
      const deadline = Date.now() + 30000;
      while (!(await evaluate(call, "JSON.parse(document.documentElement.dataset.duiGpui || '{}').ready"))) {
        if (Date.now() > deadline) throw new Error("standalone archive timed out");
        await delay(100);
      }
      const selected = await command("select", "/orders");
      assert.equal(selected.selection.route, "/orders");
      return selected;
    };
    const first = await openOrders("showcase/workspace");
    await command("state", "empty");
    assert.equal((await command("saveSet", "First")).activeValueSet, "first");
    const second = await openOrders("second");
    assert.notEqual(first.activeProject, second.activeProject);
    assert.deepEqual(second.savedValueSets, []);
    assert.equal((await command("applySet", "first")).state, "default");
    await command("deleteSet", "first");
    const reopened = await openOrders("showcase/workspace");
    assert.equal(reopened.activeProject, first.activeProject);
    assert.equal((await command("applySet", "first")).state, "empty");
    const future = JSON.stringify({ schemaVersion: 99, screens: {} });
    await evaluate(call, `localStorage.setItem("dui.gpui.valueSets.v1", ${JSON.stringify(future)})`);
    await command("saveSet", "Blocked");
    assert.equal(await evaluate(call, 'localStorage.getItem("dui.gpui.valueSets.v1")'), future);
  }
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
  const manifests = state.ready && process.argv.includes("--interact")
    ? await verifyManifest(call) : [];
  const initialMessages = consoleMessages.slice();
  const archives = runDir ? await verifyRun(call, runDir) : [];
  const report = {
    archives,
    manifests,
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
    consoleMessages: initialMessages,
  };
  fs.mkdirSync(path.dirname(reportOut), { recursive: true });
  fs.writeFileSync(reportOut, `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify(report));
  if (state.missingByProbe?.["한국어"] !== 0 || state.missingByProbe?.["中文漢字"] !== 0) process.exitCode = 1;
  if (environment.overflow !== 0 || !Number.isInteger(state.probeMissing) || state.probeMissing > 1) process.exitCode = 1;
  if (state.ready !== true) process.exitCode = 1;
  if (dashboardCards && (state.unrenderable || state.unresolved || state.reported !== dashboardCards ||
      backend !== (fallback ? "WebGL2" : "WebGPU") ||
      environment.innerWidth !== width || environment.innerHeight !== height)) process.exitCode = 1;
  if (backend === "unknown" || (fallback && backend !== "WebGL2")) process.exitCode = 1;
  if (errors.length || environment.crossOriginIsolated || environment.canvasCount !== 1 ||
      (dashboardCards ? state.cards !== dashboardCards : state.cards < 40 || state.edges < 1) ||
      state.painted !== state.cards ||
      !environment.firstMapFrameMs) process.exitCode = 1;
} catch (error) {
  console.error(error.stack || error.message);
  process.exitCode = 1;
} finally {
  if (ws) ws.close();
  if (chromeSession) {
    chromeSession.chrome.kill("SIGTERM");
    chromeSession.chrome.stderr.destroy();
  }
  if (server) server.child.kill("SIGTERM");
  if (runDir) fs.rmSync(runDir, { recursive: true, force: true });
  if (fixtureDir) fs.rmSync(fixtureDir, { recursive: true, force: true });
}
