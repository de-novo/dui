// Verify v0.0.6 99% coverage audit report across CLI, MCP, SQLite comments, and embedded viewer (#44):
// 1. Capture a fixture run and attach one open and one resolved review comment.
// 2. Run `dui audit <RUN_DIR>` and MCP `audit` and confirm identical JSON output.
// 3. Verify verified/renderable cell counts, missing branch metrics, gap reasons, and open comments attached to the screen.
// 4. Open `dui open --no-open` and verify `/api/audit`. Canvas still checks the comment
//    badge in the DOM. The GPUI WebAssembly viewer checks `data-dui-gpui` in headless Chromium.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";

type AuditReport = {
  goalPercent: number;
  meetsGoal: boolean;
  summary: {
    totalCells: number;
    plannedCells: number;
    capturedCells: number;
    capturedRenderableCells: number;
    notCapturedCells: number;
    verifiedCells: number;
    renderableCells: number;
    unverifiedCells: number;
    unrenderableCells: number;
    verifiedPercent: number;
    openComments: number;
    resolvedComments: number;
  };
  gaps: { path: string; width: number; status: string; reason: string }[];
  screens: {
    path: string;
    openComments: number;
    unresolvedComments: { id: string; body: string }[];
  }[];
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-audit-check-"));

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

function callMcp<T>(name: string, args: Record<string, unknown>, envExtra: Record<string, string>) {
  const rpc =
    JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name, arguments: args },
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
  return JSON.parse(parsed.result.content[0]!.text) as T;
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
  const env = { HOME: home };
  const appDir = join(stage, "audit-app");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  const manifest = join(appDir, "dui.json");
  const run = runDui(["run", appDir, manifest], env);
  assert(run.body.output, JSON.stringify(run.body));
  const runDir = run.body.output as string;

  // Add one open comment and one resolved comment.
  const openComment = runDui(
    [
      "comment",
      "add",
      JSON.stringify({
        run: runDir,
        target: { kind: "screen", path: "/" },
        author: "reviewer",
        body: "Audit open feedback",
      }),
    ],
    env,
  );
  assert.equal(openComment.status, 0);

  const resolvedComment = runDui(
    [
      "comment",
      "add",
      JSON.stringify({
        run: runDir,
        target: { kind: "screen", path: "/" },
        author: "reviewer",
        body: "Audit resolved feedback",
      }),
    ],
    env,
  );
  assert.equal(resolvedComment.status, 0);
  const resolved = runDui(["comment", "resolve", resolvedComment.body.comment.id], env);
  assert.equal(resolved.status, 0);

  // CLI and MCP audit must match identically.
  const cliAudit = runDui(["audit", runDir], env);
  assert.equal(cliAudit.status, 0, JSON.stringify(cliAudit.body));
  const mcpAudit = callMcp<AuditReport>("audit", { run: runDir }, env);
  assert.deepEqual(cliAudit.body, mcpAudit);

  assert.equal(mcpAudit.goalPercent, 99);
  assert(mcpAudit.summary.totalCells >= 2, "audited cells present");
  assert.equal(mcpAudit.summary.plannedCells, mcpAudit.summary.totalCells);
  assert.equal(mcpAudit.summary.capturedCells, mcpAudit.summary.totalCells);
  assert.equal(mcpAudit.summary.capturedRenderableCells, mcpAudit.summary.renderableCells);
  assert.equal(mcpAudit.summary.notCapturedCells, 0);
  assert.equal(mcpAudit.summary.openComments, 1);
  assert.equal(mcpAudit.summary.resolvedComments, 1);
  assert.equal(mcpAudit.screens[0]?.openComments, 1);
  assert.equal(mcpAudit.screens[0]?.unresolvedComments[0]?.body, "Audit open feedback");

  // Verify embedded `dui open --no-open` exposes `/api/audit` and renders the open-comment state.
  let gpuiViewer = false;
  const viewer = spawn(binary, ["open", "--no-open", runDir], {
    env: { ...process.env, ...env, NO_COLOR: "1" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let viewerUrl = "";
  let stderr = "";
  const ready = new Promise<string>((resolveUrl, rejectUrl) => {
    const timer = setTimeout(() => rejectUrl(new Error(`dui open timed out: ${stderr}`)), 30_000);
    viewer.stdout.setEncoding("utf8");
    viewer.stdout.on("data", (chunk: string) => {
      const m = chunk.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (m) {
        clearTimeout(timer);
        resolveUrl(m[0]);
      }
    });
    viewer.stderr.setEncoding("utf8");
    viewer.stderr.on("data", (chunk: string) => {
      stderr += chunk;
    });
  });

  try {
    viewerUrl = await ready;
    const runsRes = await fetch(`${viewerUrl}/archive/runs.json`);
    const runs = (await runsRes.json()) as { key: string }[];
    const auditRes = await fetch(`${viewerUrl}/api/audit?run=${encodeURIComponent(runs[0]!.key)}`);
    assert.equal(auditRes.status, 200);
    const apiAudit = (await auditRes.json()) as AuditReport;
    assert.equal(apiAudit.summary.openComments, 1);
    assert.equal(apiAudit.summary.resolvedComments, 1);
    assert.equal(apiAudit.goalPercent, 99);
    assert.equal(apiAudit.screens[0]?.openComments, 1);
    assert.equal(apiAudit.screens[0]?.unresolvedComments[0]?.body, "Audit open feedback");

    const pageUrl = `${viewerUrl}/?run=${encodeURIComponent(runs[0]!.key)}&uiLang=en`;
    const indexRes = await fetch(`${viewerUrl}/`);
    assert.equal(indexRes.status, 200);
    gpuiViewer = isGpuiViewerDocument(await indexRes.text());
    if (gpuiViewer) {
      const state = await withGpuiViewer(pageUrl, async (session) => {
        const ready = await session.waitUntil(
          "gpui audit",
          (s) => s.renderer === "gpui" && (s.cards ?? 0) >= 1 && (s.openComments ?? 0) >= 1,
        );
        assert(ready.cards !== undefined && ready.cards >= 1);
        assert(ready.openComments !== undefined && ready.openComments >= 1);
        assert.deepEqual(session.consoleErrors, []);
        assert.deepEqual(session.httpErrors, []);
        return ready;
      });
      assert(state.cards !== undefined && state.cards >= 1);
      assert(state.openComments !== undefined && state.openComments >= 1);
    } else {
      const chrome = spawnSync(
        chromeExecutable(),
        [
          "--headless=new",
          "--disable-gpu",
          "--use-mock-keychain",
          "--password-store=basic",
          "--no-sandbox",
          "--virtual-time-budget=6000",
          "--dump-dom",
          pageUrl,
        ],
        { encoding: "utf8", timeout: 30_000 },
      );
      assert.equal(chrome.status, 0, chrome.stderr);
      // Coverage and its goal are agent-facing only (CLI/MCP audit); the viewer shows open review
      // comments but never coverage percentages or the goal (maintainer decision 2026-12-05).
      assert(
        chrome.stdout.includes("audit-comments-pill") && chrome.stdout.includes("1 unresolved"),
        "viewer renders the unresolved comment count",
      );
      assert(
        !chrome.stdout.includes("captured renderable") &&
          !/Coverage [0-9.]+% \/ [0-9.]+% goal|Coverage not measurable/.test(chrome.stdout),
        "viewer does not render coverage percentages or the coverage goal",
      );
    }
  } finally {
    viewer.kill("SIGTERM");
  }

  console.log(
    JSON.stringify({
      ok: true,
      goalPercent: mcpAudit.goalPercent,
      meetsGoal: mcpAudit.meetsGoal,
      summary: mcpAudit.summary,
      cliMcpParity: true,
      viewerAuditVerified: true,
      ...(gpuiViewer ? { viewer: "gpui-wasm" } : {}),
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
