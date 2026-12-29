// Chromium checks for the GPUI WebAssembly viewer served by `dui open`.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as pause } from "node:timers/promises";

import { findChrome, type ChromiumPage } from "./chromium-page.mts";
import { pngHasInk } from "./png-ink.mts";

export const gpuiViewports = [
  { width: 1440, height: 920, mobile: false },
  { width: 390, height: 844, mobile: true },
] as const;

type Viewport = { width: number; height: number; mobile: boolean };

const missQuery = "zzz-dui-gpui-nomatch";

export type GpuiProbeGraph = {
  nodes?: { kind?: string; label?: string; name?: string }[];
  cells?: { path?: string }[];
};

type GpuiState = {
  width?: number;
  height?: number;
  zoom?: number;
  pan?: [number, number];
  selected?: number | null;
  ready?: boolean;
  error?: string | null;
  renderer?: string;
  cards?: number;
  visible?: number;
  theme?: string;
  viewport?: [number, number];
  filter?: string;
  tab?: string;
  selection?: { route?: string };
};

type ControlBox = {
  selector: string;
  hidden: boolean;
  width: number;
  height: number;
  left: number;
  top: number;
  right: number;
  bottom: number;
  text: string;
  value: string;
};

type Layout = {
  overflow: number;
  width: number;
  height: number;
  controls: ControlBox[];
};

type CdpParams = {
  type?: string;
  canceled?: boolean;
  errorText?: string;
  requestId?: string;
  request?: { url?: string };
  response?: { url?: string; status?: number; mimeType?: string };
  args?: { value?: unknown; description?: string }[];
  entry?: { level?: string; text?: string };
  exceptionDetails?: { text?: string; exception?: { description?: string } };
};

export function viewerShell(html: string): "gpui" | "canvas" {
  if (
    html.includes("dui-render-gpui-web") ||
    (html.includes('id="tools"') && html.includes('id="find"'))
  ) {
    return "gpui";
  }
  return "canvas";
}

export function gpuiFilterProbe(graph: GpuiProbeGraph): string {
  const screen = graph.nodes?.find((node) => node.kind === "screen");
  const label = (screen?.name || screen?.label || "").trim();
  if (label) return label.slice(0, 120);
  return (graph.cells?.find((cell) => cell.path)?.path ?? "").trim().slice(0, 120);
}

function wasmReferences(text: string, base: string): string[] {
  const urls = new Set<string>();
  for (const match of text.matchAll(/[\w./@~-]+\.wasm\b/g)) {
    urls.add(new URL(match[0], base).href);
  }
  return [...urls];
}

async function wasmAssetUrls(pageUrl: string, html: string): Promise<string[]> {
  const direct = wasmReferences(html, pageUrl);
  if (direct.length > 0) return direct;
  const scripts = new Set<string>();
  for (const match of html.matchAll(/(?:src|href)=["']([^"']+\.js)["']/g)) {
    scripts.add(new URL(match[1], pageUrl).href);
  }
  const nested: string[] = [];
  for (const script of scripts) {
    const response = await fetch(script);
    assert.equal(response.status, 200, script);
    nested.push(...wasmReferences(await response.text(), script));
  }
  return [...new Set(nested)];
}

async function assertWasmServed(pageUrl: string, html: string): Promise<string[]> {
  const urls = await wasmAssetUrls(pageUrl, html);
  assert(urls.length > 0, "GPUI viewer did not reference a .wasm asset");
  for (const asset of urls) {
    const response = await fetch(asset);
    const type = (response.headers.get("content-type") ?? "").split(";")[0]?.trim().toLowerCase();
    await response.body?.cancel();
    assert.equal(response.status, 200, asset);
    assert.equal(type, "application/wasm", `${asset} content-type ${type}`);
  }
  return urls;
}

function sameOrigin(resource: string, pageUrl: string): boolean {
  try {
    return new URL(resource).origin === new URL(pageUrl).origin;
  } catch {
    return false;
  }
}

function roundedPair(value: unknown): [number, number] {
  assert(Array.isArray(value) && value.length === 2, `viewport ${JSON.stringify(value)}`);
  return [Math.round(Number(value[0])), Math.round(Number(value[1]))];
}

