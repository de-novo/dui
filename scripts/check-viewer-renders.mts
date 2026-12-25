// Verify the GPUI WebAssembly viewer served by `dui open --no-open` renders a 24-page
// map with dialogs and a page of deeply nested elements, and paints non-blank canvas frames
// without errors.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { inflateSync } from "node:zlib";
import { findChrome } from "./chromium-page.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-viewer-renders-"));
const home = join(stage, "home");

type GpuiProbe = {
  ready?: boolean;
  error?: string | null;
  cards?: number;
  visible?: number;
  painted?: number;
};

type CdpReply = {
  result?: { value?: unknown };
  exceptionDetails?: { text?: string; exception?: { description?: string } };
  data?: string;
};

type GpuiPage = {
  call: (method: string, params?: Record<string, unknown>) => Promise<CdpReply>;
  errors: string[];
  requests: string[];
};

function gpuiWebDir(): string | undefined {
  const explicit = process.env.DUI_GPUI_WEB_DIR?.trim();
  if (explicit) return gpuiBundle(resolve(explicit));
  const bundled = join(root, "adapters/render-gpui/target/web");
  if (existsSync(join(bundled, "index.html"))) return gpuiBundle(bundled);
  return undefined;
}

function gpuiBundle(dir: string): string {
  if (!existsSync(join(dir, "index.html"))) {
    throw new Error(`GPUI web bundle has no index.html: ${dir}`);
  }
  if (!readdirSync(dir).some((name) => name.endsWith(".wasm"))) {
    throw new Error(`GPUI web bundle has no WebAssembly module: ${dir}`);
  }
  return dir;
}

function waitForServerUrl(child: ReturnType<typeof spawn>): Promise<string> {
  return new Promise((resolveUrl, rejectUrl) => {
    let buf = "";
    let settled = false;
    const finish = (fn: () => void) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      child.stdout?.off("data", take);
      child.stderr?.off("data", take);
      child.off("exit", onExit);
      fn();
    };
    const timer = setTimeout(() => {
      finish(() => rejectUrl(new Error(`timed out waiting for dui open URL: ${buf}`)));
    }, 30_000);
    const take = (chunk: Buffer | string) => {
      buf += chunk.toString();
      const match = buf.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match?.[0]) finish(() => resolveUrl(match[0]));
    };
    const onExit = (code: number | null) => {
      finish(() => rejectUrl(new Error(`dui open exited early (${code}): ${buf}`)));
    };
    child.stdout?.on("data", take);
    child.stderr?.on("data", take);
    child.on("exit", onExit);
  });
}

