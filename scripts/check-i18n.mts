// Verify multi-locale capture (screen × state × width × locale), missing translation key
// detection, text overflow flagging with cell + selector, RTL mismatch detection, and
// viewer language switching (en / zh-CN / ko).
// The default viewer is apps/canvas/preview.mts. Set DUI_GPUI_WEB_DIR (or DUI_VIEWER=gpui
// with a built Trunk bundle) to serve the GPUI WebAssembly viewer from `dui open --no-open`
// and read `data-dui-gpui` instead. An unset DUI_GPUI_WEB_DIR keeps the canvas path.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

type LocaleOverflow = {
  selector: string;
  text: string;
  scrollWidth: number;
  clientWidth: number;
};

type LocaleAudit = {
  locale: string;
  missingKeys: string[];
  overflows: LocaleOverflow[];
  rtlExpected: boolean;
  documentDir: string;
  rtlMismatch: { expected: string; observed: string } | null;
};

type I18nReport = {
  cells: {
    locale?: string;
    width: number;
    status: string;
    localeAudit?: LocaleAudit;
  }[];
  locales: Record<
    string,
    {
      cells: number;
      verified: number;
      unverified: number;
      unrenderable: number;
      missingKeys: string[];
      overflowCount: number;
      rtlMismatches: number;
    }
  >;
};

const root = resolve(import.meta.dirname, "..");
const template = join(root, "fixtures/toggle");
const binary = resolve(process.argv[2] ?? join(root, "target/debug/dui"));
const stage = mkdtempSync(join(tmpdir(), "dui-i18n-check-"));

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
  ready: (
    state: GpuiProbe,
    call: (method: string, params?: Record<string, unknown>) => Promise<CdpReply>,
  ) => boolean | Promise<boolean>,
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
      if (state.ready === true && (await ready(state, page.call))) {
        assert.deepEqual(page.errors, [], page.errors.join("\n"));
        return { state, requests: page.requests };
      }
    }
    throw new Error(`GPUI viewer timed out: ${JSON.stringify(state).slice(0, 800)}`);
  });
}

