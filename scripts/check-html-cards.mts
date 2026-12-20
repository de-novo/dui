// Web map cards draw their HTML snapshot when large enough on screen and faithful, and their
// PNG otherwise (#311, docs/en/web-viewer.md#html-cards). Runs the embedded viewer of `dui open`.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { withChromiumPage } from "./chromium-page.mts";
import { startDuiOpen, type DuiOpenServer } from "./dui-open.mts";

type ServedViewer = "gpui" | "canvas";
type GpuiState = {
  ready?: boolean;
  loading?: boolean;
  cards?: number;
  painted?: number;
  error?: string | null;
  activeProject?: string;
};
const legacyCardDom =
  ".screen-card,.mobile-deck-card,.approximate-model-content,.react-flow__node,.capture-frame,iframe.card-snapshot,[data-card-source],[data-width-preview-open]";

// `dui open` serves the GPUI WebAssembly bundle when one is configured or embedded,
// and the legacy canvas shell otherwise.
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

function chromeBinary(): string {
  const candidates = [
    process.env.DUI_CHROMIUM,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter((candidate): candidate is string => Boolean(candidate));
  for (const candidate of candidates) {
    if (existsSync(candidate)) return candidate;
  }
  throw Error("Chrome/Chromium binary not found; set DUI_CHROMIUM");
}

// The shared HTML launcher passes --disable-gpu, which removes the WebGL GPUI needs.
async function withGpuiViewer<T>(
  width: number,
  height: number,
  verify: (session: {
    call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
    open: (target: string, expectedRun: string) => Promise<GpuiState>;
  }) => Promise<T>,
): Promise<T> {
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-check-"));
  const chrome = spawn(
    chromeBinary(),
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
      `--window-size=${width},${height}`,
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
    const endpoint = await new Promise<URL>((resolve, reject) => {
      let stderrText = "";
      const timer = setTimeout(() => {
        reject(Error(`timed out starting DevTools\n${stderrText}`));
      }, 30_000);
      const fail = (error: Error) => {
        clearTimeout(timer);
        reject(error);
      };
      chrome.once("error", (error) => fail(error));
      chrome.once("close", (code, signal) => fail(Error(`Chrome exited (${signal ?? code})`)));
      createInterface({ input: stderr }).on("line", (line) => {
        stderrText = (stderrText + line + "\n").slice(-4096);
        const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
        if (!match?.[1]) return;
        clearTimeout(timer);
        chrome.removeAllListeners("close");
        resolve(new URL(match[1]));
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
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("Chrome page WebSocket timed out")), 10_000);
      socket.addEventListener(
        "open",
        () => {
          clearTimeout(timer);
          resolve();
        },
        { once: true },
      );
      socket.addEventListener(
        "error",
        () => {
          clearTimeout(timer);
          reject(Error("Chrome page WebSocket failed"));
        },
        { once: true },
      );
    });
    let msgId = 1;
    const call = (method: string, params: Record<string, unknown> = {}) =>
      new Promise<Record<string, unknown>>((resolve, reject) => {
        const cur = msgId++;
        const onMsg = (ev: MessageEvent) => {
          const msg = JSON.parse(String(ev.data)) as {
            id?: number;
            result?: Record<string, unknown>;
            error?: { message?: string };
          };
          if (msg.id !== cur) return;
          socket.removeEventListener("message", onMsg);
          if (msg.error) reject(Error(msg.error.message || method));
          else resolve(msg.result ?? {});
        };
        socket.addEventListener("message", onMsg);
        socket.send(JSON.stringify({ id: cur, method, params }));
      });
    const errors: string[] = [];
    socket.addEventListener("message", (event) => {
      const msg = JSON.parse(String(event.data)) as {
        method?: string;
        params?: {
          type?: string;
          errorText?: string;
          canceled?: boolean;
          exceptionDetails?: { exception?: { description?: string }; text?: string };
          entry?: { level?: string; text?: string };
          response?: { status?: number; url?: string };
        };
      };
      const text = JSON.stringify(msg.params ?? {});
      if (text.includes("favicon.ico")) return;
      if (msg.method === "Runtime.consoleAPICalled" && msg.params?.type === "error") {
        errors.push(text);
      } else if (msg.method === "Log.entryAdded" && msg.params?.entry?.level === "error") {
        errors.push(msg.params.entry.text ?? text);
      } else if (msg.method === "Runtime.exceptionThrown") {
        errors.push(
          msg.params?.exceptionDetails?.exception?.description ??
            msg.params?.exceptionDetails?.text ??
            "Uncaught exception",
        );
      } else if (msg.method === "Network.loadingFailed" && !msg.params?.canceled) {
        const reason = msg.params?.errorText ?? "network loading failed";
        if (reason !== "net::ERR_ABORTED") errors.push(reason);
      } else if (
        (msg.params?.response?.status ?? 0) >= 400 &&
        msg.method === "Network.responseReceived"
      ) {
        errors.push(`HTTP ${msg.params?.response?.status} ${msg.params?.response?.url ?? ""}`);
      }
    });
    await call("Page.enable");
    await call("Network.enable");
    await call("Runtime.enable");
    await call("Log.enable");
    await call("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: width < 600,
    });
    const evaluate = async <V,>(expression: string): Promise<V> => {
      const reply = (await call("Runtime.evaluate", {
        expression,
        returnByValue: true,
        awaitPromise: true,
      })) as { result?: { value?: V }; exceptionDetails?: unknown };
      if (reply.exceptionDetails) throw Error(JSON.stringify(reply.exceptionDetails));
      return reply.result?.value as V;
    };
    const open = async (target: string, expectedRun: string) => {
      errors.length = 0;
      const expected = new URL(target);
      let committed = false;
      let baseline = false;
      const onNav = (event: MessageEvent) => {
        const msg = JSON.parse(String(event.data)) as {
          method?: string;
          params?: { frame?: { url?: string; parentId?: string } };
        };
        const frame = msg.params?.frame;
        if (msg.method !== "Page.frameNavigated" || !frame || frame.parentId) return;
        try {
          const got = new URL(frame.url ?? "");
          if (got.origin === expected.origin && got.pathname === expected.pathname)
            committed = true;
        } catch {
          // Ignore a frame URL Chrome has not finished reporting.
        }
      };
      socket.addEventListener("message", onNav);
      try {
        await call("Page.navigate", { url: target });
        const deadline = Date.now() + 45_000;
        let state: GpuiState | null = null;
        while (Date.now() < deadline) {
          await new Promise((resolve) => setTimeout(resolve, 80));
          if (!committed) continue;
          if (!baseline) {
            // Drop unload noise from the previous document. Failures after this belong to the load.
            errors.length = 0;
            baseline = true;
            continue;
          }
          assert.deepEqual(errors, [], "GPUI viewer console and HTTP errors");
          try {
            state = await evaluate<GpuiState | null>(
              'JSON.parse(document.documentElement?.getAttribute("data-dui-gpui") || "null")',
            );
          } catch {
            state = null;
          }
          if (state?.error) throw Error(state.error);
          if (state?.ready !== true || (state.cards ?? 0) < 1) continue;
          const legacy = await evaluate<number>(
            `document.querySelectorAll(${JSON.stringify(legacyCardDom)}).length`,
          );
          assert.equal(legacy, 0, "GPUI WebAssembly viewer exposes no legacy React card DOM");
          const toolsReady = await evaluate<boolean>(
            "document.querySelector('#tools')?.hidden === false",
          );
          if (!toolsReady) continue;
          assert.equal(state.activeProject, expectedRun, "GPUI viewer opened the served run");
          assert.deepEqual(errors, [], "GPUI viewer console and HTTP errors");
          return state;
        }
        throw Error(
          `GPUI WebAssembly viewer was not ready (committed=${committed}): ${JSON.stringify(state)}`,
        );
      } finally {
        socket.removeEventListener("message", onNav);
      }
    };
    return await verify({ call, open });
  } finally {
    ws?.close();
    chrome.kill("SIGTERM");
    chrome.stderr?.destroy();
    await new Promise((resolve) => setTimeout(resolve, 250));
    rmSync(userDataDir, { recursive: true, force: true });
  }
}

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-html-cards-"));
const home = join(stage, "home");