async function withGpuiChrome<T>(origin: string, run: (page: GpuiPage) => Promise<T>): Promise<T> {
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-check-"));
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
      "--window-size=1440,920",
      "--force-device-scale-factor=1",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  try {
    const endpoint = await new Promise<URL>((resolveUrl, rejectUrl) => {
      let stderr = "";
      let settled = false;
      const finish = (fn: () => void) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        fn();
      };
      const timer = setTimeout(() => {
        finish(() => rejectUrl(new Error(`timed out starting DevTools\n${stderr}`)));
      }, 30_000);
      chrome.once("error", (error) => finish(() => rejectUrl(error)));
      chrome.once("close", (code, signal) => {
        finish(() => rejectUrl(new Error(`Chrome exited (${signal ?? code})\n${stderr}`)));
      });
      chrome.stderr?.on("data", (chunk: Buffer | string) => {
        stderr = (stderr + chunk.toString()).slice(-4096);
        const match = stderr.match(/DevTools listening on (ws:\/\/\S+)/);
        if (match?.[1]) finish(() => resolveUrl(new URL(match[1])));
      });
    });
    const created = await fetch(`http://${endpoint.host}/json/new?about:blank`, {
      method: "PUT",
      signal: AbortSignal.timeout(10_000),
    });
    if (!created.ok) throw new Error(`Could not create Chrome page: ${created.status}`);
    const { webSocketDebuggerUrl } = (await created.json()) as { webSocketDebuggerUrl: string };
    const ws = new WebSocket(webSocketDebuggerUrl);
    await new Promise<void>((resolveOpen, rejectOpen) => {
      const timer = setTimeout(
        () => rejectOpen(new Error("Chrome page WebSocket timed out")),
        10_000,
      );
      ws.addEventListener(
        "open",
        () => {
          clearTimeout(timer);
          resolveOpen();
        },
        { once: true },
      );
      ws.addEventListener(
        "error",
        () => {
          clearTimeout(timer);
          rejectOpen(new Error("Chrome page WebSocket failed"));
        },
        { once: true },
      );
    });
    let msgId = 1;
    const call = (method: string, params: Record<string, unknown> = {}) =>
      new Promise<CdpReply>((resolveCall, rejectCall) => {
        const cur = msgId++;
        const onMsg = (ev: MessageEvent) => {
          const msg = JSON.parse(String(ev.data)) as {
            id?: number;
            result?: CdpReply;
            error?: { message?: string };
          };
          if (msg.id !== cur) return;
          ws.removeEventListener("message", onMsg);
          if (msg.error) rejectCall(new Error(msg.error.message || method));
          else resolveCall(msg.result ?? {});
        };
        ws.addEventListener("message", onMsg);
        ws.send(JSON.stringify({ id: cur, method, params }));
      });
    const errors: string[] = [];
    const requests: string[] = [];
    const requestUrls = new Map<string, string>();
    let record = false;
    ws.addEventListener("message", (ev) => {
      if (!record) return;
      let msg: {
        method?: string;
        params?: {
          requestId?: string;
          canceled?: boolean;
          errorText?: string;
          type?: string;
          request?: { url?: string };
          response?: { status?: number; url?: string };
          exceptionDetails?: { text?: string; exception?: { description?: string } };
          entry?: { level?: string; text?: string };
          args?: { value?: unknown; description?: string }[];
        };
      };
      try {
        msg = JSON.parse(String(ev.data)) as typeof msg;
      } catch {
        return;
      }
      const params = msg.params;
      if (msg.method === "Network.requestWillBeSent" && params?.requestId && params.request?.url) {
        requestUrls.set(params.requestId, params.request.url);
        if (params.request.url.startsWith(origin)) {
          const parsed = new URL(params.request.url);
          requests.push(parsed.pathname + parsed.search);
        }
      } else if (msg.method === "Network.responseReceived") {
        const status = params?.response?.status ?? 0;
        const responseUrl = params?.response?.url ?? "";
        if (status >= 400 && responseUrl.startsWith(origin)) {
          errors.push(`HTTP ${status} ${responseUrl}`);
        }
      } else if (msg.method === "Network.loadingFailed" && !params?.canceled) {
        const failed = requestUrls.get(params?.requestId ?? "") ?? "";
        if (failed.startsWith(origin)) errors.push(params?.errorText ?? `network failed ${failed}`);
      } else if (msg.method === "Runtime.consoleAPICalled" && params?.type === "error") {
        const text = (params.args ?? [])
          .map((arg) => (typeof arg.value === "string" ? arg.value : (arg.description ?? "")))
          .filter((part) => part.length > 0)
          .join(" ");
        errors.push(text || "console error");
      } else if (msg.method === "Runtime.exceptionThrown") {
        errors.push(
          params?.exceptionDetails?.exception?.description ??
            params?.exceptionDetails?.text ??
            "Uncaught exception",
        );
      } else if (msg.method === "Log.entryAdded" && params?.entry?.level === "error") {
        errors.push(params.entry.text ?? "log error");
      }
    });
    try {
      await call("Page.enable");
      await call("Network.enable");
      await call("Runtime.enable");
      await call("Log.enable");
      await call("Emulation.setDeviceMetricsOverride", {
        width: 1440,
        height: 920,
        deviceScaleFactor: 1,
        mobile: false,
      });
      record = true;
      return await run({ call, errors, requests });
    } finally {
      ws.close();
    }
  } finally {
    chrome.kill("SIGTERM");
    chrome.stderr?.destroy();
    await new Promise((r) => setTimeout(r, 200));
    try {
      rmSync(userDataDir, { recursive: true, force: true });
    } catch {
      // The profile directory can still be busy while Chrome exits.
    }
  }
}

async function gpuiValue<T>(call: GpuiPage["call"], expression: string): Promise<T> {
  const reply = await call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (reply.exceptionDetails) {
    throw new Error(
      reply.exceptionDetails.exception?.description ??
        reply.exceptionDetails.text ??
        "evaluate failed",
    );
  }
  return reply.result?.value as T;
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

async function assertCanvasNotBlank(page: GpuiPage) {
  const box = await gpuiValue<{ x: number; y: number; width: number; height: number } | null>(
    page.call,
    `(() => {
      const canvas = document.querySelector("canvas");
      if (!canvas) return null;
      const rect = canvas.getBoundingClientRect();
      return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    })()`,
  );
  assert.ok(box && box.width >= 2 && box.height >= 2, `canvas is blank: ${JSON.stringify(box)}`);
  await new Promise((r) => setTimeout(r, 300));
  const shot = await page.call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
    clip: {
      x: Math.max(0, Math.floor(box.x)),
      y: Math.max(0, Math.floor(box.y)),
      width: Math.max(1, Math.floor(box.width)),
      height: Math.max(1, Math.floor(box.height)),
      scale: 1,
    },
  });
  assert.ok(shot.data, "canvas screenshot was empty");
  assert.ok(
    pngHasInk(Buffer.from(shot.data, "base64")),
    "GPUI canvas screenshot is a single color",
  );
}

