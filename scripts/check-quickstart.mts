// Execute the README examples against the default install and the PR binary in separate archives.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { inflateSync } from "node:zlib";
import { findChrome, withChromiumPage } from "./chromium-page.mts";

function recipe(file: string) {
  const markdown = readFileSync(file, "utf8");
  function block(name: string, language: string) {
    const marker = "<!-- quickstart:" + name + " -->\n```" + language + "\n";
    const parts = markdown.split(marker);
    assert.equal(parts.length, 2, file + ": missing or duplicate " + name);
    const end = parts[1]!.indexOf("\n```");
    assert.ok(end > 0, file + ": unterminated " + name);
    return parts[1]!.slice(0, end);
  }
  function commands(name: string) {
    return block(name, "sh")
      .split("\n")
      .map((line) => {
        const [program, ...args] = line.trim().split(/\s+/);
        assert.equal(program, "dui", file + ": expected a dui command");
        return args;
      });
  }
  return {
    manifest: JSON.parse(block("manifest", "json")),
    first: commands("first-run"),
    built: commands("static"),
  };
}

const guide = recipe("README.md");
for (const file of ["README.ko.md", "README.zh-CN.md"]) {
  assert.deepEqual(recipe(file), guide, file + ": translated steps differ");
}
assert.equal(guide.first.length, 3, "expected version, capture and viewer steps");
assert.equal(guide.built.length, 1, "expected a static capture step");

interface Cell {
  image?: string;
  status: string;
  width: number;
  observation?: { renderTree?: unknown[] };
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
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-quickstart-"));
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
    await delay(250);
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
  await delay(300);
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

async function verifyQuickstartOnGpui(
  url: string,
  query: string,
  archive: string,
  images: Set<string>,
) {
  assert.ok(images.size > 0, "expected at least one captured PNG");
  for (const name of images) {
    const response = await fetch(new URL("/archive/" + encodeURIComponent(name) + query, url));
    assert.equal(response.status, 200, `GET /archive/${name}${query}`);
    const bytes = Buffer.from(await response.arrayBuffer());
    assert.ok(bytes.equals(readFileSync(join(archive, name))), "served image differs from capture");
    assert.ok(bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])));
  }

  await withGpuiPage({ width: 1440, height: 920, mobile: false }, async (page) => {
    await page.call("Page.navigate", { url });
    const deadline = Date.now() + 90_000;
    let state: GpuiState = {};
    while (Date.now() < deadline) {
      assert.deepEqual(page.errors, [], "GPUI viewer errors");
      state =
        (await page.evaluate<GpuiState>(
          'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
        )) ?? {};
      assert.ok(!state.error, String(state.error));
      if (
        state.ready === true &&
        state.renderer === "gpui" &&
        (state.cards ?? 0) >= 1 &&
        (state.visible ?? 0) >= 1
      ) {
        break;
      }
      await delay(80);
    }
    assert.equal(state.ready, true, `GPUI viewer did not reach ready: ${JSON.stringify(state)}`);
    assert.equal(state.renderer, "gpui", `expected GPUI renderer: ${JSON.stringify(state)}`);
    assert.ok((state.cards ?? 0) >= 1, `expected cards >= 1: ${JSON.stringify(state)}`);
    assert.ok((state.visible ?? 0) >= 1, `expected visible >= 1: ${JSON.stringify(state)}`);

    const toolsDeadline = Date.now() + 20_000;
    let toolsVisible = false;
    while (Date.now() < toolsDeadline) {
      assert.deepEqual(page.errors, [], "GPUI viewer #tools errors");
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
      await delay(80);
    }
    assert.equal(toolsVisible, true, "#tools stayed hidden");
    assert.equal(
      await page.evaluate<boolean>("document.documentElement.scrollWidth <= innerWidth"),
      true,
      "horizontal overflow",
    );
    await assertCanvasNotBlank(page);
    assert.deepEqual(page.errors, [], "GPUI viewer console/page/HTTP errors");
  });
}

async function verifyViewer(url: string, archive: string, images: Set<string>) {
  const runs = (await (await fetch(new URL("/archive/runs.json", url))).json()) as {
    key: string;
  }[];
  assert.equal(runs.length, 1, "expected just this capture in the isolated home");
  const query = "?run=" + encodeURIComponent(runs[0]!.key);
  const graph = (await (await fetch(new URL("/archive/graph.json" + query, url))).json()) as {
    cells: Cell[];
  };
  assert.deepEqual(new Set(graph.cells.flatMap((c) => (c.image ? [c.image] : []))), images);
  if ((await servedViewer(url)) === "gpui") {
    await verifyQuickstartOnGpui(url, query, archive, images);
    return;
  }
  await withChromiumPage(async ({ call }) => {
    await call("Page.navigate", { url });
    const deadline = Date.now() + 20000;
    while (Date.now() < deadline) {
      const { result } = await call("Runtime.evaluate", {
        expression: `Array.from(document.images).filter(img => {
          const r = img.getBoundingClientRect();
          return img.complete && img.naturalWidth && r.width && r.height &&
            r.right > 0 && r.bottom > 0 && r.left < innerWidth && r.top < innerHeight;
        }).map(img => img.currentSrc)`,
        returnByValue: true,
      });
      for (const src of (result as { value?: string[] })?.value ?? []) {
        const parsed = new URL(src);
        const name = decodeURIComponent(basename(parsed.pathname));
        if (parsed.origin !== new URL(url).origin || !images.has(name)) continue;
        const response = await fetch(src);
        assert.equal(response.status, 200);
        const bytes = Buffer.from(await response.arrayBuffer());
        assert.ok(
          bytes.equals(readFileSync(join(archive, name))),
          "displayed image differs from capture",
        );
        assert.ok(bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10])));
        return;
      }
      await delay(100);
    }
    assert.fail("a captured PNG did not become visible in the viewer");
  });
}

