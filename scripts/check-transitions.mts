// Verify v0.0.4 action-driven transition replay and edge provenance (#31):
// 1. Replay transitions from initial state in real Chromium via CLI `dui transitions` and MCP `transitions` (identical JSON).
// 2. Valid transitions promote to `provenance: "verified"`, `replayVerified: true` with confirmed widths.
// 3. Broken/mismatched inferred or extracted transitions stay unverified with per-width failure reasons.
// 4. Embedded `dui open` viewer renders edge provenance in Canvas. The GPUI WebAssembly
//    viewer loads `/archive/<key>/graph.json` and reports `data-dui-gpui` with no errors.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";

type TransitionVerdict = {
  from: string;
  to: string;
  origin: "extracted" | "inferred" | "verified";
  provenance: "extracted" | "inferred" | "verified";
  replayVerified: boolean;
  confirmedWidths: number[];
  failedWidths: Record<string, string>;
};

type TransitionReport = {
  summary: {
    total: number;
    verified: number;
    extracted: number;
    inferred: number;
    failed: number;
  };
  transitions: TransitionVerdict[];
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-transitions-check-"));

function chromeExecutable(): string {
  const candidates = [
    process.env.DUI_CHROMIUM,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium-browser",
  ];
  for (const path of candidates) {
    if (path && existsSync(path)) return path;
  }
  throw new Error("Chrome/Chromium executable not found");
}

function runDui(args: string[], envExtra: Record<string, string>) {
  const res = spawnSync(binary, args, {
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert(res.stdout.trim().length > 0, `empty stdout for ${args.join(" ")}: ${res.stderr}`);
  return { status: res.status ?? 1, body: JSON.parse(res.stdout) };
}

function callMcpTransitions(
  project: string,
  manifest: string,
  runDir: string,
  envExtra: Record<string, string>,
): TransitionReport {
  const rpc =
    JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name: "transitions", arguments: { project, manifest, runDir } },
    }) + "\n";
  const res = spawnSync(binary, ["mcp"], {
    input: rpc,
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert.equal(res.status, 0, `mcp exited ${res.status}: ${res.stderr}`);
  const parsed = JSON.parse(res.stdout.trim()) as {
    result: { isError: boolean; content: { text: string }[] };
  };
  assert.equal(parsed.result.isError, false, parsed.result.content[0]?.text);
  return JSON.parse(parsed.result.content[0]!.text) as TransitionReport;
}

type GpuiViewerState = {
  ready?: boolean;
  error?: string | null;
  renderer?: string;
  cards?: number;
  edges?: number;
  tab?: string;
  commentCount?: number;
  openComments?: number;
  activeProject?: string;
};

type GpuiHttpResponse = { status: number; path: string };

type GpuiSession = {
  call: (method: string, params?: Record<string, unknown>) => Promise<Record<string, unknown>>;
  evaluate: (expression: string) => Promise<unknown>;
  readState: () => Promise<GpuiViewerState>;
  waitUntil: (
    label: string,
    check: (state: GpuiViewerState) => boolean,
  ) => Promise<GpuiViewerState>;
  responses: GpuiHttpResponse[];
  consoleErrors: string[];
  httpErrors: string[];
};

function isGpuiViewerDocument(html: string): boolean {
  return html.includes("dui-render-gpui-web") || html.includes('id="tools"');
}

// `withChromiumPage` passes `--disable-gpu`, which drops the WebGPU/WebGL2 context
// this viewer paints with. Match the GPUI gate launcher instead.
async function withGpuiViewer<T>(pageUrl: string, verify: (session: GpuiSession) => Promise<T>) {
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-check-"));
  const chrome = spawn(
    chromeExecutable(),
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
  if (!chrome.stderr) throw new Error("Chrome stderr missing");
  const stderrStream = chrome.stderr;
  try {
    const endpoint = await new Promise<URL>((resolveUrl, rejectUrl) => {
      let stderr = "";
      let settled = false;
      const timer = setTimeout(() => {
        finish({ ok: false, error: new Error(`Chrome DevTools timed out\n${stderr}`) });
      }, 30_000);
      function finish(result: { ok: true; url: URL } | { ok: false; error: Error }) {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        if (result.ok) resolveUrl(result.url);
        else rejectUrl(result.error);
      }
      chrome.once("error", (error) => finish({ ok: false, error }));
      chrome.once("exit", (code) =>
        finish({
          ok: false,
          error: new Error(`Chrome exited ${code} before DevTools\n${stderr}`),
        }),
      );
      createInterface({ input: stderrStream }).on("line", (line) => {
        stderr = (stderr + line + "\n").slice(-4096);
        const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
        if (match?.[1]) finish({ ok: true, url: new URL(match[1]) });
      });
    });
    const created = await fetch(`http://${endpoint.host}/json/new?about:blank`, { method: "PUT" });
    assert(created.ok, `Chrome page create failed: ${created.status}`);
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
      new Promise<Record<string, unknown>>((resolveCall, rejectCall) => {
        const cur = msgId++;
        const onMsg = (ev: MessageEvent) => {
          const msg = JSON.parse(String(ev.data)) as {
            id?: number;
            result?: Record<string, unknown>;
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
    const origin = new URL(pageUrl).origin;
    const responses: GpuiHttpResponse[] = [];
    const consoleErrors: string[] = [];
    const httpErrors: string[] = [];
    const requestUrls = new Map<string, string>();
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data)) as {
        method?: string;
        params?: Record<string, unknown>;
      };
      if (!msg.method || !msg.params) return;
      const params = msg.params;
      const requestId = params.requestId === undefined ? undefined : String(params.requestId);
      if (msg.method === "Network.requestWillBeSent" && requestId) {
        const request = params.request as { url?: string } | undefined;
        if (request?.url) requestUrls.set(requestId, request.url);
      } else if (msg.method === "Network.responseReceived") {
        const response = params.response as { status?: number; url?: string } | undefined;
        if (!response?.url || typeof response.status !== "number") return;
        let parsed: URL;
        try {
          parsed = new URL(response.url);
        } catch {
          return;
        }
        if (parsed.origin !== origin) return;
        responses.push({ status: response.status, path: parsed.pathname });
        if (response.status >= 400) httpErrors.push(`HTTP ${response.status} ${parsed.pathname}`);
      } else if (msg.method === "Network.loadingFailed" && !params.canceled) {
        const requestUrl = requestId ? requestUrls.get(requestId) : undefined;
        let failed: URL | undefined;
        try {
          failed = requestUrl ? new URL(requestUrl) : undefined;
        } catch {
          failed = undefined;
        }
        if (!failed || failed.origin !== origin) return;
        const errorText = String(params.errorText ?? "request failed");
        if (errorText.includes("ERR_ABORTED")) return;
        httpErrors.push(`${errorText} ${failed.pathname}`);
      } else if (msg.method === "Runtime.consoleAPICalled" && params.type === "error") {
        consoleErrors.push(JSON.stringify(params).slice(0, 500));
      } else if (msg.method === "Log.entryAdded") {
        const entry = params.entry as { level?: string } | undefined;
        if (entry?.level === "error") consoleErrors.push(JSON.stringify(params).slice(0, 500));
      } else if (msg.method === "Runtime.exceptionThrown") {
        consoleErrors.push(JSON.stringify(params).slice(0, 500));
      }
    });
    const assertQuiet = (label: string) => {
      assert.deepEqual(consoleErrors, [], `${label} console errors`);
      assert.deepEqual(httpErrors, [], `${label} HTTP errors`);
    };
    const evaluate = async (expression: string) => {
      const reply = await call("Runtime.evaluate", {
        expression,
        returnByValue: true,
        awaitPromise: true,
      });
      assert.equal(reply.exceptionDetails, undefined, JSON.stringify(reply.exceptionDetails));
      return (reply.result as { value?: unknown } | undefined)?.value;
    };
    const readState = async () =>
      (await evaluate(
        'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
      )) as GpuiViewerState;
    const waitUntil = async (label: string, check: (state: GpuiViewerState) => boolean) => {
      const deadline = Date.now() + 60_000;
      let state: GpuiViewerState = {};
      do {
        assertQuiet(label);
        state = await readState();
        assert(!state.error, state.error ?? label);
        if (state.ready === true && check(state)) return state;
        await new Promise((r) => setTimeout(r, 80));
      } while (Date.now() < deadline);
      throw new Error(`${label} timeout ${JSON.stringify(state).slice(0, 600)}`);
    };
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
      await call("Page.navigate", { url: pageUrl });
      return await verify({
        call,
        evaluate,
        readState,
        waitUntil,
        responses,
        consoleErrors,
        httpErrors,
      });
    } finally {
      ws.close();
    }
  } finally {
    chrome.kill("SIGTERM");
    stderrStream.destroy();
    await new Promise((r) => setTimeout(r, 250));
    rmSync(userDataDir, { recursive: true, force: true });
  }
}

try {
  const home = join(stage, "home");
  const baseEnv = { HOME: home };
  const appDir = join(stage, "order-flow");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { useState, useEffect } from "react";',
      'import { createRoot } from "react-dom/client";',
      "",
      "function App() {",
      "  const [, setTick] = useState(0);",
      "  useEffect(() => {",
      "    const onPop = () => setTick((n) => n + 1);",
      '    window.addEventListener("popstate", onPop);',
      '    return () => window.removeEventListener("popstate", onPop);',
      "  }, []);",
      "  const path = window.location.pathname || '/order';",
      "  const go = (next: string) => {",
      "    window.history.pushState({}, '', next);",
      "    setTick((n) => n + 1);",
      "  };",
      '  if (path === "/confirm") {',
      "    return (",
      '      <main data-testid="confirm-screen">',
      "        <h1>Confirm cancellation</h1>",
      '        <button type="button" data-testid="confirm-cancel" onClick={() => go("/cancelled")}>Confirm cancel</button>',
      "      </main>",
      "    );",
      "  }",
      '  if (path === "/cancelled") {',
      "    return (",
      '      <main data-testid="cancelled-screen">',
      "        <h1>Order cancelled</h1>",
      "      </main>",
      "    );",
      "  }",
      '  if (path === "/help") {',
      '    return <main data-testid="help-screen"><h1>Help</h1></main>;',
      "  }",
      "  return (",
      '    <main data-testid="order-screen">',
      "      <h1>Order details</h1>",
      '      <button type="button" data-testid="cancel-order" onClick={() => go("/confirm")}>Cancel order</button>',
      '      <button type="button" data-testid="noop-help" onClick={() => {}}>Broken help</button>',
      "    </main>",
      "  );",
      "}",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );

  const manifestPath = join(appDir, "dui.json");
  writeFileSync(
    manifestPath,
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/order",
        widths: [375, 1280],
        readySelector: "[data-testid=order-screen]",
        scenarios: [
          { path: "/confirm", readySelector: "[data-testid=confirm-screen]" },
          { path: "/cancelled", readySelector: "[data-testid=cancelled-screen]" },
          { path: "/help", readySelector: "[data-testid=help-screen]" },
        ],
        transitions: [
          {
            from: "/order",
            to: "/confirm",
            origin: "extracted",
            action: {
              kind: "click",
              selector: "[data-testid=cancel-order]",
              label: "Cancel order",
            },
            expectSelector: "[data-testid=confirm-screen]",
            expectText: "Confirm cancellation",
          },
          {
            from: "/confirm",
            to: "/cancelled",
            origin: "extracted",
            action: {
              kind: "click",
              selector: "[data-testid=confirm-cancel]",
              label: "Confirm cancel",
            },
            expectSelector: "[data-testid=cancelled-screen]",
            expectText: "Order cancelled",
          },
          {
            from: "/order",
            to: "/help",
            origin: "extracted",
            action: { kind: "click", selector: "[data-testid=noop-help]", label: "Broken help" },
          },
          {
            from: "/confirm",
            to: "/help",
            origin: "inferred",
            action: {
              kind: "click",
              selector: "[data-testid=missing-btn]",
              label: "Inferred help",
            },
          },
        ],
      },
      null,
      2,
    ),
  );

  const captured = runDui(["run", appDir, manifestPath], baseEnv);
  assert.equal(captured.status, 0, JSON.stringify(captured.body));
  const runDir = (captured.body as { output: string }).output;

  const cliRes = runDui(["transitions", appDir, manifestPath, runDir], baseEnv);
  assert.equal(cliRes.status, 0, JSON.stringify(cliRes.body));
  const cliReport = cliRes.body as TransitionReport;
  const mcpReport = callMcpTransitions(appDir, manifestPath, runDir, baseEnv);
  assert.deepEqual(cliReport, mcpReport);

  assert.equal(cliReport.summary.total, 4);
  assert.equal(cliReport.summary.verified, 2);
  assert.equal(cliReport.summary.extracted, 1);
  assert.equal(cliReport.summary.inferred, 1);
  assert.equal(cliReport.summary.failed, 2);

  const toConfirm = cliReport.transitions.find((t) => t.from === "/order" && t.to === "/confirm")!;
  const toCancelled = cliReport.transitions.find(
    (t) => t.from === "/confirm" && t.to === "/cancelled",
  )!;
  const brokenHelp = cliReport.transitions.find((t) => t.from === "/order" && t.to === "/help")!;
  const inferredHelp = cliReport.transitions.find(
    (t) => t.from === "/confirm" && t.to === "/help",
  )!;

  assert.equal(toConfirm.provenance, "verified");
  assert.equal(toConfirm.replayVerified, true);
  assert.deepEqual(toConfirm.confirmedWidths, [375, 1280]);

  assert.equal(toCancelled.provenance, "verified");
  assert.equal(toCancelled.replayVerified, true);
  assert.deepEqual(toCancelled.confirmedWidths, [375, 1280]);

  assert.equal(brokenHelp.provenance, "extracted");
  assert.equal(brokenHelp.replayVerified, false);
  assert(brokenHelp.failedWidths["375"]?.includes("destination-mismatch"));

  assert.equal(inferredHelp.provenance, "inferred");
  assert.equal(inferredHelp.replayVerified, false);
  assert(inferredHelp.failedWidths["375"]?.includes("selector-not-found"));

  assert(existsSync(join(runDir, "transitions.json")));
  const updatedGraph = JSON.parse(readFileSync(join(runDir, "graph.json"), "utf8")) as {
    edges: { source: string; target: string; provenance?: string; replayVerified?: boolean }[];
  };
  assert(
    updatedGraph.edges.some(
      (e) =>
        e.source === "route:/order" &&
        e.target === "route:/confirm" &&
        e.provenance === "verified" &&
        e.replayVerified === true,
    ),
  );

  // Verify embedded `dui open` renders verified & unverified edge provenance in real Chrome.
  const viewer = spawn(binary, ["open", "--no-open", runDir], {
    env: { ...process.env, ...baseEnv },
    stdio: ["ignore", "pipe", "pipe"],
  });
  try {
    const url = await new Promise<string>((resolveUrl, rejectUrl) => {
      let buf = "";
      const timer = setTimeout(() => rejectUrl(new Error(`viewer timeout: ${buf}`)), 15_000);
      viewer.stdout.on("data", (chunk) => {
        buf += chunk.toString();
        const match = buf.match(/http:\/\/127\.0\.0\.1:\d+/);
        if (match) {
          clearTimeout(timer);
          resolveUrl(match[0]);
        }
      });
    });

    const pageUrl = `${url}/?screen=route%3A%2Forder&uiLang=en`;
    const indexRes = await fetch(`${url}/`);
    assert.equal(indexRes.status, 200);
    const gpuiViewer = isGpuiViewerDocument(await indexRes.text());
    if (gpuiViewer) {
      const state = await withGpuiViewer(pageUrl, async (session) => {
        const ready = await session.waitUntil(
          "gpui transitions",
          (s) => s.renderer === "gpui" && (s.cards ?? 0) >= 1,
        );
        const graphPath = `/archive/${ready.activeProject}/graph.json`;
        const loaded = session.responses.find(
          (hit) => hit.path === graphPath && hit.status === 200,
        );
        assert(loaded, `transition graph did not load from ${graphPath}`);
        assert(ready.cards !== undefined && ready.cards >= 1);
        assert.deepEqual(session.consoleErrors, []);
        assert.deepEqual(session.httpErrors, []);
        return { cards: ready.cards, graphPath };
      });
      console.log(
        JSON.stringify({
          summary: cliReport.summary,
          cliMcpIdentical: true,
          viewer: "gpui-wasm",
          gpuiReady: true,
          cards: state.cards,
          graph: state.graphPath,
        }),
      );
    } else {
      const chrome = chromeExecutable();
      const dom = execFileSync(
        chrome,
        [
          "--headless=new",
          "--use-mock-keychain",
          "--password-store=basic",
          "--disable-gpu",
          "--no-sandbox",
          "--virtual-time-budget=3000",
          "--dump-dom",
          pageUrl,
        ],
        { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 30_000 },
      );
      assert(
        dom.includes('data-edge-provenance="verified"') && dom.includes("Verified by replay"),
        "expected replay-verified edge provenance in viewer DOM",
      );
      assert(
        dom.includes('data-edge-provenance="extracted"'),
        "expected unverified extracted edge provenance in viewer DOM",
      );

      console.log(
        JSON.stringify({
          summary: cliReport.summary,
          cliMcpIdentical: true,
          viewerProvenanceRendered: true,
        }),
      );
    }
  } finally {
    viewer.kill();
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}
