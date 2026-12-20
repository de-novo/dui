import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { decodeOverview } from "../apps/canvas/src/data/overview.ts";
import { withChromiumPage } from "./chromium-page.mts";
import { startDuiOpen } from "./dui-open.mts";
import { viewerViewports } from "./verify-viewer-themes.mts";

export async function verifyNativeMapViewer(archiveDir: string) {
  const { screens, screenDiscovery } = decodeOverview(
    JSON.parse(readFileSync(join(archiveDir, "graph.json"), "utf8")),
  );
  assert(screenDiscovery, "Expected source discovery metadata");
  const binary = process.env.DUI_BIN || resolve(import.meta.dirname, "../target/debug/dui");
  const viewer = await startDuiOpen(binary, resolve(archiveDir));
  try {
    const url = viewer.url;
    if ((await servedViewer(url)) === "gpui") {
      await verifyNativeMapOnGpui(url, screens.length, screenDiscovery.limitations);
      return;
    }
    await withChromiumPage(async ({ call }) => {
      async function evaluate(expression: string) {
        const { result, exceptionDetails } = await call("Runtime.evaluate", {
          expression,
          returnByValue: true,
          awaitPromise: true,
          timeout: 15_000,
        });
        assert(!exceptionDetails, JSON.stringify(exceptionDetails));
        return (result as { value: unknown }).value;
      }
      async function waitFor(selector: string, context = "") {
        for (let attempt = 0; attempt < 150; attempt++) {
          if (await evaluate(`Boolean(document.querySelector(${JSON.stringify(selector)}))`))
            return;
          await new Promise((resolve) => setTimeout(resolve, 100));
        }
        throw new Error(`Timed out waiting for ${selector}${context}`);
      }
      for (const { width, height, mobile } of viewerViewports) {
        await call("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          mobile,
          deviceScaleFactor: 1,
        });
        await call("Page.navigate", { url: url + "/?uiLang=en" });
        if (screens.length === 0) {
          await waitFor(".native-empty h2");
          assert.equal(
            await evaluate("document.querySelector('.native-empty h2').textContent"),
            "No screen declarations found",
          );
          assert.deepEqual(
            await evaluate(
              "Array.from(document.querySelectorAll('.discovery-limitations li'), el => el.textContent)",
            ),
            screenDiscovery.limitations,
          );
          assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
          continue;
        }
        const surface = mobile ? ".mobile-deck-card" : ".react-flow__node";
        await waitFor(surface);
        const cards =
          (await evaluate(`Array.from(document.querySelectorAll(${JSON.stringify(surface)}), el => ({
          id: el.dataset.screenId || el.dataset.id,
          text: el.textContent,
          dynamic: Array.from(el.querySelectorAll('.native-source-evidence > span')).some(row => row.textContent === 'Dynamic route'),
          unverified: Boolean(el.querySelector('[data-status="unverified"]')),
          images: Array.from(el.querySelectorAll('img'), im => new URL(im.src).pathname.split('/').pop()),
        }))`)) as Array<{
            id: string;
            text: string;
            unverified: boolean;
            dynamic: boolean;
            images: string[];
          }>;
        const byId = new Map(cards.map((card) => [card.id, card]));
        assert.equal(cards.length, screens.length);
        for (const screen of screens) {
          const source = screen.nativeSource;
          assert(source, screen.path);
          const card = byId.get(screen.id);
          assert(card, screen.path);
          const files = screen.cells.flatMap((cell) => (cell.image ? [cell.image] : []));
          if (files.length) {
            assert.equal(card.images.length, 1, screen.path);
            assert(files.includes(card.images[0]!), screen.path);
            continue;
          }
          assert(card.unverified, screen.path);
          assert.equal(card.images.length, 0);
          assert(card.text.includes(source.name));
          assert(card.text.includes(source.source + ":" + source.line));
          assert.equal(card.dynamic, source.dynamic === true);
          if (source.condition) assert(card.text.includes(source.condition));
        }
        assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
        const selected =
          screens.find((s) => s.cells.some((c) => c.image)) ??
          screens.find((s) => s.nativeSource?.condition || s.nativeSource?.dynamic) ??
          screens[0];
        const selector = surface + (mobile ? " button" : "");
        const clickPoint = (await evaluate(`(async () => {
          const el = Array.from(document.querySelectorAll(${JSON.stringify(selector)})).find(el => {
            const card = el.closest(${JSON.stringify(surface)});
            return (card.dataset.screenId || card.dataset.id) === ${JSON.stringify(selected.id)};
          });
          if (!el) return { error: "selected card is missing" };
          el.scrollIntoView({ block: "center", inline: "nearest" });
          await document.fonts.ready;
          await Promise.all(Array.from(el.querySelectorAll("img"), img => img.decode().catch(() => undefined)));
          const plane = document.querySelector(".map-card-plane-content");
          const read = () => {
            const rect = el.getBoundingClientRect();
            return {
              left: rect.left,
              top: rect.top,
              width: rect.width,
              height: rect.height,
              scrollX,
              scrollY,
              transform: plane ? getComputedStyle(plane).transform : "",
            };
          };
          const same = (a, b) =>
            a.left === b.left &&
            a.top === b.top &&
            a.width === b.width &&
            a.height === b.height &&
            a.scrollX === b.scrollX &&
            a.scrollY === b.scrollY &&
            a.transform === b.transform;
          const finish = (sample) => {
            const x = Math.min(Math.max(sample.left + sample.width / 2, 1), innerWidth - 1);
            const y = Math.min(Math.max(sample.top + sample.height / 2, 1), innerHeight - 1);
            const hit = document.elementFromPoint(x, y);
            return {
              x,
              y,
              visible:
                sample.width > 0 &&
                sample.height > 0 &&
                x >= sample.left &&
                x <= sample.left + sample.width &&
                y >= sample.top &&
                y <= sample.top + sample.height,
              hit: hit
                ? {
                    tag: hit.tagName.toLowerCase(),
                    id: hit.id || null,
                    className: String(hit.className),
                    dataId: hit.getAttribute("data-id"),
                    dataScreenId: hit.getAttribute("data-screen-id"),
                    ariaLabel: hit.getAttribute("aria-label"),
                    text: hit.textContent?.trim().slice(0, 80) ?? "",
                  }
                : null,
              rect: {
                left: sample.left,
                top: sample.top,
                width: sample.width,
                height: sample.height,
              },
              transform: sample.transform,
            };
          };
          let previous = read();
          let stable = 0;
          for (let attempt = 0; attempt < 150; attempt++) {
            await new Promise(requestAnimationFrame);
            const current = read();
            stable = same(previous, current) ? stable + 1 : 0;
            const cameraReady = !plane || current.transform !== "none";
            if (cameraReady && stable >= 2) return finish(current);
            previous = current;
          }
          return { ...finish(previous), error: "selected card layout did not settle" };
        })()`)) as {
          x: number;
          y: number;
          visible: boolean;
          hit: unknown;
          error?: string;
        };
        const clickFailure = () =>
          `; viewport=${width}x${height}${mobile ? " mobile" : " desktop"}; click point=(${clickPoint.x}, ${clickPoint.y}); hit element=${JSON.stringify(clickPoint.hit)}`;
        assert(
          !clickPoint.error,
          `viewport=${width}x${height}${mobile ? " mobile" : " desktop"}; ${clickPoint.error}: ${JSON.stringify(clickPoint)}`,
        );
        assert(clickPoint.visible, `${selected.id} has no visible click point${clickFailure()}`);
        await call("Input.dispatchMouseEvent", {
          type: "mousePressed",
          x: clickPoint.x,
          y: clickPoint.y,
          button: "left",
          clickCount: 1,
        });
        await call("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          x: clickPoint.x,
          y: clickPoint.y,
          button: "left",
          clickCount: 1,
        });
        await waitFor(".inspector .native-source-evidence", clickFailure());
        assert.equal(
          await evaluate("document.querySelector('.panel-heading h2').textContent"),
          selected.nativeSource?.name,
          clickFailure(),
        );
        assert.equal(
          await evaluate(
            "document.querySelector('.inspector .native-source-evidence code').textContent",
          ),
          selected.nativeSource!.source + ":" + selected.nativeSource!.line,
          clickFailure(),
        );
        assert.equal(
          await evaluate("new URLSearchParams(location.search).get('screen')"),
          selected.id,
          clickFailure(),
        );
        if (selected.cells.some((c) => c.image)) {
          const selector =
            surface +
            (mobile ? "[data-screen-id=" : "[data-id=") +
            JSON.stringify(selected.id) +
            "] img";
          await evaluate(`(async () => {
            const img = document.querySelector(${JSON.stringify(selector)});
            img.loading = 'eager';
            await img.decode();
            if (!img.naturalWidth) throw Error('The selected image is empty');
          })()`);
        } else {
          assert.equal(
            await evaluate(
              "document.querySelectorAll('.inspector img, .inspector .cell-row:not(.link-row), .inspector > label select').length",
            ),
            0,
          );
        }
        assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
        if (mobile) {
          await evaluate(
            "document.querySelector('.inspector button[aria-label=\"Back to overview\"]').click()",
          );
          await evaluate(
            "Array.from(document.querySelectorAll('[role=tab]')).find(el => el.textContent.trim() === '2D Map').click()",
          );
          await waitFor(".react-flow__node");
          assert.equal(
            await evaluate(
              "document.querySelectorAll('.react-flow__node .native-source-evidence').length",
            ),
            screens.filter((s) => !s.cells.some((c) => c.image)).length,
          );
        }
      }
    });
  } finally {
    viewer.stop();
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

const legacyNativeDom = ".react-flow__node, .mobile-deck-card";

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

function pngHasInk(png: Buffer, inflateSync: (buf: Buffer) => Buffer): boolean {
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

async function withGpuiPage<T>(
  viewport: { width: number; height: number; mobile: boolean },
  verify: (page: GpuiPage) => Promise<T>,
): Promise<T> {
  const [{ spawn }, { mkdtempSync, rmSync }, { tmpdir }, { createInterface }, { findChrome }] =
    await Promise.all([
      import("node:child_process"),
      import("node:fs"),
      import("node:os"),
      import("node:readline"),
      import("./chromium-page.mts"),
    ]);
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-native-"));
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
  const { inflateSync } = await import("node:zlib");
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
    pngHasInk(Buffer.from(shot.data, "base64"), inflateSync),
    "GPUI canvas screenshot is a single color",
  );
}

async function verifyNativeMapOnGpui(url: string, expectedScreens: number, limitations: string[]) {
  const runsRes = await fetch(`${url}/archive/runs.json`);
  assert.equal(runsRes.status, 200, "GET /archive/runs.json");
  const runs = (await runsRes.json()) as { key: string }[];
  const runKey = runs[0]?.key;
  assert.ok(runKey, "Expected a run in /archive/runs.json");
  const graphRes = await fetch(`${url}/archive/graph.json?run=${encodeURIComponent(runKey)}`);
  assert.equal(graphRes.status, 200, "GET /archive/graph.json");
  const servedGraph = (await graphRes.json()) as {
    screenDiscovery?: { limitations?: string[] };
  };
  assert.deepEqual(
    servedGraph.screenDiscovery?.limitations ?? [],
    limitations,
    "Served graph.json preserves screenDiscovery.limitations",
  );

  for (const { width, height, mobile } of viewerViewports) {
    const label = `${width}x${height}${mobile ? " mobile" : " desktop"}`;
    await withGpuiPage({ width, height, mobile }, async (page) => {
      await page.call("Page.navigate", {
        url: `${url}/?${new URLSearchParams({ run: runKey, uiLang: "en" })}`,
      });
      const deadline = Date.now() + 90_000;
      let state: GpuiState = {};
      while (Date.now() < deadline) {
        assert.deepEqual(page.errors, [], `${label}: GPUI viewer errors`);
        state =
          (await page.evaluate<GpuiState>(
            'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
          )) ?? {};
        assert(!state.error, `${label}: ${state.error}`);
        const cardsMatch =
          expectedScreens === 0
            ? state.cards === 0
            : state.cards === expectedScreens && (state.visible ?? 0) >= 1;
        if (state.ready === true && state.renderer === "gpui" && cardsMatch) break;
        await new Promise((r) => setTimeout(r, 80));
      }
      assert.equal(
        state.ready,
        true,
        `${label}: GPUI viewer did not reach ready: ${JSON.stringify(state)}`,
      );
      assert.equal(state.cards, expectedScreens, `${label}: unexpected GPUI card count`);
      if (expectedScreens > 0) {
        assert.ok((state.visible ?? 0) >= 1, `${label}: expected visible >= 1`);
      }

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
          `document.querySelectorAll(${JSON.stringify(legacyNativeDom)}).length`,
        ),
        0,
        `${label}: GPUI WebAssembly viewer must not expose legacy React/Canvas DOM`,
      );
      assert.equal(
        await page.evaluate<boolean>("document.documentElement.scrollWidth <= innerWidth"),
        true,
        `${label}: horizontal overflow`,
      );
      if (expectedScreens > 0) {
        await assertCanvasNotBlank(page);
      }
      assert.deepEqual(page.errors, [], `${label}: GPUI viewer console/page/HTTP errors`);
    });
  }
}

if (import.meta.main) {
  assert(process.argv.length > 2, "Pass a source-only native map archive directory");
  for (const archiveDir of process.argv.slice(2)) {
    await verifyNativeMapViewer(archiveDir);
    console.log("Verified native map in desktop and mobile Chromium:", archiveDir);
  }
}