async function verifyRendersOnGpui(webDir: string | undefined, output: string) {
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    HOME: home,
    DUI_VIEWER: "gpui",
    NO_COLOR: "1",
  };
  if (webDir) env.DUI_GPUI_WEB_DIR = webDir;
  else delete env.DUI_GPUI_WEB_DIR;
  const server = spawn(binary, ["open", "--no-open", "--viewer", "gpui", output], {
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  try {
    const url = await waitForServerUrl(server);
    const { state } = await withGpuiChrome(new URL(url).origin, async (page) => {
      await page.call("Page.navigate", { url });
      const deadline = Date.now() + 60_000;
      let probe: GpuiProbe = {};
      while (Date.now() < deadline) {
        await new Promise((r) => setTimeout(r, 100));
        assert.deepEqual(page.errors, [], page.errors.join("\n"));
        probe = await gpuiValue<GpuiProbe>(
          page.call,
          'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
        );
        if (typeof probe.error === "string" && probe.error.length > 0) throw new Error(probe.error);
        if (probe.ready === true && (probe.cards ?? 0) >= 1 && (probe.visible ?? 0) >= 1) {
          await assertCanvasNotBlank(page);
          assert.deepEqual(page.errors, [], page.errors.join("\n"));
          return { state: probe };
        }
      }
      throw new Error(`GPUI viewer timed out: ${JSON.stringify(probe).slice(0, 800)}`);
    });
    assert.equal(state.ready, true);
    assert.ok((state.cards ?? 0) >= 1, JSON.stringify(state));
    assert.ok((state.visible ?? 0) >= 1, JSON.stringify(state));
    console.log(
      JSON.stringify({
        ok: true,
        viewer: "gpui",
        cards: state.cards,
        visible: state.visible,
        painted: state.painted,
      }),
    );
  } finally {
    server.kill("SIGTERM");
  }
}

function outputOf(run: { stdout: string; stderr: string }): string {
  const mapped = JSON.parse(run.stdout) as { output?: string };
  assert.ok(mapped.output, `dui map produced a run: ${run.stderr}`);
  return mapped.output;
}

const site = join(stage, "site");
mkdirSync(site);
const pages = Array.from({ length: 24 }, (_, i) => i);
for (const i of pages) {
  writeFileSync(
    join(site, i === 0 ? "index.html" : `p${i}.html`),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Page ${i}</title></head><body>
<header><button type="button" aria-haspopup="dialog" onclick="profile.showModal()">Profile</button></header>
<nav>${pages.map((p) => `<a href="/p${p}.html">Page ${p}</a>`).join(" ")}</nav>
<main><h1>Page ${i}</h1><button type="button" aria-haspopup="dialog" onclick="create.showModal()">Create item ${i}</button></main>
<dialog id="profile" aria-label="Profile" style="width:420px;height:220px"><h2>Profile</h2></dialog>
<dialog id="create" aria-label="Create item ${i}" style="width:420px;height:220px"><h2>Create item ${i}</h2></dialog>
</body></html>`,
  );
}
try {
  // Exit 5 is fine here: the map only needs to exist.
  const run = spawnSync(binary, ["map", site, "--build-dir", site, "--capture"], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  assert.ok(run.status === 0 || run.status === 5, run.stderr);
  await verifyRendersOnGpui(gpuiWebDir(), outputOf(run));

  // Real pages nest this deep, and the viewer lays them out with one call inside another.
  const depth = 50;
  const deep = join(stage, "deep");
  mkdirSync(deep);
  writeFileSync(
    join(deep, "index.html"),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Deep</title></head><body>
${'<div style="display:flex">'.repeat(depth)}deep${"</div>".repeat(depth)}</body></html>`,
  );
  const nested = spawnSync(binary, ["map", deep], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  await verifyRendersOnGpui(gpuiWebDir(), outputOf(nested));
} finally {
  rmSync(stage, { recursive: true, force: true });
}