function toggledViewport(current: [number, number]): [number, number] {
  return current[0] === 390 ? [1440, 920] : [390, 844];
}

function deviceScaleFactor(viewport: { mobile: boolean }) {
  return viewport.mobile ? 2 : 1;
}

/** Set the viewport and record what the page fails to load, logs as an error or throws. */
async function watchPage(page: ChromiumPage, pageUrl: string, viewport: Viewport) {
  const problems: string[] = [];
  const requestUrls = new Map<string, string>();
  const wasmResponses: { url: string; status: number; mime: string }[] = [];
  page.ws.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data)) as { method?: string; params?: CdpParams };
    const { method, params } = message;
    if (!method || !params) return;
    if (method === "Network.requestWillBeSent" && params.requestId && params.request?.url) {
      requestUrls.set(params.requestId, params.request.url);
    }
    if (method === "Network.responseReceived" && params.response) {
      const url = params.response.url ?? "";
      const status = params.response.status ?? 0;
      const mime = (params.response.mimeType ?? "").toLowerCase();
      if (url.endsWith(".wasm") || mime.includes("wasm")) wasmResponses.push({ url, status, mime });
      if (status >= 400 && sameOrigin(url, pageUrl)) problems.push(`HTTP ${status} ${url}`);
    }
    if (method === "Network.loadingFailed" && !params.canceled) {
      const url = (params.requestId && requestUrls.get(params.requestId)) || "";
      if (!url || sameOrigin(url, pageUrl)) {
        problems.push(`network failed ${params.errorText ?? "unknown"} ${url}`.trim());
      }
    }
    if (method === "Runtime.consoleAPICalled" && params.type === "error") {
      const text = (params.args ?? []).map((arg) => arg.value ?? arg.description ?? "").join(" ");
      problems.push(`console ${text}`);
    }
    if (method === "Log.entryAdded" && params.entry?.level === "error") {
      problems.push(`log ${params.entry.text ?? ""}`);
    }
    if (method === "Runtime.exceptionThrown") {
      const details = params.exceptionDetails;
      problems.push(`page ${details?.exception?.description ?? details?.text ?? "exception"}`);
    }
  });

  await page.call("Network.enable");
  await page.call("Network.setCacheDisabled", { cacheDisabled: true });
  await page.call("Runtime.enable");
  await page.call("Log.enable");
  await page.call("Emulation.setDeviceMetricsOverride", {
    width: viewport.width,
    height: viewport.height,
    deviceScaleFactor: deviceScaleFactor(viewport),
    mobile: viewport.mobile,
  });
  return { problems, wasmResponses };
}