try {
  const appDir = join(stage, "app");
  const homeDir = join(stage, "home");
  cpSync(template, appDir, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(join(template, "node_modules"), join(appDir, "node_modules"), "dir");
  mkdirSync(join(appDir, "locales"), { recursive: true });

  writeFileSync(
    join(appDir, "locales", "en.json"),
    JSON.stringify({
      title: "Settings",
      subtitle: "Manage preferences",
      action: "Save",
    }),
  );
  writeFileSync(
    join(appDir, "locales", "de.json"),
    JSON.stringify({
      title: "Einstellungen",
      // Intentionally omit `subtitle` to test missing-key reporting in `de` only.
      action: "Einstellungen speichern und synchronisieren",
    }),
  );
  writeFileSync(
    join(appDir, "locales", "ar.json"),
    JSON.stringify({
      title: "الإعدادات",
      subtitle: "إدارة التفضيلات",
      action: "حفظ",
    }),
  );

  writeFileSync(
    join(appDir, "main.tsx"),
    [
      'import { createRoot } from "react-dom/client";',
      'import en from "./locales/en.json";',
      'import de from "./locales/de.json";',
      'import ar from "./locales/ar.json";',
      "",
      "const catalogs: Record<string, Record<string, string>> = { en, de, ar };",
      "const active = (navigator.language || 'en').split('-')[0];",
      "const msgs = catalogs[active] ?? en;",
      "",
      "function Settings() {",
      "  return (",
      '    <main data-testid="settings-screen" style={{ fontFamily: "sans-serif", padding: "16px" }}>',
      "      <h1>{msgs.title}</h1>",
      '      <p data-testid="subtitle">{msgs.subtitle ?? "missing"}</p>',
      "      <button",
      '        type="button"',
      '        data-testid="save-action"',
      '        style={{ width: "100px", overflow: "hidden", whiteSpace: "nowrap", display: "block" }}',
      "      >",
      "        {msgs.action}",
      "      </button>",
      "    </main>",
      "  );",
      "}",
      'createRoot(document.getElementById("app")!).render(<Settings />);',
    ].join("\n"),
  );

  writeFileSync(
    join(appDir, "dui.json"),
    JSON.stringify(
      {
        tsconfig: "tsconfig.json",
        path: "/",
        widths: [375],
        locales: ["en", "de", "ar"],
        readySelector: "[data-testid=settings-screen]",
      },
      null,
      2,
    ),
  );

  const runOut = join(stage, "run-out");
  const res = spawnSync(binary, ["run", appDir, join(appDir, "dui.json"), runOut], {
    env: { ...process.env, HOME: homeDir },
    encoding: "utf8",
  });
  assert.equal(res.status, 0, `dui run failed (${res.status}): ${res.stdout}\n${res.stderr}`);
  const report = JSON.parse(readFileSync(join(runOut, "report.json"), "utf8")) as I18nReport;

  // AC 1: Produces cells for each configured locale and groups report.locales by locale.
  assert.deepEqual(Object.keys(report.locales).sort(), ["ar", "de", "en"]);
  assert.equal(report.locales.en.cells, 1);
  assert.equal(report.locales.de.cells, 1);
  assert.equal(report.locales.ar.cells, 1);

  // AC 2: Missing key `subtitle` is reported for `de` only.
  assert.deepEqual(report.locales.en.missingKeys, []);
  assert.deepEqual(report.locales.de.missingKeys, ["subtitle"]);
  assert.deepEqual(report.locales.ar.missingKeys, []);

  // AC 3: Text overflow in `de` is flagged with the cell and selector `[data-testid="save-action"]`.
  const enCell = report.cells.find((c) => c.locale === "en");
  const deCell = report.cells.find((c) => c.locale === "de");
  const arCell = report.cells.find((c) => c.locale === "ar");
  assert(enCell && deCell && arCell);
  assert.equal(enCell.localeAudit?.overflows.length, 0);
  assert.equal(report.locales.en.overflowCount, 0);
  assert(
    deCell.localeAudit?.overflows.some((o) => o.selector === '[data-testid="save-action"]'),
    `expected overflow on [data-testid="save-action"], got ${JSON.stringify(deCell.localeAudit)}`,
  );
  assert(report.locales.de.overflowCount >= 1);
  // RTL mismatch detected on `ar` rendered as LTR.
  assert.equal(arCell.localeAudit?.rtlMismatch?.expected, "rtl");
  assert.equal(arCell.localeAudit?.rtlMismatch?.observed, "ltr");
  assert.equal(report.locales.ar.rtlMismatches, 1);

  // AC 4: Viewer switches its own UI language across en, zh-CN, and ko in real Chrome.
  // The GPUI viewer has no canvas language menu; it must load this run's screen model.
  const webDir = gpuiWebDir();
  if (webDir) {
    await verifyLocalesOnGpui(webDir, homeDir, runOut, report, deCell);
  } else {
    execFileSync("npm", ["--prefix", join(root, "apps/canvas"), "run", "build"], {
      stdio: "pipe",
    });
    const server = spawn(process.execPath, [join(root, "apps/canvas/preview.mts"), runOut], {
      env: { ...process.env, HOME: homeDir, PORT: "0", NO_COLOR: "1" },
      stdio: ["ignore", "pipe", "pipe"],
    });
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

      const chrome = chromeExecutable();
      const expectedArchiveLabel: Record<string, string> = {
        en: "Archive",
        "zh-CN": "归档",
        ko: "아카이브",
      };
      for (const [uiLang, expectedLabel] of Object.entries(expectedArchiveLabel)) {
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
            `${url}/?screen=route%3A%2F&uiLang=${encodeURIComponent(uiLang)}`,
          ],
          { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 30_000 },
        );
        assert(
          dom.includes(`lang="${uiLang}"`),
          `expected html lang="${uiLang}" in rendered viewer DOM`,
        );
        assert(
          dom.includes(expectedLabel),
          `expected viewer label "${expectedLabel}" for uiLang=${uiLang}`,
        );
      }

      console.log(
        JSON.stringify({
          locales: report.locales,
          deOverflowSelector: deCell.localeAudit?.overflows[0]?.selector ?? null,
          viewerLanguagesVerified: ["en", "zh-CN", "ko"],
        }),
      );
    } finally {
      server.kill();
    }
  }
} finally {
  rmSync(stage, { recursive: true, force: true });
}