const site = join(stage, "site");
mkdirSync(site);
const pages = Array.from({ length: 24 }, (_, i) => i);
// Every page uses one large font: the snapshots share it, and the viewer must serve it to the
// sandboxed frames.
writeFileSync(
  join(site, "large.woff2"),
  Buffer.from(Array.from({ length: 24 * 1024 }, (_, i) => (i * 7919) % 251)),
);
for (const i of pages) {
  writeFileSync(
    join(site, i === 0 ? "index.html" : `p${i}.html`),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Page ${i}</title></head>
<style>@font-face{font-family:Large;src:url(/large.woff2) format("woff2")} h1{font-family:Large,sans-serif}</style>
<body style="font-family:sans-serif"><nav>${pages.map((p) => `<a href="/p${p}.html">Page ${p}</a>`).join(" ")}</nav>
<main><h1>Page ${i}</h1><p>Orders for page ${i}.</p></main></body></html>`,
  );
}
let server: DuiOpenServer | undefined;
try {
  // Width preview lists the reflow comparison, which runs only when the manifest asks for it.
  writeFileSync(join(site, "dui.json"), JSON.stringify({ htmlReflow: true }));
  const run = spawnSync(binary, ["map", site, "--build-dir", site, "--capture"], {
    encoding: "utf8",
    env: { ...process.env, HOME: home },
  });
  assert.ok(run.status === 0 || run.status === 5, run.stderr);
  const output = (JSON.parse(run.stdout) as { output: string }).output;
  server = await startDuiOpen(binary, output, { ...process.env, HOME: home });
  const url = server.url;
  type Frames = { frames: number; loaded: number; showing: string[]; overflow: number };
  const results: Record<string, unknown> = {};
  const shell = await servedViewer(url);
  if (shell === "gpui") {
    const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
    const runKey = runs[0]?.key;
    assert.ok(runKey, "run key");
    for (const [vw, vh] of [
      [1440, 920],
      [390, 844],
    ] as const) {
      await withGpuiViewer(vw, vh, async ({ open }) => {
        const state = await open(`${url}/?run=${encodeURIComponent(runKey)}`, runKey);
        results[vw < 600 ? "mobile" : "desktop"] = {
          viewer: "gpui",
          ready: state.ready,
          cards: state.cards,
          painted: state.painted,
        };
      });
    }
  } else
    for (const [vw, vh] of [
      [1440, 920],
      [390, 844],
    ] as const) {
      await withChromiumPage(async (page) => {
        const ev = async <T,>(expression: string) =>
          (
            (await page.call("Runtime.evaluate", {
              expression,
              returnByValue: true,
              awaitPromise: true,
            })) as {
              result: { value: T };
            }
          ).result.value;
        const key = async (k: string, code: string) => {
          await page.call("Input.dispatchKeyEvent", { type: "keyDown", key: k, code, text: k });
          await page.call("Input.dispatchKeyEvent", { type: "keyUp", key: k, code });
        };
        const frames = () =>
          ev<Frames>(
            "({ frames: document.querySelectorAll('iframe.card-snapshot').length, loaded: document.querySelectorAll('iframe.card-snapshot-loaded').length, showing: [...new Set([...document.querySelectorAll('.capture-frame')].map(f => f.dataset.showing))], overflow: document.scrollingElement.scrollWidth - innerWidth })",
          );
        // Requests from every frame, including the sandboxed snapshot frames when they run in
        // their own process.
        const assetLoads: { url: string; status?: number; failed?: string }[] = [];
        page.ws.addEventListener("message", (event) => {
          const msg = JSON.parse(String(event.data)) as {
            method?: string;
            params?: Record<string, any>;
            sessionId?: string;
          };
          if (msg.method === "Target.attachedToTarget") {
            const sessionId = msg.params!.sessionId as string;
            for (const method of ["Network.enable", "Runtime.runIfWaitingForDebugger"])
              page.ws.send(
                JSON.stringify({ id: Math.floor(Math.random() * 1e9), sessionId, method }),
              );
          }
          if (
            msg.method === "Network.requestWillBeSent" &&
            /\/asset-[0-9a-f]{64}\./.test(msg.params!.request.url)
          )
            assetLoads.push({ url: msg.params!.request.url, id: msg.params!.requestId } as never);
          const load = assetLoads.find(
            (l) => (l as never as { id: string }).id === msg.params?.requestId,
          );
          if (load && msg.method === "Network.responseReceived")
            load.status = msg.params!.response.status;
          if (load && msg.method === "Network.loadingFailed")
            load.failed =
              msg.params!.blockedReason ??
              msg.params!.corsErrorStatus?.corsError ??
              msg.params!.errorText;
        });
        await page.call("Network.enable");
        await page.call("Target.setAutoAttach", {
          autoAttach: true,
          waitForDebuggerOnStart: true,
          flatten: true,
        });
        await page.call("Page.enable");
        await page.call("Emulation.setDeviceMetricsOverride", {
          width: vw,
          height: vh,
          deviceScaleFactor: 1,
          mobile: vw < 600,
        });
        await page.call("Page.navigate", { url });
        for (
          let i = 0;
          i < 150 && !(await ev<number>("document.querySelectorAll('.capture-frame').length"));
          i++
        )
          await new Promise((r) => setTimeout(r, 200));
        await new Promise((r) => setTimeout(r, 2000));
        const overview = await frames();
        assert.equal(overview.overflow, 0, `${vw}px: no horizontal overflow`);
        if (vw < 600) {
          results.mobile = overview;
          return;
        }
        // Small cards show their PNG.
        assert.equal(overview.frames, 0, JSON.stringify(overview));
        // 1:1: the card in view shows its snapshot, served with the snapshot policy.
        await key("0", "Digit0");
        await new Promise((r) => setTimeout(r, 2500));
        const oneToOne = await frames();
        assert.ok(
          oneToOne.frames >= 1 && oneToOne.loaded === oneToOne.frames,
          JSON.stringify(oneToOne),
        );
        assert.ok(oneToOne.showing.includes("snapshot"), JSON.stringify(oneToOne));
        const policy = await ev<{ type: string; csp: string }>(
          "fetch(document.querySelector('iframe.card-snapshot').src).then(r => ({ type: r.headers.get('content-type'), csp: r.headers.get('content-security-policy') }))",
        );
        assert.equal(policy.type, "text/html; charset=utf-8");
        assert.match(policy.csp, /default-src 'none'.*sandbox/);
        // The frames load the run's shared font from the viewer, allowed by policy and CORS.
        // A frame can unmount while its font is in flight; finished loads must succeed and none
        // may be blocked.
        assert.ok(
          assetLoads.some((l) => l.status === 200),
          `snapshot frames load the shared font: ${JSON.stringify(assetLoads)}`,
        );
        assert.ok(
          assetLoads.every(
            (l) =>
              (l.status === undefined || l.status === 200) &&
              (!l.failed || l.failed === "net::ERR_ABORTED"),
          ),
          JSON.stringify(assetLoads),
        );
        assert.equal(
          new Set(assetLoads.map((l) => new URL(l.url).pathname.split("/").pop())).size,
          1,
        );
        assert.equal(
          await ev<string>(
            "document.querySelector('iframe.card-snapshot').getAttribute('sandbox')",
          ),
          "",
        );
        // A large screen zoomed out until dozens of cards are still large: never more than 12
        // frames.
        await page.call("Emulation.setDeviceMetricsOverride", {
          width: 3200,
          height: 2000,
          deviceScaleFactor: 1,
          mobile: false,
        });
        await new Promise((r) => setTimeout(r, 500));
        for (let i = 0; i < 7; i++) {
          await key("-", "Minus");
          await new Promise((r) => setTimeout(r, 300));
        }
        await new Promise((r) => setTimeout(r, 1500));
        const many = await frames();
        const large = await ev<number>(
          "[...document.querySelectorAll('.react-flow__node')].filter(n => { const r = n.getBoundingClientRect(); return r.width >= 320 && r.right > 0 && r.left < innerWidth && r.bottom > 0 && r.top < innerHeight; }).length",
        );
        assert.ok(large > 12, `the budget is exercised: ${large} large cards in view`);
        assert.equal(many.frames, 12, JSON.stringify({ many, large }));
        await page.call("Emulation.setDeviceMetricsOverride", {
          width: vw,
          height: vh,
          deviceScaleFactor: 1,
          mobile: false,
        });
        // The inspector names what the selected card shows.
        await key("0", "Digit0");
        await new Promise((r) => setTimeout(r, 1500));
        const center = await ev<{ x: number; y: number }>(
          "(() => { const n = document.querySelector('.react-flow__node iframe.card-snapshot').closest('.react-flow__node').getBoundingClientRect(); return { x: Math.max(n.x, 300) + 40, y: Math.max(n.y, 100) + 40 }; })()",
        );
        await page.call("Input.dispatchMouseEvent", {
          type: "mousePressed",
          ...center,
          button: "left",
          clickCount: 1,
        });
        await page.call("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          ...center,
          button: "left",
          clickCount: 1,
        });
        await new Promise((r) => setTimeout(r, 1500));
        const source = await ev<string | null>(
          "document.querySelector('[data-card-source]')?.textContent ?? null",
        );
        assert.match(source ?? "", /HTML snapshot|HTML 스냅샷|HTML 快照/, String(source));
        // Width preview (#323): the selected screen's snapshot at a width that was not captured is
        // an unverified reflow from the nearest capture; a captured width says so.
        await ev("document.querySelector('[data-width-preview-open]').click(), true");
        await new Promise((r) => setTimeout(r, 800));
        const setWidth = (w: number) =>
          ev(
            `(() => { const i = document.querySelector('[data-width-preview-input]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '${w}'); i.dispatchEvent(new Event('input', { bubbles: true })); return true; })()`,
          );
        const preview = () =>
          ev<{ status: string; frame: string; text: string; warning: boolean }>(
            "({ status: document.querySelector('[data-width-preview-status]').dataset.widthPreviewStatus, frame: document.querySelector('.width-preview-frame').style.width, text: document.querySelector('.width-preview-agreement').textContent, warning: Boolean(document.querySelector('.width-preview-agreement[data-script-driven]')) })",
          );
        await setWidth(600);
        await new Promise((r) => setTimeout(r, 800));
        const reflowed = await preview();
        assert.equal(reflowed.status, "reflow", JSON.stringify(reflowed));
        assert.equal(reflowed.frame, "600px");
        assert.ok(
          /1280 px 0\.\d\d %/.test(reflowed.text) && !reflowed.warning,
          JSON.stringify(reflowed),
        );
        await ev(
          "[...document.querySelectorAll('.width-preview-captured button')].find(b => b.textContent === '375 px').click(), true",
        );
        await new Promise((r) => setTimeout(r, 800));
        const capturedWidth = await preview();
        assert.equal(capturedWidth.status, "captured", JSON.stringify(capturedWidth));
        assert.equal(capturedWidth.frame, "375px");
        results.desktop = {
          overview,
          oneToOne,
          assetLoads: assetLoads.length,
          zoomedOut: { ...many, largeCardsInView: large },
          source,
          widthPreview: { reflowed, captured: capturedWidth },
        };
      });
    }
  console.log(JSON.stringify({ ok: true, viewer: shell, ...results }));
} finally {
  server?.stop();
  rmSync(stage, { recursive: true, force: true });
}