async function verifyViewport(
  page: ChromiumPage,
  pageUrl: string,
  viewport: Viewport,
  filterProbe: string,
) {
  const { problems, wasmResponses } = await watchPage(page, pageUrl, viewport);

  if (viewport.mobile)
    await page.call("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });

  async function evaluate<T>(expression: string): Promise<T> {
    try {
      const response = await page.call("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      });
      if (response.exceptionDetails) throw Error(JSON.stringify(response.exceptionDetails));
      return (response.result as { value: T }).value;
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      if (/context|destroyed|navigat/i.test(message)) return undefined as T;
      throw error;
    }
  }

  async function readState(): Promise<GpuiState> {
    return (
      (await evaluate<GpuiState>(
        'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
      )) ?? {}
    );
  }

  async function waitFor(
    label: string,
    check: (state: GpuiState) => boolean,
    timeoutMs: number,
  ): Promise<GpuiState> {
    const deadline = Date.now() + timeoutMs;
    let state: GpuiState = {};
    do {
      assert.deepEqual([...problems], [], label);
      state = await readState();
      assert(!state.error, `${label}: ${state.error}`);
      if (state.ready && check(state)) return state;
      await pause(80);
    } while (Date.now() < deadline);
    throw Error(`${label} timeout ${JSON.stringify(state)}`);
  }

  function assertLayout(layout: Layout) {
    assert.equal(layout.overflow, 0, "horizontal overflow");
    assert.equal(layout.width, viewport.width, "viewport width");
    assert.equal(layout.height, viewport.height, "viewport height");
    for (const control of layout.controls) {
      assert.equal(control.hidden, false, `${control.selector} hidden`);
      assert(control.width > 0 && control.height > 0, `${control.selector} has no box`);
      assert(control.left >= -0.5 && control.top >= -0.5, `${control.selector} origin`);
      assert(control.right <= viewport.width + 0.5, `${control.selector} clipped on the right`);
      assert(control.bottom <= viewport.height + 0.5, `${control.selector} clipped on the bottom`);
    }
  }

  async function layout(): Promise<Layout> {
    const value = await evaluate<Layout>(`(() => {
      const controls = ["#find", "#viewport", "#theme"].map((selector) => {
        const el = document.querySelector(selector);
        const box = el ? el.getBoundingClientRect() : { width: 0, height: 0, left: 0, top: 0, right: 0, bottom: 0 };
        return {
          selector,
          hidden: !el || el.closest("[hidden]") !== null,
          width: box.width,
          height: box.height,
          left: box.left,
          top: box.top,
          right: box.right,
          bottom: box.bottom,
          text: el?.textContent ?? "",
          value: el instanceof HTMLInputElement ? el.value : "",
        };
      });
      return {
        overflow: document.documentElement.scrollWidth - innerWidth,
        width: innerWidth,
        height: innerHeight,
        controls,
      };
    })()`);
    assert(value, "layout read failed");
    return value;
  }

  await page.call("Page.navigate", { url: pageUrl });
  const initial = await waitFor(
    `${viewport.width}x${viewport.height} ready`,
    (state) => state.renderer === "gpui" && (state.cards ?? 0) >= 1 && (state.visible ?? 0) >= 1,
    90_000,
  );
  assert.deepEqual(
    [initial.width, initial.height],
    [viewport.width, viewport.height],
    "GPUI logical coordinates must match the CSS viewport before testing input",
  );
  const toolsDeadline = Date.now() + 20_000;
  let toolsHidden = true;
  while (toolsHidden) {
    assert.deepEqual([...problems], [], "tools");
    toolsHidden =
      (await evaluate<boolean>(`document.querySelector("#tools")?.hidden !== false`)) !== false;
    if (!toolsHidden) break;
    assert(Date.now() < toolsDeadline, "#tools stayed hidden");
    await pause(80);
  }
  const cards = initial.cards ?? 0;
  const opened = await layout();
  assertLayout(opened);
  const canvas = await evaluate<boolean>(
    `Boolean(document.querySelector("canvas")?.width && document.querySelector("canvas")?.height)`,
  );
  assert(canvas, "Missing GPUI canvas");
  const servedWasm = wasmResponses.filter(
    (item) => item.status === 200 && item.mime.includes("wasm"),
  );
  assert(
    servedWasm.length > 0,
    `application/wasm was not served with 200: ${JSON.stringify(wasmResponses)}`,
  );

  assert(
    initial.theme === "light" || initial.theme === "dark",
    `theme ${initial.theme ?? "missing"}`,
  );
  const themeFrom = initial.theme;
  const themeTo = themeFrom === "dark" ? "light" : "dark";
  await evaluate(`document.querySelector("#theme").click()`);
  const themed = await waitFor(
    "theme",
    (state) => state.theme === themeTo && (state.cards ?? 0) === cards && (state.visible ?? 0) >= 1,
    20_000,
  );
  assert.equal(await evaluate(`document.documentElement.dataset.theme ?? ""`), themeTo);
  assert.equal(
    (await layout()).controls.find((control) => control.selector === "#theme")?.text,
    themeTo === "dark" ? "Light" : "Dark",
  );
  await evaluate(`document.querySelector("#theme").click()`);
  await waitFor("theme restored", (state) => state.theme === themeFrom, 20_000);
  assert.equal(themed.theme, themeTo);

  const viewportFrom = roundedPair(initial.viewport);
  const viewportTo = toggledViewport(viewportFrom);
  await evaluate(`document.querySelector("#viewport").click()`);
  const resized = await waitFor(
    "viewport",
    (state) => {
      if (!Array.isArray(state.viewport)) return false;
      const next = roundedPair(state.viewport);
      return next[0] === viewportTo[0] && next[1] === viewportTo[1] && (state.cards ?? 0) === cards;
    },
    20_000,
  );
  const resizedLayout = await layout();
  assertLayout(resizedLayout);
  assert.equal(
    resizedLayout.controls.find((control) => control.selector === "#viewport")?.text,
    `${viewportTo[0]}×${viewportTo[1]}`,
  );
  await evaluate(`document.querySelector("#viewport").click()`);
  await waitFor(
    "viewport restored",
    (state) => {
      if (!Array.isArray(state.viewport)) return false;
      const next = roundedPair(state.viewport);
      return next[0] === viewportFrom[0] && next[1] === viewportFrom[1];
    },
    20_000,
  );
  assert.deepEqual(roundedPair(resized.viewport), viewportTo);

  await evaluate(`(() => {
    const search = document.querySelector("#find");
    if (!(search instanceof HTMLInputElement)) throw Error("Missing #find");
    search.focus();
    search.value = ${JSON.stringify(missQuery)};
    search.dispatchEvent(new InputEvent("input", { bubbles: true, data: ${JSON.stringify(missQuery)}, inputType: "insertText" }));
  })()`);
  const missed = await waitFor(
    "filter miss",
    (state) => state.filter === missQuery && state.visible === 0 && state.cards === cards,
    20_000,
  );
  assert.equal(
    (await layout()).controls.find((control) => control.selector === "#find")?.value,
    missQuery,
  );
  await evaluate(`(() => {
    const search = document.querySelector("#find");
    if (!(search instanceof HTMLInputElement)) throw Error("Missing #find");
    search.focus();
    search.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
  })()`);
  await waitFor(
    "filter cleared",
    (state) => (state.filter ?? "") === "" && state.visible === cards,
    20_000,
  );
  let matched: number | null = null;
  if (filterProbe) {
    await evaluate(`(() => {
      const search = document.querySelector("#find");
      if (!(search instanceof HTMLInputElement)) throw Error("Missing #find");
      search.focus();
      search.value = ${JSON.stringify(filterProbe)};
      search.dispatchEvent(new InputEvent("input", { bubbles: true, data: ${JSON.stringify(filterProbe)}, inputType: "insertText" }));
    })()`);
    const hit = await waitFor(
      "filter hit",
      (state) =>
        state.filter === filterProbe &&
        (state.visible ?? 0) >= 1 &&
        (state.visible ?? 0) <= cards &&
        state.cards === cards,
      20_000,
    );
    matched = hit.visible ?? null;
    await evaluate(`(() => {
      const search = document.querySelector("#find");
      search.focus();
      search.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true }));
    })()`);
    await waitFor(
      "filter restored",
      (state) => (state.filter ?? "") === "" && state.visible === cards,
      20_000,
    );
  }
  const x = Math.round(viewport.width / 2) - 5;
  const y = Math.round(viewport.height * 0.45) + 1;
  const before = await readState();
  assert(before.zoom && before.pan);
  const zoom = before.zoom;
  const spread = 77 / 47;
  if (viewport.mobile) {
    const touch = (type: string, radius?: number) =>
      page.call("Input.dispatchTouchEvent", {
        type,
        touchPoints: radius
          ? [
              { x: x - radius, y, id: 1 },
              { x: x + radius, y, id: 2 },
            ]
          : [],
      });
    await touch("touchStart", 47);
    await touch("touchMove", 77);
    const after = await waitFor("pinch out", (s) => Math.abs(s.zoom! / zoom - spread) < 0.01, 5000);
    for (const [i, anchor] of [x, y].entries()) {
      const expected: number = anchor + (before.pan[i]! - anchor) * spread;
      assert(
        Math.abs(after.pan![i]! - expected) < 2,
        `pinch midpoint drift on axis ${i}: expected ${expected}, got ${after.pan![i]} at DPR ${deviceScaleFactor(viewport)}`,
      );
    }
    await touch("touchMove", 47);
    await page.call("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [{ x: x - 47, y, id: 1 }],
    });
    await page.call("Input.dispatchTouchEvent", {
      type: "touchMove",
      touchPoints: [{ x: x + 85, y, id: 2 }],
    });
    await touch("touchEnd");
    await waitFor("pinch in", (s) => Math.abs(s.zoom! / zoom - 1) < 0.01, 5000);
    await touch("touchStart", 47);
    await touch("touchCancel");
    await pause(150);
    const final = await readState();
    assert.equal(final.selected, before.selected, "phantom tap");
    assert(Math.abs(final.zoom! / zoom - 1) < 0.01);
    assert(
      Math.hypot(final.pan![0] - before.pan[0], final.pan![1] - before.pan[1]) < 2,
      "release drift",
    );
    const finger = (type: string, top: number) =>
      page.call("Input.dispatchTouchEvent", { type, touchPoints: [{ x, y: top, id: 3 }] });
    await finger("touchStart", y);
    await finger("touchMove", y + 25);
    await finger("touchMove", y + 60);
    await waitFor("one-finger pan", (s) => s.pan![1] > final.pan![1] + 10, 5000);
    await touch("touchCancel");
  } else {
    const wheel = (deltaY: number) =>
      page.call("Input.dispatchMouseEvent", { type: "mouseWheel", x, y, deltaX: 0, deltaY });
    await wheel(-80);
    await waitFor("wheel zoom", (s) => s.zoom! > zoom, 5000);
    await wheel(80);
    await waitFor("wheel restore", (s) => Math.abs(s.zoom! / zoom - 1) < 0.01, 5000);
  }
  const settled = await layout();
  assertLayout(settled);
  if (!viewport.mobile) {
    await evaluate(`document.querySelector("textarea").focus()`);
    const press = async (key: string, code: string) => {
      const text = key.length === 1 ? key : "";
      await page.call("Input.dispatchKeyEvent", { type: "keyDown", key, code, text });
      await page.call("Input.dispatchKeyEvent", { type: "keyUp", key, code });
    };
    await press("ArrowRight", "ArrowRight");
    await waitFor("arrow selects a screen", (s) => Boolean(s.selection?.route), 5000);
    await press("3", "Digit3");
    await waitFor("comments tab", (s) => s.tab === "comments", 5000);
  }
  assert.deepEqual([...problems], []);
  return {
    width: viewport.width,
    height: viewport.height,
    ready: true,
    cards,
    visible: initial.visible,
    overflow: settled.overflow,
    consoleErrors: 0,
    pageErrors: 0,
    failedRequests: 0,
    wasm: servedWasm.map((item) => ({ status: item.status, mime: item.mime })),
    theme: { from: themeFrom, to: themeTo, restored: themeFrom },
    viewport: { from: viewportFrom, to: roundedPair(resized.viewport), restored: viewportFrom },
    filter: {
      query: missQuery,
      missed: missed.visible,
      restored: cards,
      probe: filterProbe,
      matched,
    },
  };
}

// GPUI paints with WebGPU or WebGL2. The shared viewer launcher disables the GPU,
// so this check starts Chromium with a graphics backend still available.
export async function withGpuiChromium<T>(
  viewport: Viewport,
  verify: (page: ChromiumPage) => Promise<T>,
): Promise<T> {
  const chromeBin = findChrome();
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-viewer-"));
  const chrome = spawn(
    chromeBin,
    [
      "--headless",
      ...(process.platform === "linux"
        ? ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
        : []),
      // The macOS headless shell otherwise starts without a usable graphics backend.
      ...(process.platform === "darwin" && path.basename(chromeBin) === "chrome-headless-shell"
        ? ["--use-angle=metal", "--ignore-gpu-blocklist", "--enable-gpu"]
        : []),
      "--no-sandbox",
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--no-startup-window",
      "--disable-dev-shm-usage",
      "--remote-debugging-port=0",
      `--window-size=${viewport.width},${viewport.height}`,
      // GPUI divides the physical canvas size by devicePixelRatio. CDP alone
      // can change that ratio without resizing the device-pixel content box.
      `--force-device-scale-factor=${deviceScaleFactor(viewport)}`,
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  try {
    const endpoint = await new Promise<URL>((resolve, reject) => {
      let stderr = "";
      const timer = setTimeout(
        () => reject(new Error(`timed out starting DevTools\n${stderr}`)),
        30_000,
      );
      chrome.once("error", (error) => {
        clearTimeout(timer);
        reject(error);
      });
      chrome.once("close", (code, signal) => {
        clearTimeout(timer);
        reject(new Error(`Chrome exited (${signal ?? code})`));
      });
      createInterface({ input: chrome.stderr }).on("line", (line) => {
        stderr = (stderr + line + "\n").slice(-4096);
        const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
        if (match) {
          clearTimeout(timer);
          resolve(new URL(match[1]));
        }
      });
    });
    const response = await fetch(`http://${endpoint.host}/json/new?about:blank`, {
      method: "PUT",
      signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) throw new Error(`Could not create Chrome page: ${response.status}`);
    const { webSocketDebuggerUrl } = (await response.json()) as { webSocketDebuggerUrl: string };
    const ws = new WebSocket(webSocketDebuggerUrl);
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Chrome page WebSocket timed out")), 10_000);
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
    let msgId = 1;
    const call = (method: string, params: Record<string, unknown> = {}) =>
      new Promise<Record<string, unknown>>((resolve, reject) => {
        const cur = msgId++;
        const onMsg = (event: MessageEvent) => {
          const msg = JSON.parse(String(event.data)) as {
            id?: number;
            result?: Record<string, unknown>;
            error?: { message?: string };
          };
          if (msg.id !== cur) return;
          ws.removeEventListener("message", onMsg);
          if (msg.error) reject(new Error(msg.error.message || method));
          else resolve(msg.result ?? {});
        };
        ws.addEventListener("message", onMsg);
        ws.send(JSON.stringify({ id: cur, method, params }));
      });
    await call("Page.enable");
    try {
      if (!chrome.pid) throw Error("Missing Chromium process");
      return await verify({ pid: chrome.pid, ws, call });
    } finally {
      ws.close();
    }
  } finally {
    chrome.kill("SIGTERM");
    chrome.stderr?.destroy();
    await pause(250);
    fs.rmSync(userDataDir, { recursive: true, force: true, maxRetries: 3 });
  }
}

export async function verifyGpuiViewer(pageUrl: string, html: string, filterProbe: string) {
  const wasm = await assertWasmServed(pageUrl, html);
  const viewports = [];
  for (const viewport of gpuiViewports) {
    viewports.push(
      await withGpuiChromium(viewport, (page) =>
        verifyViewport(page, pageUrl, viewport, filterProbe),
      ),
    );
  }
  return { viewer: "gpui" as const, wasm, viewports };
}

/** Open a map that has `cards` cards, or any number of them, and return a picture of its canvas. */
export async function openGpuiMap(
  pageUrl: string,
  viewport: Viewport,
  cards?: number,
): Promise<{ state: GpuiState; image: Buffer }> {
  return withGpuiChromium(viewport, async (page) => {
    const { problems } = await watchPage(page, pageUrl, viewport);
    const label = `${pageUrl} at ${viewport.width}x${viewport.height}`;
    await page.call("Page.navigate", { url: pageUrl });
    type Read = { state: GpuiState; tools: boolean; overflow: number; canvas: boolean };
    const deadline = Date.now() + 90_000;
    let seen: Read | undefined;
    for (;;) {
      assert(Date.now() < deadline, `${label} timed out: ${JSON.stringify(seen)?.slice(0, 800)}`);
      await pause(80);
      const reply = await page.call("Runtime.evaluate", {
        expression: `({
          state: JSON.parse(document.documentElement?.dataset?.duiGpui || "{}"),
          tools: (document.querySelector("#tools")?.getBoundingClientRect().height ?? 0) > 0,
          overflow: (document.documentElement?.scrollWidth ?? 0) - innerWidth,
          canvas: Boolean(document.querySelector("canvas")?.width),
        })`,
        returnByValue: true,
      });
      assert.deepEqual(problems, [], label);
      seen = (reply.result as { value?: Read }).value;
      assert(!seen?.state.error, `${label}: ${seen?.state.error}`);
      if (!seen?.state.ready || !seen.tools || !seen.canvas) continue;
      const count = seen.state.cards ?? 0;
      if (cards === undefined ? count < 1 : count !== cards) continue;
      if (count === 0 || (seen.state.visible ?? 0) >= 1) break;
    }
    assert.equal(seen.state.renderer, "gpui", label);
    assert(seen.overflow <= 0, `${label}: horizontal overflow`);
    await pause(300);
    const { data } = await page.call("Page.captureScreenshot", { format: "png" });
    const image = Buffer.from(String(data), "base64");
    if (seen.state.cards) assert(pngHasInk(image), `${label}: blank canvas`);
    assert.deepEqual(problems, [], label);
    return { state: seen.state, image };
  });
}
