// Map real source declarations, then operate each observed transition in the embedded viewer.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { inflateSync } from "node:zlib";
import { findChrome, withChromiumPage } from "./chromium-page.mts";
import { viewerViewports } from "./verify-viewer-themes.mts";

const binary = resolve(process.env.DUI_BIN ?? "target/debug/dui");
const root = mkdtempSync(join(tmpdir(), "dui-preview-map-"));
const project = join(root, "project");
mkdirSync(project);
const env = { ...process.env, HOME: root };
const map = (cwd = project) =>
  JSON.parse(execFileSync(binary, ["map", "."], { cwd, env, encoding: "utf8" }));
type Card = {
  id: string;
  nativeSource: { source: string; name: string };
  sourcePreview: { status: string; sourceSha256?: string };
};
const graph = (dir: string) =>
  JSON.parse(readFileSync(join(dir, "graph.json"), "utf8")) as { nodes: Card[] };
const entries = [
  { source: "ios/Settings.swift", entry: "Settings" },
  { source: "android/Settings.kt", entry: "Settings" },
  { source: "missing.swift", entry: "Missing" },
  { source: "unsupported.swift", entry: "Unavailable" },
];
const titles = ["Swift " + randomUUID(), "Compose <img src=x> " + randomUUID()];
try {
  for (const [i, folder] of ["ios", "android"].entries()) {
    mkdirSync(join(project, folder));
    const suffix = i === 0 ? "swift" : "kt";
    const code = readFileSync("fixtures/source-preview/Settings." + suffix, "utf8")
      .replace("package example", "")
      .replaceAll("Notifications", titles[i]!);
    writeFileSync(join(project, entries[i]!.source), code);
  }
  writeFileSync(
    join(project, entries[3]!.source),
    "import SwiftUI\nstruct Unavailable: View { var body: some View { NotAPreviewPrimitive() } }",
  );
  const configure = () =>
    writeFileSync(join(project, "dui.json"), JSON.stringify({ sourcePreviews: entries }));
  configure();
  const first = map();
  assert.deepEqual(first.coverage, {
    planned: 0,
    captured: 0,
    verified: 0,
    capturedRenderable: 0,
    attempted: 0,
    renderable: 0,
    unrenderable: 0,
  });
  const nodes = graph(first.output).nodes;
  assert.equal(nodes.length, entries.length);
  assert.equal(new Set(nodes.map((n) => n.id)).size, nodes.length);
  assert.deepEqual(
    nodes.map((n) => n.sourcePreview.status),
    ["ready", "ready", "missing", "unsupported"],
    JSON.stringify(
      nodes.map((n) => (n.sourcePreview.status === "ready" ? "ready" : n.sourcePreview)),
    ),
  );
  await withViewer(first.output, async (url) => {
    const image = await exerciseMap(url, nodes);
    writeFileSync(join(root, "frame.png"), image);
    const snapshot = JSON.parse(readFileSync(join(first.output, "snapshot.json"), "utf8"));
    const manifest = join(root, "recordings.json");
    const record = (id: string) =>
      writeFileSync(
        manifest,
        JSON.stringify({
          sourceSnapshot: snapshot.id,
          captures: [
            {
              screenId: id,
              runtime: "web",
              image: "frame.png",
              width: image.readUInt32BE(16),
              observedPath: "/settings",
            },
          ],
        }),
      );
    const attach = () =>
      JSON.parse(
        execFileSync(binary, ["map", "attach", first.output, manifest], {
          cwd: project,
          env,
          encoding: "utf8",
          stdio: ["ignore", "pipe", "pipe"],
        }),
      );
    record(randomUUID());
    assert.throws(attach);
    record(nodes[1]!.id);
    const attached = attach();
    assert.equal(attached.cells.length, 1);
    assert.equal(
      attached.cells[0].path,
      nodes[1]!.nativeSource.source + "#" + nodes[1]!.nativeSource.name,
    );
    assert.equal(attached.cells[0].status, "unverified");
    assert.equal(attached.coverage.verified, 0);
    const [run] = await (await fetch(url + "/archive/runs.json")).json();
    const get = async () =>
      (await (await fetch(url + "/archive/graph.json?run=" + run.key)).json()).nodes as Card[];
    const file = join(project, entries[0]!.source);
    const changed = readFileSync(file, "utf8").replaceAll("Settings", "Preferences");
    writeFileSync(file, changed);
    assert.equal((await get())[0]!.sourcePreview.status, "stale");
    const old = entries[0]!.source;
    entries[0] = { source: "ios/Preferences.swift", entry: "Preferences" };
    renameSync(join(project, old), join(project, entries[0].source));
    configure();
    const next = map();
    const after = graph(next.output).nodes;
    assert.notEqual(after[0]!.id, nodes[0]!.id);
    assert.equal(after[0]!.sourcePreview.status, "ready");
    assert.equal(after[1]!.id, nodes[1]!.id);
    assert.equal(after[1]!.sourcePreview.sourceSha256, nodes[1]!.sourcePreview.sourceSha256);
    await withViewer(next.output, async (newUrl) => {
      await exerciseMap(newUrl, after);
    });
    assert.equal((await get())[0]!.sourcePreview.status, "stale");
    assert.equal(graph(first.output).nodes[0]!.sourcePreview.status, "ready");
    // Identical declarations in another project must never resolve to the same card.
    const other = join(root, "other");
    mkdirSync(other);
    await withViewer(
      first.output,
      async (portableUrl) => {
        const saved = await (await fetch(portableUrl + "/archive/graph.json")).json();
        assert.deepEqual(
          saved.nodes.map((n: Card) => n.sourcePreview),
          nodes.map((n) => n.sourcePreview),
        );
      },
      other,
    );
    writeFileSync(join(other, "dui.json"), JSON.stringify({ sourcePreviews: [entries[2]] }));
    assert.notEqual(graph(map(other).output).nodes[0]!.id, nodes[2]!.id);
  });
  console.log(
    "Verified two same-name component cards, real switches in both viewports, stale and missing sources, unsupported calls, renamed entries, archive isolation and zero native coverage.",
  );
} finally {
  rmSync(root, { recursive: true, force: true });
}

