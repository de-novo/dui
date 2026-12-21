// Verify v0.0.5 review comments across SQLite, CLI, MCP, and embedded viewer (#38):
// 1. Capture a fixture run and attach comments to screen, cell (width), and transition targets via CLI and MCP.
// 2. Confirm CLI `dui comment list` and MCP `comment_list` return identical JSON from `~/.dui/dui.db`.
// 3. Resolve and reopen comments via MCP/CLI and verify lifecycle transitions persist.
// 4. Capture a second run on the same project and confirm project-level comments remain attached at the same location.
// 5. Open the embedded `dui open --no-open` viewer and verify `/api/comments` GET/POST.
//    Canvas (`<div id="root">`) still checks the inspector DOM. The GPUI WebAssembly
//    viewer (`dui-render-gpui-web` / `#tools`) checks `data-dui-gpui` in headless Chromium.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";

type CommentRecord = {
  id: string;
  projectId: string;
  runId: string;
  author: string;
  body: string;
  status: "open" | "resolved";
  location: {
    kind: string;
    path?: string | null;
    width?: number | null;
    to?: string | null;
  };
};

type CommentList = {
  summary: { total: number; open: number; resolved: number };
  comments: CommentRecord[];
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-comments-check-"));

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
  const appDir = join(stage, "review-app");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  const manifest = join(appDir, "dui.json");

  const run1 = runDui(["run", appDir, manifest], env);
  assert(run1.body.output, JSON.stringify(run1.body));
  const run1Dir = run1.body.output as string;
  assert(run1Dir && existsSync(run1Dir), "first run archive exists");

  // 1. Add comments anchored to screen, cell (width), and transition via CLI and MCP.
  const screenAdded = runDui(
    [
      "comment",
      "add",
      JSON.stringify({
        run: run1Dir,
        target: { kind: "screen", path: "/" },
        author: "alice",
        body: "Clarify header contrast on home screen",
      }),
    ],
    env,
  );
  assert.equal(screenAdded.status, 0, JSON.stringify(screenAdded.body));
  const screenComment = screenAdded.body.comment as CommentRecord;
  assert.equal(screenComment.status, "open");
  assert.equal(screenComment.location.kind, "screen");
  assert.equal(screenComment.location.path, "/");

  const cellAdded = callMcp<{ comment: CommentRecord }>(
    "comment_add",
    {
      run: run1Dir,
      target: { kind: "cell", path: "/", width: 375 },
      author: "bob",
      body: "Mobile CTA wraps at 375px",
    },
    env,
  );
  assert.equal(cellAdded.comment.location.kind, "cell");
  assert.equal(cellAdded.comment.location.width, 375);

  const edgeAdded = runDui(
    [
      "comment",
      "add",
      JSON.stringify({
        run: run1Dir,
        target: { kind: "transition", path: "/", to: "/details" },
        author: "alice",
        body: "Verify navigation transition",
      }),
    ],
    env,
  );
  assert.equal(edgeAdded.status, 0, JSON.stringify(edgeAdded.body));
  const edgeComment = edgeAdded.body.comment as CommentRecord;
  assert.equal(edgeComment.location.kind, "transition");
  assert.equal(edgeComment.location.to, "/details");

  // 2. CLI and MCP list responses must be identical.
  const cliList = runDui(["comment", "list", JSON.stringify({ run: run1Dir })], env);
  assert.equal(cliList.status, 0);
  const mcpList = callMcp<CommentList>("comment_list", { run: run1Dir }, env);
  assert.deepEqual(cliList.body, mcpList);
  assert.equal(mcpList.summary.total, 3);
  assert.equal(mcpList.summary.open, 3);

  // 3. Resolve via MCP, then reopen via CLI.
  const resolved = callMcp<{ comment: CommentRecord }>(
    "comment_resolve",
    { id: cellAdded.comment.id },
    env,
  );
  assert.equal(resolved.comment.status, "resolved");

  const reopened = runDui(["comment", "reopen", cellAdded.comment.id], env);
  assert.equal(reopened.status, 0, JSON.stringify(reopened.body));
  assert.equal(reopened.body.comment.status, "open");

  // 4. Second run on the same project still sees all project comments at the same location.
  const run2 = runDui(["run", appDir, manifest], env);
  assert(run2.body.output, JSON.stringify(run2.body));
  const run2Dir = run2.body.output as string;
  const acrossRuns = callMcp<CommentList>("comment_list", { run: run2Dir, path: "/" }, env);
  assert.equal(acrossRuns.summary.total, 3, "project comments survive across new runs");

  // 5. Embedded `dui open --no-open` viewer serves `/api/comments` and renders in Chrome.
  let gpuiViewer = false;
  const viewer = spawn(binary, ["open", "--no-open", run2Dir], {
    env: { ...process.env, ...env, NO_COLOR: "1" },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let viewerUrl = "";
  let stderr = "";
  const urlReady = new Promise<string>((resolveUrl, rejectUrl) => {
    const timer = setTimeout(
      () => rejectUrl(new Error(`dui open timed out; stderr: ${stderr}`)),
      30_000,
    );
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
    viewer.on("exit", (code) => {
      if (!viewerUrl) {
        clearTimeout(timer);
        rejectUrl(new Error(`dui open exited ${code}: ${stderr}`));
      }
    });
  });

  try {
    viewerUrl = await urlReady;
    const runsRes = await fetch(`${viewerUrl}/archive/runs.json`);
    assert.equal(runsRes.status, 200);
    const runs = (await runsRes.json()) as { key: string; projectId: string }[];
    assert(runs.length >= 1, "viewer exposes run");

    const apiListRes = await fetch(
      `${viewerUrl}/api/comments?projectId=${encodeURIComponent(runs[0]!.projectId)}&path=%2F`,
    );
    assert.equal(apiListRes.status, 200);
    const apiList = (await apiListRes.json()) as CommentList;
    assert.equal(apiList.summary.total, 3);

    const apiAddRes = await fetch(`${viewerUrl}/api/comments`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        op: "add",
        run: runs[0]!.key,
        target: { kind: "screen", path: "/" },
        author: "viewer-user",
        body: "Posted from viewer API",
      }),
    });
    assert.equal(apiAddRes.status, 200);
    const apiAdded = (await apiAddRes.json()) as { comment: CommentRecord };
    assert.equal(apiAdded.comment.body, "Posted from viewer API");

    const graphJson = JSON.parse(readFileSync(join(run2Dir, "graph.json"), "utf8")) as {
      overview?: { path?: string }[];
    };
    const rootScreenPath = graphJson.overview?.[0]?.path ?? "/";
    const detailUrl = `${viewerUrl}/?run=${encodeURIComponent(runs[0]!.key)}&screen=${encodeURIComponent(`route:${rootScreenPath}`)}&uiLang=en`;
    const indexRes = await fetch(`${viewerUrl}/`);
    assert.equal(indexRes.status, 200);
    gpuiViewer = isGpuiViewerDocument(await indexRes.text());
    if (gpuiViewer) {
      await withGpuiViewer(detailUrl, async (session) => {
        await session.waitUntil("gpui ready", (state) => state.renderer === "gpui");
        const how = await session.evaluate(`(() => {
          if (typeof window.__duiGpuiDispatch === "function") {
            window.__duiGpuiDispatch("tab", "comments");
            return "dispatch";
          }
          document.querySelector("textarea")?.focus();
          return "key";
        })()`);
        if (how !== "dispatch") {
          await session.call("Input.dispatchKeyEvent", {
            type: "keyDown",
            key: "3",
            code: "Digit3",
            text: "3",
            windowsVirtualKeyCode: 51,
          });
          await session.call("Input.dispatchKeyEvent", {
            type: "keyUp",
            key: "3",
            code: "Digit3",
            windowsVirtualKeyCode: 51,
          });
        }
        const state = await session.waitUntil(
          "comments tab",
          (s) => s.tab === "comments" && (s.commentCount ?? 0) >= 1 && (s.openComments ?? 0) >= 1,
        );
        assert.equal(state.tab, "comments");
        assert(state.commentCount !== undefined && state.commentCount >= 1);
        assert(state.openComments !== undefined && state.openComments >= 1);
        assert.deepEqual(session.consoleErrors, []);
        assert.deepEqual(session.httpErrors, []);
      });
    } else {
      // Canvas inspector: the posted comment text is in the React DOM.
      const chrome = spawnSync(
        chromeExecutable(),
        [
          "--headless=new",
          "--use-mock-keychain",
          "--password-store=basic",
          "--disable-gpu",
          "--no-sandbox",
          "--virtual-time-budget=6000",
          "--dump-dom",
          detailUrl,
        ],
        { encoding: "utf8", timeout: 30_000 },
      );
      assert.equal(chrome.status, 0, chrome.stderr);
      assert(
        chrome.stdout.includes("Clarify header contrast on home screen") &&
          chrome.stdout.includes("Posted from viewer API"),
        "viewer DOM renders review comments from SQLite",
      );
    }
  } finally {
    viewer.kill("SIGTERM");
  }

  console.log(
    JSON.stringify({
      ok: true,
      comments: 4,
      cliMcpParity: true,
      crossRunPersistence: true,
      viewerVerified: true,
      ...(gpuiViewer ? { viewer: "gpui-wasm" } : {}),
    }),
  );
} finally {
  rmSync(stage, { recursive: true, force: true });
}