const [installed, development] = process.argv.slice(2);
assert.ok(installed && development, "Pass the default-installed and development dui executables");
const stableRef = execFileSync("sh", ["scripts/install", "--print-ref"], {
  encoding: "utf8",
}).trim();
const root = mkdtempSync(join(tmpdir(), "dui-guide-"));
const app = join(root, "app");
try {
  cpSync("fixtures/toggle", app, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(resolve("fixtures/toggle/node_modules"), join(app, "node_modules"), "dir");
  writeFileSync(join(app, "dui.json"), JSON.stringify(guide.manifest));
  execFileSync(join(app, "node_modules/.bin/vite"), ["build"], { cwd: app, stdio: "inherit" });
  const deployment = join(root, "static-site");
  mkdirSync(deployment);
  cpSync(join(app, "dist"), join(deployment, "dist"), { recursive: true });
  cpSync(join(app, "dui.json"), join(deployment, "dui.json"));
  for (const [name, executable, cwd, capture] of [
    ["installed", installed, app, guide.first[1]!],
    ["development", development, app, guide.first[1]!],
    ["development-static", development, deployment, guide.built[0]!],
  ] as const) {
    const binary = resolve(executable);
    const home = join(root, name);
    mkdirSync(home);
    let options = { cwd, env: { ...process.env, HOME: home } };
    function run(args: string[]) {
      return JSON.parse(
        execFileSync(binary, args, {
          ...options,
          encoding: "utf8",
          timeout: 120000,
          maxBuffer: 32 * 1024 * 1024,
        }),
      );
    }
    const version = run(guide.first[0]!);
    assert.equal(version.name, "dui");
    assert.equal(typeof version.version, "string");
    if (name === "installed") assert.equal(version.tag, stableRef === "main" ? null : stableRef);
    else if (version.tag === null) {
      const head = execFileSync("git", ["rev-parse", "--short=12", "HEAD"], {
        encoding: "utf8",
      }).trim();
      assert.ok(
        version.version.endsWith("-dev+" + head),
        "development binary must match the checkout",
      );
    } else {
      const tags = execFileSync("git", ["tag", "--points-at", "HEAD"], { encoding: "utf8" })
        .trim()
        .split("\n");
      assert.ok(tags.includes(version.tag), "release binary must match the checkout");
    }
    let report = run(capture) as { output: string; cells: Cell[] };
    // Since v0.2.0 every build, the default release included, plans cells without capturing
    // them: the default path never starts a browser (AGENTS.md, Never;
    // docs/en/web-viewer.md#shared-screen-maps). The viewer is then checked on a captured map.
    assert.ok(
      report.cells.length && report.cells.every((c) => c.status === "unverified" && !c.image),
      `${name}: dui map must not capture on the default path`,
    );
    assert.ok(
      report.cells.every((c) => (c as { reason?: string }).reason === "not-rendered"),
      "a map without capture plans its cells",
    );
    // A home of its own, so the viewer lists just the captured run.
    const captured = home + "-captured";
    mkdirSync(captured);
    options = { cwd, env: { ...process.env, HOME: captured } };
    report = run([...capture, "--capture"]) as { output: string; cells: Cell[] };
    assert.ok(
      report.cells.length &&
        report.cells.every(
          (c) => c.status === "verified" && c.image && c.observation?.renderTree?.length,
        ),
      "expected verified captures with render evidence",
    );
    const viewer = spawn(binary, guide.first[2]!, {
      ...options,
      stdio: ["ignore", "pipe", "inherit"],
    });
    const lines = createInterface({ input: viewer.stdout });
    try {
      const [url] = await once(lines, "line", { signal: AbortSignal.timeout(15000) });
      assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/?$/);
      await verifyViewer(url, report.output, new Set(report.cells.map((c) => c.image!)));
    } finally {
      const stopped =
        viewer.exitCode === null && viewer.signalCode === null ? once(viewer, "exit") : undefined;
      lines.close();
      viewer.kill();
      await stopped;
    }
    console.log(
      name,
      version.version,
      report.cells.length,
      "verified cells; displayed captured PNG",
    );
  }
} finally {
  rmSync(root, { recursive: true, force: true });
}
