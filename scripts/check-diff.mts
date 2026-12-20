// Verify capture diff (#11):
// 1. Two captures of the same commit produce an empty diff (CLI and MCP agree identically).
// 2. Changing one component shows only dependent cells with changed source files and a pixel-diff overlay.
// 3. Unrenderable / unverified cells show a status change and no pixel diff.
// 4. The viewer lists the exact same changed cells as CLI/MCP.
//    The default is apps/canvas/preview.mts. Set DUI_GPUI_WEB_DIR (or DUI_VIEWER=gpui
//    with a built Trunk bundle) to serve the GPUI WebAssembly viewer from `dui open --no-open`
//    and read `data-dui-gpui` instead. An unset DUI_GPUI_WEB_DIR keeps the canvas path.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

type DiffCell = {
  kind: "added" | "removed" | "changed";
  path: string;
  state: string;
  width: number;
  changedFiles: string[];
  statusChange?: { from: string; to: string; fromReason?: string; toReason?: string };
  pixelDiff?: {
    diffPixels: number;
    totalPixels: number;
    diffRatio: number;
    width: number;
    height: number;
    changedBounds?: { x: number; y: number; width: number; height: number };
    overlayImage?: string;
  };
};

type DiffReport = {
  summary: {
    totalChanged: number;
    added: number;
    removed: number;
    changed: number;
    unchanged: number;
    screensAffected: number;
  };
  screens: { path: string; cells: DiffCell[] }[];
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-diff-check-"));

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

type GpuiProbe = {
  ready?: boolean;
  error?: string | null;
  tab?: string;
  cards?: number;
  visible?: number;
  painted?: number;
  hasDiff?: boolean;
  diffSummary?: {
    totalChanged?: number;
    changed?: number;
    unchanged?: number;
    added?: number;
    removed?: number;
    screensAffected?: number;
  } | null;
  selection?: { route?: string; source?: string; text?: string; name?: string } | null;
  activeProject?: string;
};

type CdpReply = {
  result?: { value?: unknown };
  exceptionDetails?: { text?: string; exception?: { description?: string } };
  data?: string;
};

// GPUI is opt-in. DUI_VIEWER=canvas always keeps the canvas preview, even when a
// Trunk directory is present. A leftover target/web bundle does not change CI
// unless DUI_GPUI_WEB_DIR is set or DUI_VIEWER explicitly selects GPUI.
function gpuiWebDir(): string | undefined {
  if (process.env.DUI_VIEWER === "canvas") return undefined;
  const explicit = process.env.DUI_GPUI_WEB_DIR?.trim();
  if (explicit) return gpuiBundle(resolve(explicit));
  const viewer = process.env.DUI_VIEWER?.trim();
  if (!viewer || viewer === "canvas") return undefined;
  const bundled = join(root, "adapters/render-gpui/target/web");
  if (!existsSync(join(bundled, "index.html"))) return undefined;
  return gpuiBundle(bundled);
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

function runKey(dir: string): string {
  return createHash("sha256").update(realpathSync(dir)).digest("hex");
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

function spawnGpuiOpen(webDir: string, home: string, runDirs: string[]) {
  return spawn(binary, ["open", "--no-open", "--viewer", "gpui", ...runDirs], {
    env: {
      ...process.env,
      HOME: home,
      DUI_GPUI_WEB_DIR: webDir,
      DUI_VIEWER: "gpui",
      NO_COLOR: "1",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
}

async function withGpuiChrome<T>(
  origin: string,
  run: (page: {
    call: (method: string, params?: Record<string, unknown>) => Promise<CdpReply>;
    errors: string[];
    requests: string[];
  }) => Promise<T>,
): Promise<T> {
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
  try {
    const endpoint = await new Promise<URL>((resolveUrl, rejectUrl) => {
      let stderr = "";
      const timer = setTimeout(
        () => rejectUrl(new Error(`timed out starting DevTools\n${stderr}`)),
        30_000,
      );
      chrome.once("error", (error) => {
        clearTimeout(timer);
        rejectUrl(error);
      });
      chrome.once("close", (code, signal) => {
        clearTimeout(timer);
        rejectUrl(new Error(`Chrome exited (${signal ?? code})\n${stderr}`));
      });
      chrome.stderr?.on("data", (chunk: Buffer | string) => {
        const line = chunk.toString();
        stderr = (stderr + line).slice(-4096);
        const match = stderr.match(/DevTools listening on (ws:\/\/\S+)/);
        if (match?.[1]) {
          clearTimeout(timer);
          resolveUrl(new URL(match[1]));
        }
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
      const msg = JSON.parse(String(ev.data)) as {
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

async function gpuiValue<T>(
  call: (method: string, params?: Record<string, unknown>) => Promise<CdpReply>,
  expression: string,
): Promise<T> {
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

async function readGpuiProbe(
  url: string,
  ready: (state: GpuiProbe) => boolean,
  after?: (
    page: {
      call: (method: string, params?: Record<string, unknown>) => Promise<CdpReply>;
      errors: string[];
      requests: string[];
    },
    state: GpuiProbe,
  ) => Promise<void>,
): Promise<{ state: GpuiProbe; requests: string[] }> {
  return withGpuiChrome(new URL(url).origin, async (page) => {
    await page.call("Page.navigate", { url });
    const deadline = Date.now() + 60_000;
    let state: GpuiProbe = {};
    while (Date.now() < deadline) {
      await new Promise((r) => setTimeout(r, 100));
      assert.deepEqual(page.errors, [], page.errors.join("\n"));
      state = await gpuiValue<GpuiProbe>(
        page.call,
        'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
      );
      if (typeof state.error === "string" && state.error.length > 0) throw new Error(state.error);
      if (state.ready === true && ready(state)) {
        if (after) await after(page, state);
        assert.deepEqual(page.errors, [], page.errors.join("\n"));
        return { state, requests: page.requests };
      }
    }
    throw new Error(`GPUI viewer timed out: ${JSON.stringify(state).slice(0, 800)}`);
  });
}

function runDui(args: string[], envExtra: Record<string, string>) {
  const res = spawnSync(binary, args, {
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert(res.stdout.trim().length > 0, `empty stdout for ${args.join(" ")}: ${res.stderr}`);
  return { status: res.status ?? 1, body: JSON.parse(res.stdout) };
}

function callMcpDiff(
  before: string,
  after: string,
  envExtra: Record<string, string>,
  overlayDir?: string,
): DiffReport {
  const payload =
    JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: {
        name: "diff",
        arguments: overlayDir ? { before, after, overlayDir } : { before, after },
      },
    }) + "\n";
  const res = spawnSync(binary, ["mcp"], {
    input: payload,
    env: { ...process.env, ...envExtra },
    encoding: "utf8",
  });
  assert.equal(res.status, 0, `mcp exited ${res.status}: ${res.stderr}`);
  const rpc = JSON.parse(res.stdout.trim()) as {
    result: { isError: boolean; content: { text: string }[] };
  };
  assert.equal(rpc.result.isError, false);
  return JSON.parse(rpc.result.content[0]!.text) as DiffReport;
}

try {
  const home = join(stage, "home");
  const baseEnv = { HOME: home };
  const appDir = join(stage, "multi");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");

  writeFileSync(
    join(appDir, "SharedBadge.tsx"),
    'export function SharedBadge() { return <span data-testid="badge">v1</span>; }\n',
  );
  writeFileSync(
    join(appDir, "Catalog.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Catalog() { return <main data-testid="catalog" style={{ padding: "24px", fontFamily: "sans-serif" }}><h1>Catalog</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "Settings.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Settings() { return <main data-testid="settings" style={{ padding: "24px", fontFamily: "sans-serif" }}><h1>Settings</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { createRoot } from "react-dom/client";',
      'import { Catalog } from "./Catalog";',
      'import { Settings } from "./Settings";',
      "function App() {",
      '  return window.location.pathname === "/settings" ? <Settings /> : <Catalog />;',
      "}",
      'createRoot(document.getElementById("app")!).render(<App />);',
      "",
    ].join("\n"),
  );
  writeFileSync(
    join(appDir, "dui.json"),
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/catalog",
        sourceFile: "Catalog.tsx",
        widths: [375],
        readySelector: "[data-testid=catalog]",
        scenarios: [
          {
            path: "/settings",
            sourceFile: "Settings.tsx",
            readySelector: "[data-testid=settings]",
          },
        ],
      },
      null,
      2,
    ),
  );

  // Capture 1 & 2 on the exact same commit.
  const run1 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run1.status, 0);
  const run1Dir = (run1.body as { output: string }).output;

  const run2 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run2.status, 0);
  const run2Dir = (run2.body as { output: string }).output;

  // AC 1: Two captures of the same commit show an empty diff, and CLI/MCP match identically.
  const sameCli = runDui(["diff", run1Dir, run2Dir], baseEnv);
  assert.equal(sameCli.status, 0);
  const sameCliDiff = sameCli.body as DiffReport;
  const sameMcpDiff = callMcpDiff(run1Dir, run2Dir, baseEnv);
  assert.deepEqual(sameCliDiff, sameMcpDiff);
  assert.equal(sameCliDiff.summary.totalChanged, 0);
  assert.equal(sameCliDiff.summary.unchanged, 2);
  assert.deepEqual(sameCliDiff.screens, []);

  // Edit only Catalog.tsx and capture run 3.
  writeFileSync(
    join(appDir, "Catalog.tsx"),
    [
      'import { SharedBadge } from "./SharedBadge";',
      'export function Catalog() { return <main data-testid="catalog" style={{ padding: "24px", fontFamily: "sans-serif", background: "#111", color: "#fff" }}><h1>Catalog Updated</h1><SharedBadge /></main>; }',
      "",
    ].join("\n"),
  );
  const run3 = runDui(["run", appDir, join(appDir, "dui.json")], baseEnv);
  assert.equal(run3.status, 0);
  const run3Dir = (run3.body as { output: string }).output;

  // AC 2: Changing one component shows only the dependent cell, changed files, and pixel-diff overlay.
  const overlayDir = join(stage, "overlays");
  const changedCli = runDui(["diff", run1Dir, run3Dir, "--overlay-dir", overlayDir], baseEnv);
  assert.equal(changedCli.status, 0);
  const changedCliDiff = changedCli.body as DiffReport;
  const changedMcpDiff = callMcpDiff(run1Dir, run3Dir, baseEnv, overlayDir);
  assert.deepEqual(changedCliDiff, changedMcpDiff);
  assert.equal(changedCliDiff.summary.totalChanged, 1);
  assert.equal(changedCliDiff.summary.changed, 1);
  assert.equal(changedCliDiff.summary.unchanged, 1);
  assert.equal(changedCliDiff.screens.length, 1);
  assert.equal(changedCliDiff.screens[0]?.path, "/catalog");
  const changedCell = changedCliDiff.screens[0]!.cells[0]!;
  assert.equal(changedCell.kind, "changed");
  assert.deepEqual(changedCell.changedFiles, ["Catalog.tsx"]);
  assert(changedCell.pixelDiff && changedCell.pixelDiff.diffPixels > 0);
  assert(changedCell.pixelDiff.changedBounds);
  assert(changedCell.pixelDiff.overlayImage);
  const overlayPng = readFileSync(join(overlayDir, changedCell.pixelDiff.overlayImage));
  assert.deepEqual(overlayPng.subarray(0, 8), Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]));

  // Status-change check: unrenderable cell shows statusChange and no pixelDiff.
  const brokenDir = join(stage, "broken-run");
  mkdirSync(brokenDir, { recursive: true });
  const baseReport = JSON.parse(readFileSync(join(run1Dir, "report.json"), "utf8")) as {
    cells: Record<string, unknown>[];
  };
  const brokenReport = structuredClone(baseReport);
  brokenReport.cells[0] = {
    ...brokenReport.cells[0],
    status: "unrenderable",
    reason: "no-render-env",
    image: null,
  };
  writeFileSync(join(brokenDir, "report.json"), JSON.stringify(brokenReport));
  const statusDiff = runDui(["diff", run1Dir, brokenDir], baseEnv).body as DiffReport;
  assert.equal(statusDiff.summary.totalChanged, 1);
  const brokenCell = statusDiff.screens[0]!.cells[0]!;
  assert.equal(brokenCell.pixelDiff, undefined);
  assert.equal(brokenCell.statusChange?.from, "verified");
  assert.equal(brokenCell.statusChange?.to, "unrenderable");
  assert.equal(brokenCell.statusChange?.toReason, "no-render-env");

  // AC 3: Viewer and CLI/MCP JSON list the exact same changed cells in real Chrome.
  const webDir = gpuiWebDir();
  if (webDir) {
    await verifyDiffOnGpui({
      webDir,
      home,
      run1Dir,
      run2Dir,
      run3Dir,
      sameCliDiff,
      changedCliDiff,
      changedCell,
      brokenCell,
    });
  } else {
    execFileSync("npm", ["--prefix", join(root, "apps/canvas"), "run", "build"], {
      stdio: "pipe",
    });
    const server = spawn(
      process.execPath,
      [join(root, "apps/canvas/preview.mts"), run1Dir, run2Dir, run3Dir],
      {
        env: { ...process.env, HOME: home, PORT: "0", NO_COLOR: "1" },
        stdio: ["ignore", "pipe", "pipe"],
      },
    );
    try {
      const ansiPattern = new RegExp(`${String.fromCharCode(0x1b)}\\[[0-9;]*m`, "g");
      const url = await new Promise<string>((resolveUrl, rejectUrl) => {
        let buf = "";
        let errBuf = "";
        const timer = setTimeout(() => {
          rejectUrl(new Error(`timed out waiting for preview URL: ${buf}\n${errBuf}`));
        }, 30_000);
        server.stdout.on("data", (chunk) => {
          buf += chunk.toString();
          const plain = buf.replaceAll(ansiPattern, "");
          const match = plain.match(/http:\/\/127\.0\.0\.1:\d+/);
          if (match) {
            clearTimeout(timer);
            resolveUrl(match[0]);
          }
        });
        server.stderr.on("data", (chunk) => {
          errBuf += chunk.toString();
        });
        server.on("exit", (code) => {
          clearTimeout(timer);
          rejectUrl(new Error(`preview exited early (${code}): ${errBuf}`));
        });
      });

      const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
      assert.equal(runs.length, 3);
      const [key1, key2, key3] = runs.map((r) => r.key) as [string, string, string];

      const apiSame = (await (
        await fetch(`${url}/api/diff?before=${key1}&after=${key2}`)
      ).json()) as DiffReport;
      assert.deepEqual(apiSame.summary, sameCliDiff.summary);
      assert.deepEqual(apiSame.screens, sameCliDiff.screens);

      const apiChanged = (await (
        await fetch(`${url}/api/diff?before=${key1}&after=${key3}`)
      ).json()) as DiffReport;
      assert.deepEqual(apiChanged.summary, changedCliDiff.summary);
      assert.deepEqual(
        apiChanged.screens.map((s) => ({
          path: s.path,
          cells: s.cells.map((c) => ({
            kind: c.kind,
            state: c.state,
            width: c.width,
            changedFiles: c.changedFiles,
          })),
        })),
        changedCliDiff.screens.map((s) => ({
          path: s.path,
          cells: s.cells.map((c) => ({
            kind: c.kind,
            state: c.state,
            width: c.width,
            changedFiles: c.changedFiles,
          })),
        })),
      );

      const overlayRes = await fetch(
        `${url}/api/diff/overlay?before=${key1}&after=${key3}&file=${changedCell.pixelDiff.overlayImage}`,
      );
      assert.equal(overlayRes.status, 200);
      assert.equal(overlayRes.headers.get("content-type"), "image/png");

      const chrome = chromeExecutable();
      const emptyDom = execFileSync(
        chrome,
        [
          "--headless=new",
          "--use-mock-keychain",
          "--password-store=basic",
          "--disable-gpu",
          "--no-sandbox",
          "--virtual-time-budget=3000",
          "--dump-dom",
          `${url}/?view=diff&before=${encodeURIComponent(key1)}&after=${encodeURIComponent(key2)}`,
        ],
        { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 30_000 },
      );
      assert(
        emptyDom.includes('data-diff-empty="true"'),
        "expected empty diff state in viewer DOM",
      );

      const changedDom = execFileSync(
        chrome,
        [
          "--headless=new",
          "--use-mock-keychain",
          "--password-store=basic",
          "--disable-gpu",
          "--no-sandbox",
          "--virtual-time-budget=3000",
          "--dump-dom",
          `${url}/?view=diff&before=${encodeURIComponent(key1)}&after=${encodeURIComponent(key3)}`,
        ],
        { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 30_000 },
      );
      assert(
        changedDom.includes('data-diff-screen="/catalog"'),
        "expected /catalog changed cell in viewer DOM",
      );
      assert(
        !changedDom.includes('data-diff-screen="/settings"'),
        "unchanged /settings cell must stay hidden in viewer DOM",
      );
      assert(
        !changedDom.includes("Catalog.tsx"),
        "human visual diff DOM should not show source code file chips",
      );
      assert(changedDom.includes("/api/diff/overlay"), "expected pixel diff overlay in viewer DOM");

      console.log(
        JSON.stringify({
          sameCommitEmptyDiff: sameCliDiff.summary,
          singleComponentDiff: {
            summary: changedCliDiff.summary,
            screen: changedCell.path,
            changedFiles: changedCell.changedFiles,
            pixelDiff: changedCell.pixelDiff,
          },
          statusChangeNoPixelDiff: brokenCell.statusChange,
          viewerMatchesCliMcp: true,
        }),
      );
    } finally {
      server.kill();
    }
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}

async function verifyDiffOnGpui(input: {
  webDir: string;
  home: string;
  run1Dir: string;
  run2Dir: string;
  run3Dir: string;
  sameCliDiff: DiffReport;
  changedCliDiff: DiffReport;
  changedCell: DiffCell;
  brokenCell: DiffCell;
}) {
  const server = spawnGpuiOpen(input.webDir, input.home, [
    input.run1Dir,
    input.run2Dir,
    input.run3Dir,
  ]);
  try {
    const url = await waitForServerUrl(server);
    const runs = (await (await fetch(`${url}/archive/runs.json`)).json()) as { key: string }[];
    assert.equal(runs.length, 3);
    const key1 = runKey(input.run1Dir);
    const key2 = runKey(input.run2Dir);
    const key3 = runKey(input.run3Dir);
    const listed = new Set(runs.map((run) => run.key));
    assert.deepEqual(
      [key1, key2, key3].filter((key) => !listed.has(key)),
      [],
      `run keys missing from /archive/runs.json: ${[...listed].join(",")}`,
    );

    const apiSame = (await (
      await fetch(`${url}/api/diff?before=${key1}&after=${key2}`)
    ).json()) as DiffReport;
    assert.deepEqual(apiSame.summary, input.sameCliDiff.summary);
    assert.deepEqual(apiSame.screens, input.sameCliDiff.screens);

    const apiChanged = (await (
      await fetch(`${url}/api/diff?before=${key1}&after=${key3}`)
    ).json()) as DiffReport;
    assert.deepEqual(apiChanged.summary, input.changedCliDiff.summary);
    assert.deepEqual(
      apiChanged.screens.map((screen) => ({
        path: screen.path,
        cells: screen.cells.map((cell) => ({
          kind: cell.kind,
          state: cell.state,
          width: cell.width,
          changedFiles: cell.changedFiles,
        })),
      })),
      input.changedCliDiff.screens.map((screen) => ({
        path: screen.path,
        cells: screen.cells.map((cell) => ({
          kind: cell.kind,
          state: cell.state,
          width: cell.width,
          changedFiles: cell.changedFiles,
        })),
      })),
    );

    const overlayName = input.changedCell.pixelDiff?.overlayImage;
    assert.ok(overlayName, "changed cell is missing its pixel-diff overlay");
    const overlayRes = await fetch(
      `${url}/api/diff/overlay?before=${key1}&after=${key3}&file=${overlayName}`,
    );
    assert.equal(overlayRes.status, 200);
    assert.equal(overlayRes.headers.get("content-type"), "image/png");

    const page = new URL(url);
    page.searchParams.set("run", key3);
    page.searchParams.set("compare", key1);
    page.searchParams.set("view", "compare");
    const { state, requests } = await readGpuiProbe(
      page.href,
      (probe) =>
        probe.tab === "diff" &&
        probe.hasDiff === true &&
        probe.diffSummary?.totalChanged === input.changedCliDiff.summary.totalChanged &&
        Boolean(probe.selection?.route),
    );
    assert.equal(state.ready, true);
    assert.equal(state.tab, "diff");
    assert.equal(state.hasDiff, true);
    assert.equal(state.activeProject, key3);
    assert.equal(state.diffSummary?.totalChanged, input.changedCliDiff.summary.totalChanged);
    assert.equal(state.diffSummary?.changed, input.changedCliDiff.summary.changed);
    assert.equal(state.diffSummary?.screensAffected, input.changedCliDiff.summary.screensAffected);
    assert.ok(state.selection?.route, "diff entries did not select a screen");
    const liveDiff = `/api/diff?before=${key1}&after=${key3}&pixels=0`;
    assert.ok(
      requests.includes(liveDiff),
      `diff entries were not loaded (${liveDiff}); saw ${requests.filter((path) => path.includes("/api/diff")).join(" ")}`,
    );

    console.log(
      JSON.stringify({
        sameCommitEmptyDiff: input.sameCliDiff.summary,
        singleComponentDiff: {
          summary: input.changedCliDiff.summary,
          screen: input.changedCell.path,
          changedFiles: input.changedCell.changedFiles,
          pixelDiff: input.changedCell.pixelDiff,
        },
        statusChangeNoPixelDiff: input.brokenCell.statusChange,
        viewerMatchesCliMcp: true,
        viewer: "gpui",
        gpui: {
          ready: state.ready,
          tab: state.tab,
          hasDiff: state.hasDiff,
          diffSummary: state.diffSummary,
          route: state.selection?.route,
        },
      }),
    );
  } finally {
    server.kill();
  }
}
