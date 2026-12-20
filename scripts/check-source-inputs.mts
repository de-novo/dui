// Explicit source-input fixtures travel through `dui map --entry`, the immutable archive, the
// embedded viewer, and a hot source patch without network or browser payload injection.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync, type ChildProcess } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { withChromiumPage } from "./chromium-page.mts";

type ServedViewer = "gpui" | "canvas";
type GpuiState = {
  ready?: boolean;
  loading?: boolean;
  cards?: number;
  painted?: number;
  error?: string | null;
  activeProject?: string;
};
type HotModel = {
  status?: string;
  revision: number;
  watch?: { status?: string; reason?: string | null };
  model?: unknown;
  patch?: unknown;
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

async function waitForHotModel(
  api: string,
  marker?: string,
  afterRevision = -1,
): Promise<HotModel> {
  const start = performance.now();
  let last = "";
  for (;;) {
    const hot = (await (await fetch(api)).json()) as HotModel;
    last = JSON.stringify(hot);
    const published =
      hot.status === "ok" && hot.watch?.status === "ready" && hot.revision > afterRevision;
    if (published && (marker === undefined || last.includes(marker))) return hot;
    if (performance.now() - start > 30_000) {
      throw Error(
        `source-model API was not updated${marker ? ` with ${marker}` : ""}: ${last.slice(0, 500)}`,
      );
    }
    await new Promise((resolve) => setTimeout(resolve, 40));
  }
}

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-source-inputs-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/source-model"), project, { recursive: true });

const scopeFixture = `
import {createContext,useContext,useState} from "react";
import {createStore,useStore} from "zustand";
const Mode=createContext(null);
function Frame({name,children}) {
  const [store]=useState(()=>createStore()(()=>({name})));
  return <Mode.Provider value={store}>{children}</Mode.Provider>;
}
function Reader() {
  const mode=useStore(useContext(Mode), s=>s.name);
  return <strong>{mode}</strong>;
}
declare function usePanelInputs(): {tone:string,badge:string,children:string};
declare function usePanelOverrides(): {tone:string};
function Panel({tone,badge,footer,children}){
  return <section><p>{tone}</p><p>{badge}</p><p>{footer}</p>{children}</section>;
}
function SourcePanel(){
  const data=usePanelInputs();
  const overrides=usePanelOverrides();
  return <Panel tone="initial-tone" badge="initial-badge" {...data} {...overrides} footer="final-footer"><span>Authored child</span></Panel>;
}
export function ScopeProbe(){
  return <Frame name="outer-scope"><Reader/><Frame name="inner-scope"><Reader/></Frame><Reader/><SourcePanel/></Frame>;
}`;
writeFileSync(join(project, "src/ScopeProbe.tsx"), scopeFixture);
const ordersSource = join(project, "src/Orders.tsx");
writeFileSync(
  ordersSource,
  'import {ScopeProbe} from "./ScopeProbe";\n' +
    readFileSync(ordersSource, "utf8").replace("</main>", "<ScopeProbe/></main>"),
);
const inputs = {
  defaultState: "populated",
  states: {
    populated: {
      slots: {
        "src/ScopeProbe.tsx#SourcePanel.data": {
          tone: "earlier-record-tone",
          footer: "supplied-footer",
          children: "supplied-child",
        },
        "src/ScopeProbe.tsx#SourcePanel.overrides": { tone: "supplied-tone" },
        "src/Orders.tsx#Orders.orders": [
          { id: "o1", title: "Fixture order", status: "open", total: 42 },
        ],
      },
    },
    empty: {
      slots: {
        "src/Orders.tsx#Orders.orders": [],
        "src/ScopeProbe.tsx#SourcePanel.overrides": false,
        "src/ScopeProbe.tsx#Reader.mode": "explicit-scope",
      },
    },
  },
};
writeFileSync(join(project, "inputs.json"), JSON.stringify(inputs, null, 2));
writeFileSync(join(project, "dui.json"), JSON.stringify({ sourceInputs: "inputs.json" }));

const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
const mapped = JSON.parse(
  execFileSync(binary, ["map", project, "--entry", "src/App.tsx"], {
    env,
    encoding: "utf8",
  }),
) as { output: string };
const archive = mapped.output;
const graph = JSON.parse(readFileSync(join(archive, "graph.json"), "utf8")) as {
  sourceInputs?: string;
};
const report = JSON.parse(readFileSync(join(archive, "report.json"), "utf8")) as {
  sourceInputs?: string;
};
assert.equal(graph.sourceInputs, "source-inputs.json");
assert.equal(report.sourceInputs, "source-inputs.json");
const archivedInputs = JSON.parse(readFileSync(join(archive, "source-inputs.json"), "utf8"));
assert.deepEqual(archivedInputs.states.populated.slots, inputs.states.populated.slots);
const inputDigest = () =>
  createHash("sha256")
    .update(readFileSync(join(archive, "source-inputs.json")))
    .digest("hex");
const immutableDigest = inputDigest();

const badProject = join(stage, "bad-project");
cpSync(project, badProject, { recursive: true });
writeFileSync(
  join(badProject, "inputs.json"),
  JSON.stringify({
    states: { populated: { slots: { "missing#Nope.value": 1 } } },
  }),
);
const bad = spawnSync(binary, ["map", badProject, "--entry", "src/App.tsx"], {
  env: { ...env, HOME: join(stage, "bad-home") },
  encoding: "utf8",
});
assert.equal(bad.status, 2);
assert.match(bad.stderr + bad.stdout, /slot keys do not exist/);

let server: ChildProcess | undefined;
try {
  server = spawn(binary, ["open", archive, "--no-open"], {
    env,
    stdio: ["ignore", "pipe", "ignore"],
  });
  const url = await new Promise<string>((done, fail) => {
    const timer = setTimeout(() => fail(Error("dui open timed out")), 10_000);
    createInterface({ input: server!.stdout! }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) {
        clearTimeout(timer);
        done(match[0]);
      }
    });
  });

  const shell = await servedViewer(url);
  if (shell === "gpui") {
    const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
    const run = runs[0]?.key;
    assert.ok(run, "run key");
    const api = `${url}/api/source-model?run=${encodeURIComponent(run)}`;
    const populatedUrl = new URL(url);
    populatedUrl.searchParams.set("run", run);
    populatedUrl.searchParams.set("view", "overview");
    populatedUrl.searchParams.set("screen", "route:/");
    populatedUrl.searchParams.set("state", "populated");
    const emptyUrl = new URL(populatedUrl);
    emptyUrl.searchParams.set("state", "empty");
    await withGpuiViewer(1440, 920, async ({ call, open }) => {
      const ready = await open(String(populatedUrl), run);
      assert.equal(ready.ready, true);
      assert.ok((ready.cards ?? 0) >= 1);
      // GPUI paints the saved archive. The hot patch is the in-memory model API;
      // reloading the viewer must come back ready without legacy React card DOM.
      const baseline = await waitForHotModel(api);
      writeFileSync(
        join(project, "src/ScopeProbe.tsx"),
        scopeFixture.replace("inner-scope", "inner-updated"),
      );
      await waitForHotModel(api, "inner-updated", baseline.revision);
      const beforeHot = readFileSync(ordersSource, "utf8");
      writeFileSync(ordersSource, beforeHot.replace(">Orders</h1>", ">Orders hot input</h1>"));
      const updated = await waitForHotModel(api, "Orders hot input", baseline.revision);
      assert.match(JSON.stringify(updated), /inner-updated/);
      assert.equal(inputDigest(), immutableDigest, "hot reload must not rewrite archived inputs");
      const reloaded = await open(String(populatedUrl), run);
      assert.equal(reloaded.ready, true);
      assert.ok((reloaded.cards ?? 0) >= 1);
      await call("Emulation.setDeviceMetricsOverride", {
        width: 390,
        height: 844,
        deviceScaleFactor: 1,
        mobile: true,
      });
      const phone = await open(String(emptyUrl), run);
      assert.equal(phone.ready, true);
      assert.ok((phone.cards ?? 0) >= 1);
    });
  } else {
    await withChromiumPage(async (page) => {
      const ev = async <T,>(expression: string) =>
        (
          (await page.call("Runtime.evaluate", {
            expression,
            returnByValue: true,
            awaitPromise: true,
          })) as { result: { value: T } }
        ).result.value;
      const openViewer = async (state: string, width: number, height: number) => {
        const target = new URL(url);
        target.searchParams.set("view", "overview");
        target.searchParams.set("screen", "route:/");
        target.searchParams.set("state", state);
        target.searchParams.set("width", String(width));
        target.searchParams.set("height", String(height));
        await page.call("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          deviceScaleFactor: 1,
          mobile: width < 600,
        });
        await page.call("Page.navigate", { url: String(target) });
      };
      const cardText = () =>
        ev<string>(`(() => {
        const cards=[...document.querySelectorAll('.screen-card,.mobile-deck-card')];
        const card=cards.find(c=>c.dataset.selected==='true'||c.classList.contains('selected'))??cards[0];
        const frame=card?.querySelector('.approximate-model-content');
        const shadow=frame?.shadowRoot;
        return shadow?[...shadow.children].filter(el=>el.tagName!=='STYLE').map(el=>el.textContent).join(' ').replace(/\\s+/g,' ').trim():'';
      })()`);
      const waitText = async (needle: string, timeout = 5000) => {
        const start = performance.now();
        for (;;) {
          const text = await cardText();
          if (text.includes(needle)) return text;
          if (performance.now() - start > timeout)
            throw Error(`missing ${needle}; card text was ${text.slice(0, 300)}`);
          await new Promise((resolve) => setTimeout(resolve, 40));
        }
      };

      await openViewer("populated", 1440, 920);
      const populated = await waitText("Fixture order");
      assert.ok(!populated.includes("No orders yet"), populated);
      for (const text of ["supplied-tone", "initial-badge", "final-footer", "Authored child"])
        assert.ok(populated.includes(text), populated);
      for (const text of [
        "initial-tone",
        "earlier-record-tone",
        "supplied-footer",
        "supplied-child",
      ])
        assert.ok(!populated.includes(text), populated);
      assert.deepEqual(populated.match(/outer-scope|inner-scope/g), [
        "outer-scope",
        "inner-scope",
        "outer-scope",
      ]);

      // A provider input edit must reach its own consumer while the surrounding
      // provider continues to serve both siblings across the projected outlet.
      writeFileSync(
        join(project, "src/ScopeProbe.tsx"),
        scopeFixture.replace("inner-scope", "inner-updated"),
      );
      const scopedHot = await waitText("inner-updated");
      assert.deepEqual(scopedHot.match(/outer-scope|inner-updated/g), [
        "outer-scope",
        "inner-updated",
        "outer-scope",
      ]);

      const ordersPath = join(project, "src/Orders.tsx");
      const beforeHot = readFileSync(ordersPath, "utf8");
      writeFileSync(ordersPath, beforeHot.replace(">Orders</h1>", ">Orders hot input</h1>"));
      const hot = await waitText("Orders hot input");
      assert.ok(hot.includes("Fixture order"), hot);
      assert.equal(inputDigest(), immutableDigest, "hot reload must not rewrite archived inputs");

      await openViewer("empty", 390, 844);
      const empty = await waitText("No orders yet");
      assert.ok(!empty.includes("Fixture order"), empty);
      assert.ok(empty.includes("Authored child") && empty.includes("final-footer"), empty);
      assert.ok(!empty.includes("initial-badge") && !empty.includes("initial-tone"), empty);
      assert.equal(empty.match(/explicit-scope/g)?.length, 3);
    });
  }
  console.log(
    JSON.stringify({ ok: true, viewer: shell, archiveInputs: true, hotFixtureRetained: true }),
  );
} finally {
  server?.kill("SIGTERM");
  rmSync(stage, { recursive: true, force: true });
}
