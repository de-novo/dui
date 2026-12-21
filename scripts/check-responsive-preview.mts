// Exercise the public card and the same live renderer while changing the app's breakpoints.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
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
import { inflateSync } from "node:zlib";
import { findChrome, withChromiumPage } from "./chromium-page.mts";

const binary = resolve(process.env.DUI_BIN ?? "target/debug/dui");
const root = mkdtempSync(join(tmpdir(), "dui-responsive-"));
const project = join(root, "project");
const env = { ...process.env, HOME: root };
type Layout = {
  width: number;
  height: number;
  scrollHeight: number;
  path: string;
  fields: { id: number; value: string }[];
  containers: { id: number; width: number }[];
  renderTree: { id: string; rect: { x: number; y: number; width: number; height: number } }[];
};
// Execute inside the viewer tab. The live frame dimensions must change after using its form.
async function checkDialog() {
  async function until<T>(read: () => T | undefined | null | false): Promise<T> {
    const end = performance.now() + 30000;
    while (performance.now() < end) {
      const value = read();
      if (value) return value;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error(
      "Timed out waiting for the responsive preview: " + document.body.innerText.slice(-400),
    );
  }
  const trigger = await until(() =>
    Array.from(document.querySelectorAll("button")).find(
      (b) => b.textContent === "Responsive preview",
    ),
  );
  trigger.click();
  const image = () => document.querySelector<HTMLImageElement>(".responsive-frame");
  await until(() => image()?.naturalWidth);
  const input = document.querySelector<HTMLInputElement>('input[name="width"]')!;
  const desired = Number(input.value) + 17;
  input.value = String(desired);
  input.form!.requestSubmit();
  await until(() => image()?.naturalWidth === desired);
  const dialog = document.querySelector('[role="dialog"]')!;
  if (document.documentElement.scrollWidth > innerWidth) throw Error("horizontal overflow");
  for (const el of dialog.querySelectorAll("input, select, button")) {
    const box = el.getBoundingClientRect();
    if (box.left < 0 || box.right > innerWidth) throw Error("clipped preview control");
  }
  for (const form of dialog.querySelectorAll("form")) {
    const button = form.querySelector("button")!.getBoundingClientRect();
    for (const control of form.querySelectorAll("input,select")) {
      const box = control.getBoundingClientRect();
      if (
        button.top < box.bottom &&
        box.top < button.bottom &&
        Math.abs(box.bottom - button.bottom) > 1
      )
        throw Error("Apply button is misaligned with its control");
    }
  }
  dialog.querySelector<HTMLElement>('[data-slot="dialog-close"]')!.click();
  await until(() => !document.querySelector('[role="dialog"]'));
  return true;
}

// Width preview renders the screen from its source in the running app (#323): the live frame
// follows the chosen width, and the status says it is rendered, not captured.
async function checkWidthPreview(widths: number[]) {
  async function until<T>(read: () => T | undefined | null | false): Promise<T> {
    const end = performance.now() + 30000;
    while (performance.now() < end) {
      const value = read();
      if (value) return value;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error("Timed out waiting for the width preview: " + document.body.innerText.slice(-400));
  }
  const trigger = await until(() =>
    document.querySelector<HTMLButtonElement>("[data-width-preview-open]"),
  );
  trigger.click();
  const status = () => document.querySelector<HTMLElement>("[data-width-preview-status]");
  await until(() => status()?.dataset.widthPreviewStatus === "live");
  const input = await until(() =>
    document.querySelector<HTMLInputElement>("[data-width-preview-input]"),
  );
  const shown: number[] = [];
  for (const width of widths) {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(
      input,
      String(width),
    );
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await until(
      () =>
        document.querySelector<HTMLElement>(".width-preview-stage")?.dataset.liveWidth ===
          String(width) &&
        document.querySelector<HTMLImageElement>(".width-preview-live")?.naturalWidth === width,
    );
    shown.push(document.querySelector<HTMLImageElement>(".width-preview-live")!.naturalWidth);
  }
  if (document.querySelector('[role="alert"]')) throw Error("live session failed");
  if (document.documentElement.scrollWidth > innerWidth) throw Error("horizontal overflow");
  for (const el of document.querySelectorAll(".width-preview-dialog :is(input, button)")) {
    const box = el.getBoundingClientRect();
    if (box.left < 0 || box.right > innerWidth) throw Error("clipped width preview control");
  }
  return shown;
}
async function check(media: number, container: number) {
  writeFileSync(
    join(project, "index.html"),
    `<meta name="viewport" content="width=device-width"><div id="app"></div><style>
  body{margin:0}main{min-height:110vh}.toolbar{display:flex;flex-direction:column}
  @media(min-width:${media}px){.toolbar{flex-direction:row}}
  #pane{container-type:inline-size;width:${container + 37}px}
  .actions{display:grid}#more{display:none}
  @container(min-width:${container}px){.actions{grid-template-columns:1fr 1fr}#more{display:block}}
  #note{width:100%}footer{position:fixed;bottom:0}
  </style><script type="module" src="/main.tsx"></script>`,
  );
  writeFileSync(
    join(project, "main.tsx"),
    `import {createRoot} from 'react-dom/client';
  createRoot(document.getElementById('app')!).render(<main><h1>Responsive</h1><label>Note<input id="note"/></label><label>Party<select defaultValue="one"><option value="one">One</option><option value="two">Two</option></select></label><div className="toolbar"><button id="first">One</button><button id="second">Two</button></div><section id="pane"><div className="actions"><button>Actions</button><button id="more">More</button></div><p id="wrap">{'Visible words '.repeat(15)}</p></section><footer id="bottom">Footer</footer></main>);`,
  );
  writeFileSync(
    join(project, "dui.json"),
    JSON.stringify({ readySelector: "main h1", widths: [media + 79] }),
  );
  const report = JSON.parse(
    execFileSync(binary, ["map", ".", "--capture"], { cwd: project, env, encoding: "utf8" }),
  );
  const row = report.cells[0];
  assert.equal(row.status, "verified");
  const archive = join(report.output, "report.json"),
    original = readFileSync(archive);
  const processViewer = spawn(binary, ["open", "--no-open", report.output], {
    cwd: project,
    env,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const lines = createInterface({ input: processViewer.stdout });
  try {
    const [url] = (await once(lines, "line", { signal: AbortSignal.timeout(15000) })) as [string];
    const [run] = (await (await fetch(url + "/archive/runs.json")).json()) as {
      key: string;
      responsiveAvailable: boolean;
    }[];
    assert.ok(run?.responsiveAvailable);
    const denied = await fetch(url + "/api/responsive", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ op: "open", run: run.key }),
    });
    assert.equal(denied.status, 403);
    const cell = { state: row.state, width: row.width };
    const api = async (body: object) => {
      const r = await fetch(url + "/api/responsive", {
        method: "POST",
        headers: { Origin: url, "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      const result = await r.json();
      assert.ok(r.ok, JSON.stringify(result));
      return result;
    };
    const opened = await api({ op: "open", run: run.key, cell, requestId: randomUUID() });
    const addr = { session: opened.session, cell };
    let revision = opened.revision;
    try {
      const update = async (data: object): Promise<Layout> => {
        const req = { ...addr, ...data, expectedRevision: revision, requestId: randomUUID() };
        const res = await api(req);
        revision = res.revision;
        return res.layout;
      };
      let layout: Layout = await api({ ...addr, op: "layout" });
      const note = randomUUID();
      layout = await update({ op: "fill", field: layout.fields[0]!.id, text: note });
      layout = await update({ op: "fill", field: layout.fields[1]!.id, text: "two" });
      const initial = layout;
      // A sampled interval records evidence, reports unsampled widths and restores prior constraints.
      const probe = {
        op: "sample",
        ...addr,
        axis: "width",
        min: 128,
        max: 1024,
        budget: 24,
        expectedRevision: revision,
        requestId: randomUUID(),
      };
      const survey = await api(probe);
      assert.deepEqual(await api(probe), survey);
      revision = survey.revision;
      assert.ok(survey.observedChanges.some(([a, b]: number[]) => a === media - 1 && b === media));
      assert.ok(survey.unresolvedIntervals.length);
      assert.deepEqual(await api({ ...addr, op: "layout" }), initial);
      const containerProbe = await api({
        ...probe,
        container: layout.containers[0]!.id,
        budget: 2,
        expectedRevision: revision,
        requestId: randomUUID(),
      });
      revision = containerProbe.revision;
      assert.deepEqual(containerProbe.unresolvedIntervals, [[probe.min + 1, probe.max - 1]]);
      assert.deepEqual(await api({ ...addr, op: "layout" }), initial);

      const id = layout.containers[0]!.id;
      const rect = (l: Layout, id: string) => l.renderTree.find((n) => n.id === id)!.rect;
      const sample = async (width: number, parent: boolean) => {
        const next = await update({ op: "resize", width, ...(parent ? { container: id } : {}) });
        assert.equal(next.path, initial.path);
        assert.equal(next.fields[0]?.value, note);
        assert.equal(next.fields[1]?.value, "two");
        assert.equal(next.height, initial.height);
        assert.equal(parent ? next.containers[0]?.width : next.width, width);
        if (parent) assert.equal(next.width, initial.width);
        return next;
      };
      // Locate the first changed layout from observations; the search never receives the CSS threshold.
      async function transition(parent: boolean, predicate: (l: Layout) => boolean) {
        let lo = 128,
          hi = 1024;
        assert.equal(predicate(await sample(lo, parent)), false);
        assert.equal(predicate(await sample(hi, parent)), true);
        while (hi - lo > 1) {
          const mid = Math.floor((lo + hi) / 2);
          if (predicate(await sample(mid, parent))) hi = mid;
          else lo = mid;
        }
        return hi;
      }
      assert.equal(
        await transition(false, (l) => rect(l, "#first").y === rect(l, "#second").y),
        media,
      );
      await sample(initial.width, false);
      assert.equal(
        await transition(true, (l) => l.renderTree.some((n) => n.id === "#more")),
        container,
      );
      const narrow = await sample(128, true),
        wide = await sample(512, true);
      assert.ok(rect(narrow, "#wrap").height > rect(wide, "#wrap").height);
      const before = wide;
      const after = await update({ op: "resize", height: before.height + 97 });
      assert.equal(after.width, before.width);
      assert.equal(after.height - before.height, 97);
      assert.equal(rect(after, "#bottom").y - rect(before, "#bottom").y, 97);
      assert.ok(after.scrollHeight > before.scrollHeight);
      assert.equal(after.fields[0]?.value, note);
      assert.equal(after.fields[1]?.value, "two");
      const frame = await api({ ...addr, op: "frame" });
      const png = Buffer.from(frame.imageBase64, "base64");
      assert.equal(png.readUInt32BE(16), after.width);
      assert.equal(png.readUInt32BE(20), after.height);
      console.log({
        media,
        container,
        runtime: opened.environment.renderer,
        path: after.path,
        revision,
      });
    } finally {
      await api({ ...addr, op: "close" });
    }
    if ((await servedViewer(url)) === "gpui") {
      await verifyGpuiResponsiveViewer(
        url + "/?" + new URLSearchParams({ run: run.key, screen: "route:/", uiLang: "en" }),
      );
    } else {
      await withChromiumPage(async ({ call }) => {
        for (const [width, height] of [
          [390, 844],
          [1440, 920],
        ] as const) {
          await call("Emulation.setDeviceMetricsOverride", {
            width,
            height,
            deviceScaleFactor: 1,
            mobile: false,
          });
          await call("Page.navigate", {
            url:
              url + "/?" + new URLSearchParams({ run: run.key, screen: "route:/", uiLang: "en" }),
          });
          const { exceptionDetails } = await call("Runtime.evaluate", {
            expression: `(${checkDialog.toString()})()`,
            awaitPromise: true,
            returnByValue: true,
          });
          assert.ok(!exceptionDetails, JSON.stringify(exceptionDetails));
          await call("Page.navigate", {
            url:
              url + "/?" + new URLSearchParams({ run: run.key, screen: "route:/", uiLang: "en" }),
          });
          const widths = [media - 20, media + 20];
          const preview = (await call("Runtime.evaluate", {
            expression: `(${checkWidthPreview.toString()})(${JSON.stringify(widths)})`,
            awaitPromise: true,
            returnByValue: true,
          })) as { result: { value: number[] }; exceptionDetails?: unknown };
          assert.ok(!preview.exceptionDetails, JSON.stringify(preview.exceptionDetails));
          assert.deepEqual(preview.result.value, widths);
        }
      });
    }
    assert.deepEqual(readFileSync(archive), original);
  } finally {
    lines.close();
    const stopped = once(processViewer, "exit");
    processViewer.kill();
    await stopped;
  }
}
// Cards of a map without capture are rendered from source in the running app when asked (#327):
// nothing renders on its own, and after "Render from source" the card shows a live frame at its
// width, on the desktop map and in the mobile deck.
async function checkLiveCards() {
  // A home without the captures above: cached captures would be reused as evidence.
  const env = { ...process.env, HOME: join(root, "live-cards") };
  mkdirSync(env.HOME, { recursive: true });
  const planned = JSON.parse(
    execFileSync(binary, ["map", ".", "--no-capture"], { cwd: project, env, encoding: "utf8" }),
  ) as { output: string; cells: { image?: string; reason?: string; width: number }[] };
  assert.ok(planned.cells.every((c) => !c.image && c.reason === "not-rendered"));
  const width = planned.cells[0]!.width;
  const viewer = spawn(binary, ["open", "--no-open", planned.output], {
    cwd: project,
    env,
    stdio: ["ignore", "pipe", "inherit"],
  });
  const lines = createInterface({ input: viewer.stdout });
  try {
    const [url] = (await once(lines, "line", { signal: AbortSignal.timeout(15000) })) as [string];
    const [run] = (await (await fetch(url + "/archive/runs.json")).json()) as { key: string }[];
    const results: Record<string, unknown> = {};
    if ((await servedViewer(url)) === "gpui") {
      const gpui = await verifyGpuiResponsiveViewer(
        url + "/?" + new URLSearchParams({ run: run!.key, uiLang: "en" }),
      );
      console.log({ liveCards: { viewer: "gpui", viewports: gpui } });
    } else {
      await withChromiumPage(async ({ call }) => {
        for (const [vw, vh, selector] of [
          [1440, 920, ".capture-frame[data-showing=live] img"],
          [390, 844, ".mobile-deck-frame[data-showing=live] img"],
        ] as const) {
          await call("Emulation.setDeviceMetricsOverride", {
            width: vw,
            height: vh,
            deviceScaleFactor: 1,
            mobile: vw < 600,
          });
          await call("Page.navigate", {
            url: url + "/?" + new URLSearchParams({ run: run!.key, uiLang: "en" }),
          });
          const { result, exceptionDetails } = (await call("Runtime.evaluate", {
            expression: `(async () => {
              const until = async (read) => {
                const end = performance.now() + 30000;
                while (performance.now() < end) {
                  const value = read();
                  if (value) return value;
                  await new Promise((r) => setTimeout(r, 100));
                }
                throw Error("timed out: " + document.body.innerText.slice(0, 300));
              };
              const button = await until(() => document.querySelector("[data-live-render]"));
              // Nothing rendered before the request.
              if (document.querySelector(${JSON.stringify(selector)})) throw Error("rendered unasked");
              button.click();
              const end = performance.now() + 60000;
              while (performance.now() < end) {
                const img = document.querySelector(${JSON.stringify(selector)});
                if (img?.naturalWidth) return { width: img.naturalWidth, overflow: document.documentElement.scrollWidth - innerWidth };
                await new Promise((r) => setTimeout(r, 100));
              }
              throw Error("no live card: " + document.body.innerText.slice(0, 300));
            })()`,
            awaitPromise: true,
            returnByValue: true,
          })) as {
            result: { value: { width: number; overflow: number } };
            exceptionDetails?: unknown;
          };
          assert.ok(!exceptionDetails, JSON.stringify(exceptionDetails));
          assert.equal(result.value.width, width, "the live frame has the card's width");
          assert.equal(result.value.overflow, 0);
          results[vw] = result.value;
        }
      });
      console.log({ liveCards: results });
    }
  } finally {
    lines.close();
    const stopped = once(viewer, "exit");
    viewer.kill();
    await stopped;
  }
}

type ServedViewer = "gpui" | "canvas";

type GpuiState = {
  ready?: boolean;
  error?: string | null;
  renderer?: string;
  cards?: number;
  visible?: number;
  viewport?: [number, number];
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

const legacyResponsiveDom =
  ".react-flow__node, .mobile-deck-card, .responsive-frame, [data-width-preview-open], [data-live-render], .capture-frame, .mobile-deck-frame";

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

function roundedPair(value: unknown): [number, number] {
  assert(Array.isArray(value) && value.length === 2, `viewport ${JSON.stringify(value)}`);
  return [Math.round(Number(value[0])), Math.round(Number(value[1]))];
}

function toggledViewport(current: [number, number]): [number, number] {
  return current[0] === 390 ? [1440, 920] : [390, 844];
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

async function withGpuiPage<T>(
  viewport: { width: number; height: number; mobile: boolean },
  verify: (page: GpuiPage) => Promise<T>,
): Promise<T> {
  const userDataDir = mkdtempSync(join(tmpdir(), "dui-gpui-responsive-"));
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
    pngHasInk(Buffer.from(shot.data, "base64")),
    "GPUI canvas screenshot is a single color",
  );
}

async function verifyGpuiResponsiveViewer(pageUrl: string) {
  const viewports = [
    { width: 1440, height: 920, mobile: false },
    { width: 390, height: 844, mobile: true },
  ] as const;
  const summaries = [];
  for (const viewport of viewports) {
    const label = `${viewport.width}x${viewport.height}${viewport.mobile ? " mobile" : " desktop"}`;
    summaries.push(
      await withGpuiPage(viewport, async (page) => {
        async function waitForState(
          step: string,
          predicate: (state: GpuiState) => boolean,
          timeoutMs: number,
        ): Promise<GpuiState> {
          const deadline = Date.now() + timeoutMs;
          let state: GpuiState = {};
          while (Date.now() < deadline) {
            assert.deepEqual(page.errors, [], `${label} ${step}`);
            state =
              (await page.evaluate<GpuiState>(
                'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
              )) ?? {};
            assert(!state.error, `${label} ${step}: ${state.error}`);
            if (state.ready === true && predicate(state)) return state;
            await new Promise((r) => setTimeout(r, 80));
          }
          throw Error(`${label} ${step} timeout: ${JSON.stringify(state)}`);
        }

        await page.call("Page.navigate", { url: pageUrl });
        const initial = await waitForState(
          "ready",
          (state) =>
            state.renderer === "gpui" && (state.cards ?? 0) >= 1 && (state.visible ?? 0) >= 1,
          90_000,
        );
        const cards = initial.cards ?? 0;

        const toolsDeadline = Date.now() + 20_000;
        let toolsVisible = false;
        while (Date.now() < toolsDeadline) {
          assert.deepEqual(page.errors, [], `${label} #tools`);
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
            `document.querySelectorAll(${JSON.stringify(legacyResponsiveDom)}).length`,
          ),
          0,
          `${label}: GPUI WebAssembly viewer must not expose legacy React/Canvas DOM`,
        );
        assert.equal(
          await page.evaluate<boolean>("document.documentElement.scrollWidth <= innerWidth"),
          true,
          `${label}: horizontal overflow`,
        );
        await assertCanvasNotBlank(page);

        const viewportFrom = roundedPair(initial.viewport);
        const viewportTo = toggledViewport(viewportFrom);
        await page.evaluate(`document.querySelector("#viewport").click()`);
        const resized = await waitForState(
          "viewport switch",
          (state) => {
            if (!Array.isArray(state.viewport)) return false;
            const next = roundedPair(state.viewport);
            return (
              next[0] === viewportTo[0] &&
              next[1] === viewportTo[1] &&
              state.cards === cards &&
              (state.visible ?? 0) >= 1
            );
          },
          20_000,
        );
        assert.equal(
          await page.evaluate<string>(`document.querySelector("#viewport")?.textContent ?? ""`),
          `${viewportTo[0]}×${viewportTo[1]}`,
          `${label}: #viewport label after switch`,
        );
        assert.equal(
          await page.evaluate<boolean>("document.documentElement.scrollWidth <= innerWidth"),
          true,
          `${label}: horizontal overflow after viewport switch`,
        );
        await page.evaluate(`document.querySelector("#viewport").click()`);
        await waitForState(
          "viewport restore",
          (state) => {
            if (!Array.isArray(state.viewport)) return false;
            const next = roundedPair(state.viewport);
            return next[0] === viewportFrom[0] && next[1] === viewportFrom[1];
          },
          20_000,
        );
        assert.deepEqual(roundedPair(resized.viewport), viewportTo);
        assert.deepEqual(page.errors, [], `${label}: GPUI viewer console/page/HTTP errors`);
        return {
          width: viewport.width,
          height: viewport.height,
          ready: true,
          cards,
          visible: initial.visible,
          viewport: { from: viewportFrom, to: viewportTo, restored: viewportFrom },
        };
      }),
    );
  }
  return summaries;
}
try {
  cpSync("fixtures/replay", project, {
    recursive: true,
    filter: (p) => !["node_modules", "dist"].includes(basename(p)),
  });
  symlinkSync(resolve("fixtures/replay/node_modules"), join(project, "node_modules"), "dir");
  execFileSync("git", ["init", "-q"], { cwd: project });
  for (const [media, container] of [
    [463, 311],
    [713, 421],
  ] as const)
    await check(media, container);
  await checkLiveCards();
} finally {
  rmSync(root, { recursive: true, force: true });
}