async function withViewer(output: string, check: (url: string) => Promise<void>, cwd = project) {
  const proc = spawn(binary, ["open", "--no-open", output], {
    cwd,
    env,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const lines = createInterface({ input: proc.stdout });
  try {
    const [url] = (await once(lines, "line", { signal: AbortSignal.timeout(15000) })) as [string];
    await check(url);
  } finally {
    lines.close();
    const stopped = once(proc, "exit");
    proc.kill();
    await stopped;
  }
}

type ServedViewer = "gpui" | "canvas";

type GpuiState = {
  ready?: boolean;
  error?: string | null;
  renderer?: string;
  cards?: number;
  visible?: number;
  painted?: number;
};

type CdpParams = {
  type?: string;
  canceled?: boolean;
  errorText?: string;
  requestId?: string;
  request?: { url?: string };
  response?: { url?: string; status?: number };
  args?: { value?: unknown; description?: string }[];
  entry?: { level?: string; text?: string };
  exceptionDetails?: { text?: string; exception?: { description?: string } };
};

type GpuiPage = {
  call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
  evaluate: <T>(expression: string) => Promise<T>;
  errors: string[];
};

const legacyPreviewDom = ".react-flow__node, .mobile-deck-card";

async function servedViewer(url: string): Promise<ServedViewer> {
  const response = await fetch(url);
  assert.equal(response.status, 200, "GET /");
  assert.match(response.headers.get("content-type") ?? "", /^text\/html/);
  const html = await response.text();
  const gpui =
    html.includes("dui-render-gpui-web") ||
    html.includes('id="tools"') ||
    html.includes("id='tools'");
  const canvas = html.includes('<div id="root"></div>') || html.includes("<div id='root'></div>");
  if (gpui) {
    assert.equal(canvas, false, 'GPUI WebAssembly document also contains <div id="root"></div>');
    return "gpui";
  }
  assert.equal(canvas, true, 'legacy viewer document does not contain <div id="root"></div>');
  return "canvas";
}

function dataByte(colorType: number): number {
  if (colorType === 0) return 1;
  if (colorType === 2) return 3;
  if (colorType === 4) return 2;
  if (colorType === 6) return 4;
  return 0;
}

function reconstruct(filter: number, left: number, up: number, upLeft: number): number {
  if (filter === 1) return left;
  if (filter === 2) return up;
  if (filter === 3) return Math.floor((left + up) / 2);
  if (filter === 4) {
    const estimate = left + up - upLeft;
    const dl = Math.abs(estimate - left);
    const du = Math.abs(estimate - up);
    const dul = Math.abs(estimate - upLeft);
    if (dl <= du && dl <= dul) return left;
    if (du <= dul) return up;
    return upLeft;
  }
  return 0;
}

function pngHasInk(png: Buffer): boolean {
  if (png.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a") return false;
  let offset = 8;
  let width = 0;
  let height = 0;
  let colorType = 0;
  let interlace = 0;
  const idat: Buffer[] = [];
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.subarray(offset + 4, offset + 8).toString("ascii");
    const data = png.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      colorType = data[9] ?? 0;
      interlace = data[12] ?? 0;
    } else if (type === "IDAT") {
      idat.push(data);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  if (width < 2 || height < 2 || interlace !== 0 || dataByte(colorType) === 0) return false;
  const bpp = dataByte(colorType);
  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * bpp;
  let prev = Buffer.alloc(stride);
  let rowStart = 0;
  let first: string | undefined;
  const stepX = Math.max(1, Math.floor(width / 24));
  const stepY = Math.max(1, Math.floor(height / 24));
  for (let y = 0; y < height; y++) {
    const filter = raw[rowStart] ?? 0;
    const row = Buffer.from(raw.subarray(rowStart + 1, rowStart + 1 + stride));
    for (let i = 0; i < stride; i++) {
      const left = i >= bpp ? (row[i - bpp] ?? 0) : 0;
      const up = prev[i] ?? 0;
      const upLeft = i >= bpp ? (prev[i - bpp] ?? 0) : 0;
      const value = row[i] ?? 0;
      row[i] = (value + reconstruct(filter, left, up, upLeft)) & 255;
    }
    if (y % stepY === 0) {
      for (let x = 0; x < width; x += stepX) {
        const i = x * bpp;
        const key = `${row[i] ?? 0},${row[i + 1] ?? 0},${row[i + 2] ?? 0}`;
        if (first === undefined) first = key;
        else if (key !== first) return true;
      }
    }
    prev = row;
    rowStart += stride + 1;
  }
  return false;
}

// `withChromiumPage` passes `--disable-gpu`, which drops the WebGPU/WebGL2 context GPUI needs.
async function withGpuiPage<T>(
  viewport: { width: number; height: number; mobile: boolean },
  verify: (page: GpuiPage) => Promise<T>,
): Promise<T> {
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-preview-map-"));
  const chrome = spawn(
    findChrome(),
    [
      "--headless",
      ...(process.platform === "linux"
        ? ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
        : []),
      "--no-sandbox",
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--no-startup-window",
      "--disable-dev-shm-usage",
      "--remote-debugging-port=0",
      `--window-size=${viewport.width},${viewport.height}`,
      "--force-device-scale-factor=1",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  let ws: WebSocket | undefined;
  try {
    const stderr = chrome.stderr;
    if (!stderr) throw Error("Chrome stderr is unavailable");
    const endpoint = await new Promise<URL>((resolveUrl, rejectUrl) => {
      let stderrText = "";
      const timer = setTimeout(() => {
        rejectUrl(Error(`timed out starting DevTools\n${stderrText}`));
      }, 30_000);
      const fail = (error: Error) => {
        clearTimeout(timer);
        rejectUrl(error);
      };
      chrome.once("error", fail);
      chrome.once("close", (code, signal) => fail(Error(`Chrome exited (${signal ?? code})`)));
      createInterface({ input: stderr }).on("line", (line) => {
        stderrText = (stderrText + line + "\n").slice(-4096);
        const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
        if (!match?.[1]) return;
        clearTimeout(timer);
        chrome.removeAllListeners("close");
        resolveUrl(new URL(match[1]));
      });
    });
    const created = await fetch(`http://${endpoint.host}/json/new?about:blank`, {
      method: "PUT",
      signal: AbortSignal.timeout(10_000),
    });
    if (!created.ok) throw Error(`Could not create Chrome page: ${created.status}`);
    const { webSocketDebuggerUrl } = (await created.json()) as { webSocketDebuggerUrl: string };
    ws = new WebSocket(webSocketDebuggerUrl);
    const socket = ws;
    await new Promise<void>((resolveWs, rejectWs) => {
      const timer = setTimeout(() => rejectWs(Error("Chrome page WebSocket timed out")), 10_000);
      socket.addEventListener(
        "open",
        () => {
          clearTimeout(timer);
          resolveWs();
        },
        { once: true },
      );
      socket.addEventListener(
        "error",
        () => {
          clearTimeout(timer);
          rejectWs(Error("Chrome page WebSocket failed"));
        },
        { once: true },
      );
    });
    let msgId = 1;
    const call = (method: string, params: Record<string, unknown> = {}) =>
      new Promise<Record<string, unknown>>((resolveCall, rejectCall) => {
        const cur = msgId++;
        const onMsg = (ev: MessageEvent) => {
          const msg = JSON.parse(String(ev.data)) as {
            id?: number;
            result?: Record<string, unknown>;
            error?: { message?: string };
          };
          if (msg.id !== cur) return;
          socket.removeEventListener("message", onMsg);
          if (msg.error) rejectCall(Error(msg.error.message || method));
          else resolveCall(msg.result ?? {});
        };
        socket.addEventListener("message", onMsg);
        socket.send(JSON.stringify({ id: cur, method, params }));
      });
    const errors: string[] = [];
    const requestUrls = new Map<string, string>();
    socket.addEventListener("message", (event) => {
      const msg = JSON.parse(String(event.data)) as { method?: string; params?: CdpParams };
      const { method, params } = msg;
      if (!method || !params) return;
      if (method === "Network.requestWillBeSent" && params.requestId && params.request?.url) {
        requestUrls.set(params.requestId, params.request.url);
      }
      if (method === "Network.responseReceived" && params.response) {
        const reqUrl = params.response.url ?? "";
        const status = params.response.status ?? 0;
        if (status >= 400 && !reqUrl.includes("favicon.ico")) {
          errors.push(`HTTP ${status} ${reqUrl}`);
        }
      }
      if (method === "Network.loadingFailed" && !params.canceled) {
        const reqUrl = (params.requestId && requestUrls.get(params.requestId)) || "";
        const reason = params.errorText ?? "network loading failed";
        if (reason !== "net::ERR_ABORTED" && !reqUrl.includes("favicon.ico")) {
          errors.push(`network failed ${reason} ${reqUrl}`.trim());
        }
      }
      if (method === "Runtime.consoleAPICalled" && params.type === "error") {
        const text = (params.args ?? []).map((arg) => arg.value ?? arg.description ?? "").join(" ");
        if (!text.includes("favicon.ico")) errors.push(`console ${text}`);
      }
      if (method === "Log.entryAdded" && params.entry?.level === "error") {
        const text = params.entry.text ?? "";
        if (!text.includes("favicon.ico")) errors.push(`log ${text}`);
      }
      if (method === "Runtime.exceptionThrown") {
        const details = params.exceptionDetails;
        errors.push(`page ${details?.exception?.description ?? details?.text ?? "exception"}`);
      }
    });
    await call("Page.enable");
    await call("Network.enable");
    await call("Network.setCacheDisabled", { cacheDisabled: true });
    await call("Runtime.enable");
    await call("Log.enable");
    await call("Emulation.setDeviceMetricsOverride", {
      width: viewport.width,
      height: viewport.height,
      mobile: viewport.mobile,
      deviceScaleFactor: 1,
    });
    const evaluate = async <V,>(expression: string): Promise<V> => {
      try {
        const reply = (await call("Runtime.evaluate", {
          expression,
          returnByValue: true,
          awaitPromise: true,
          timeout: 15_000,
        })) as { result?: { value?: V }; exceptionDetails?: unknown };
        if (reply.exceptionDetails) throw Error(JSON.stringify(reply.exceptionDetails));
        return reply.result?.value as V;
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        if (/context|destroyed|navigat/i.test(message)) return undefined as V;
        throw error;
      }
    };
    return await verify({ call, evaluate, errors });
  } finally {
    ws?.close();
    chrome.kill("SIGTERM");
    chrome.stderr?.destroy();
    await new Promise((r) => setTimeout(r, 250));
    rmSync(userDataDir, { recursive: true, force: true, maxRetries: 3 });
  }
}

async function assertCanvasNotBlank(page: GpuiPage) {
  const box = await page.evaluate<{
    x: number;
    y: number;
    width: number;
    height: number;
    pixelWidth: number;
    pixelHeight: number;
  } | null>(`(() => {
    const canvas = document.querySelector("canvas");
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    return {
      x: rect.x,
      y: rect.y,
      width: rect.width,
      height: rect.height,
      pixelWidth: canvas.width,
      pixelHeight: canvas.height,
    };
  })()`);
  assert.ok(
    box && box.width >= 2 && box.height >= 2 && box.pixelWidth > 0 && box.pixelHeight > 0,
    `GPUI canvas is blank: ${JSON.stringify(box)}`,
  );
  await new Promise((r) => setTimeout(r, 300));
  const shot = (await page.call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
    clip: {
      x: Math.max(0, Math.floor(box.x)),
      y: Math.max(0, Math.floor(box.y)),
      width: Math.max(1, Math.floor(box.width)),
      height: Math.max(1, Math.floor(box.height)),
      scale: 1,
    },
  })) as { data?: string };
  assert.ok(shot.data, "GPUI canvas screenshot was empty");
  assert.ok(
    pngHasInk(Buffer.from(shot.data, "base64")),
    "GPUI canvas screenshot is a single color",
  );
}

async function exerciseMapOnGpui(url: string, nodes: Card[]): Promise<Buffer> {
  const runsRes = await fetch(new URL("/archive/runs.json", url));
  assert.equal(runsRes.status, 200, "GET /archive/runs.json");
  const runs = (await runsRes.json()) as { key: string }[];
  const runKey = runs[0]?.key;
  assert.ok(runKey, "Expected a run in /archive/runs.json");
  const graphRes = await fetch(
    new URL("/archive/graph.json?run=" + encodeURIComponent(runKey), url),
  );
  assert.equal(graphRes.status, 200, "GET /archive/graph.json");
  const servedGraph = (await graphRes.json()) as { nodes: Card[] };
  assert.deepEqual(
    servedGraph.nodes.map((node) => ({
      id: node.id,
      source: node.nativeSource.source,
      status: node.sourcePreview.status,
    })),
    nodes.map((node) => ({
      id: node.id,
      source: node.nativeSource.source,
      status: node.sourcePreview.status,
    })),
    "Served graph.json preserves sourcePreview.status and nativeSource.source",
  );

  let screenshot: Buffer | undefined;
  for (const { width, height, mobile } of viewerViewports) {
    const label = `${width}x${height}${mobile ? " mobile" : " desktop"}`;
    screenshot = await withGpuiPage({ width, height, mobile }, async (page) => {
      await page.call("Page.navigate", { url: new URL("/?uiLang=en", url).href });
      const deadline = Date.now() + 90_000;
      let state: GpuiState = {};
      while (Date.now() < deadline) {
        assert.deepEqual(page.errors, [], `${label}: GPUI viewer errors`);
        state =
          (await page.evaluate<GpuiState>(
            'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
          )) ?? {};
        assert.ok(!state.error, `${label}: ${state.error}`);
        if (
          state.ready === true &&
          state.renderer === "gpui" &&
          state.cards === nodes.length &&
          (state.visible ?? 0) >= 1
        ) {
          break;
        }
        await new Promise((r) => setTimeout(r, 80));
      }
      assert.equal(
        state.ready,
        true,
        `${label}: GPUI viewer did not reach ready: ${JSON.stringify(state)}`,
      );
      assert.equal(
        state.renderer,
        "gpui",
        `${label}: expected GPUI renderer: ${JSON.stringify(state)}`,
      );
      assert.equal(state.cards, nodes.length, `${label}: unexpected GPUI card count`);
      assert.ok((state.visible ?? 0) >= 1, `${label}: expected visible >= 1`);

      const toolsDeadline = Date.now() + 20_000;
      let toolsVisible = false;
      while (Date.now() < toolsDeadline) {
        assert.deepEqual(page.errors, [], `${label}: #tools`);
        toolsVisible =
          (await page.evaluate<boolean>(
            `(() => {
              const tools = document.querySelector("#tools");
              if (!tools || tools.hidden) return false;
              const box = tools.getBoundingClientRect();
              return box.width > 0 && box.height > 0;
            })()`,
          )) === true;
        if (toolsVisible) break;
        await new Promise((r) => setTimeout(r, 80));
      }
      assert.equal(toolsVisible, true, `${label}: #tools stayed hidden`);

      assert.equal(
        await page.evaluate<number>(
          `document.querySelectorAll(${JSON.stringify(legacyPreviewDom)}).length`,
        ),
        0,
        `${label}: GPUI WebAssembly viewer must not expose legacy React/Canvas DOM`,
      );
      assert.equal(
        await page.evaluate<boolean>("document.documentElement.scrollWidth <= innerWidth"),
        true,
        `${label}: horizontal overflow`,
      );
      await assertCanvasNotBlank(page);
      assert.deepEqual(page.errors, [], `${label}: GPUI viewer console/page/HTTP errors`);
      const { data } = await page.call("Page.captureScreenshot", { format: "png" });
      assert.ok(data, `${label}: GPUI screenshot was empty`);
      return Buffer.from(String(data), "base64");
    });
  }
  assert.ok(screenshot, "Expected at least one viewport screenshot");
  return screenshot;
}

async function exerciseMap(url: string, nodes: Card[]) {
  if ((await servedViewer(url)) === "gpui") {
    return await exerciseMapOnGpui(url, nodes);
  }
  return await withChromiumPage(async ({ call }) => {
    for (const { width, height, mobile } of viewerViewports) {
      await call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile,
      });
      for (const [i, node] of nodes.entries()) {
        await call("Page.navigate", { url: url + "/?uiLang=en" });
        const result = await call("Runtime.evaluate", {
          expression: `(${exerciseCard.toString()})(${JSON.stringify({ mobile, id: node.id, title: titles[i], source: node.nativeSource.source, status: node.sourcePreview.status })})`,
          awaitPromise: true,
          returnByValue: true,
        });
        assert.ok(!result.exceptionDetails, JSON.stringify(result.exceptionDetails));
      }
    }
    const { data } = await call("Page.captureScreenshot", { format: "png" });
    return Buffer.from(String(data), "base64");
  });
}

async function exerciseCard({
  mobile,
  id,
  title,
  source,
  status,
}: {
  mobile: boolean;
  id: string;
  title?: string;
  source: string;
  status: string;
}) {
  async function until<T>(read: () => T | false | null | undefined): Promise<T> {
    const end = performance.now() + 20000;
    while (performance.now() < end) {
      const v = read();
      if (v) return v;
      await new Promise((resolve) => setTimeout(resolve, 40));
    }
    throw Error("Missing preview UI for " + source + ": " + document.body.innerText.slice(-500));
  }
  const card = await until(() =>
    Array.from(
      document.querySelectorAll<HTMLElement>(mobile ? ".mobile-deck-card" : ".react-flow__node"),
    ).find((el) => (el.dataset.screenId || el.dataset.id) === id),
  );
  // A portable preview is not a native screen; the card must not draw it.
  if (card.querySelector(".preview-switch, input") || card.textContent?.includes(title + " off"))
    throw Error("Card drew a portable preview for " + source);
  (mobile ? card.querySelector("button")! : card).click();
  const panel = await until(() => document.querySelector(".source-preview-panel"));
  if (!document.querySelector(".inspector")?.textContent?.includes(source))
    throw Error("Wrong source");
  if (status === "ready") {
    const controls = () => Array.from(panel.querySelectorAll<HTMLInputElement>('[role="switch"]'));
    if (!panel.querySelector(".source-preview-note")?.textContent)
      throw Error("Missing not-native disclaimer");
    if (controls().length !== 2 || !panel.textContent?.includes(title + " off"))
      throw Error("Wrong initial component");
    controls()[0]!.click();
    await until(() => panel.textContent?.includes(title + " on"));
    if (!controls()[0]!.checked || !controls()[1]!.checked) throw Error("Wrong switch state");
    controls()[1]!.click();
    await until(() => !controls()[1]?.checked);
    if (!controls()[0]!.checked) throw Error("Switches were coupled");
    if (panel.querySelector("img,iframe,script,a"))
      throw Error("Archive content created active markup");
  } else if (panel.querySelector("input") || !panel.querySelector("p code")?.textContent)
    throw Error("Missing per-card failure");
  if (document.documentElement.scrollWidth > innerWidth) throw Error("Horizontal overflow");
  return true;
}