// `dui map` writes source-model.json. `dui run` writes the screen index in graph.json
// and the locale audit in report.locales, with no separate source model file.
function localeScreenModel(
  runOut: string,
  report: I18nReport,
): { name: string; route: string; fromSource: boolean } {
  const sourceName = ["expanded-model.json", "source-model.json"].find((name) =>
    existsSync(join(runOut, name)),
  );
  if (sourceName) {
    const modelText = readFileSync(join(runOut, sourceName), "utf8");
    assert.match(modelText, /locales\/(?:en|de|ar)\.json/);
    assert.match(modelText, /"screens"/);
    return { name: sourceName, route: "/", fromSource: true };
  }
  const graph = JSON.parse(readFileSync(join(runOut, "graph.json"), "utf8")) as {
    nodes?: { kind?: string; label?: string }[];
  };
  const screens = (graph.nodes ?? []).filter((node) => node.kind === "screen" && node.label);
  assert.ok(screens.length >= 1, "capture graph has no screen");
  assert.deepEqual(Object.keys(report.locales).sort(), ["ar", "de", "en"]);
  return { name: "graph.json", route: screens[0]?.label ?? "/", fromSource: false };
}

async function verifyLocalesOnGpui(
  webDir: string,
  homeDir: string,
  runOut: string,
  report: I18nReport,
  deCell: I18nReport["cells"][number],
) {
  const model = localeScreenModel(runOut, report);
  const server = spawnGpuiOpen(webDir, homeDir, [runOut]);
  try {
    const url = await waitForServerUrl(server);
    let ticks = 0;
    const { state, requests } = await readGpuiProbe(url, async (probe, call) => {
      if ((probe.cards ?? 0) < 1) return false;
      if (
        probe.selection?.route === model.route &&
        (!model.fromSource || Boolean(probe.selection?.source))
      ) {
        return true;
      }
      // Inspect opens on the map. ArrowRight selects the first screen. One card
      // wraps, so a repeated key stays on that screen if the first press was early.
      ticks += 1;
      if (ticks % 5 === 1) {
        await call("Runtime.evaluate", {
          expression: 'document.querySelector("textarea")?.focus()',
          returnByValue: true,
        });
        await call("Input.dispatchKeyEvent", {
          type: "keyDown",
          key: "ArrowRight",
          code: "ArrowRight",
          windowsVirtualKeyCode: 39,
        });
        await call("Input.dispatchKeyEvent", {
          type: "keyUp",
          key: "ArrowRight",
          code: "ArrowRight",
          windowsVirtualKeyCode: 39,
        });
      }
      return false;
    });
    assert.equal(state.ready, true);
    assert.ok((state.cards ?? 0) >= 1, JSON.stringify(state));
    assert.equal(state.selection?.route, model.route, "screen model did not load the route");
    if (model.fromSource) {
      assert.ok(state.selection?.source, "screen model source was not loaded");
    }
    assert.ok(
      requests.some((path) => path.includes(model.name)),
      `locale screen model ${model.name} was not requested: ${requests.join(" ")}`,
    );
    console.log(
      JSON.stringify({
        locales: report.locales,
        deOverflowSelector: deCell.localeAudit?.overflows[0]?.selector ?? null,
        viewer: "gpui",
        gpui: {
          ready: state.ready,
          cards: state.cards,
          route: state.selection?.route,
          source: state.selection?.source,
          model: model.name,
        },
      }),
    );
  } finally {
    server.kill();
  }
}
