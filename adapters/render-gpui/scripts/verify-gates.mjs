#!/usr/bin/env node
// Explicit #1494 Step 4–6 gate check for the GPUI WebAssembly viewer. Never part of
// the default path. It serves the Trunk bundle statically (as on Pages), starts
// `dui open` on a temporary HOME with three saved runs of the Workspace fixture,
// and drives headless Chromium at 1440x920 and 390x844.
//
//   node adapters/render-gpui/scripts/verify-gates.mjs [--dist DIR] [--dui BIN] [--out DIR]
//
// Writes gates.json, gpui-gates-<w>x<h>.png and gpui-gates.mp4 to --out
// (default adapters/render-gpui/evidence).
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";
import { launchChrome } from "./chromium.mts";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = path.resolve(adapterRoot, "../..");
function option(name, fallback) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}
const dist = path.resolve(option("--dist", path.join(adapterRoot, "target/web")));
const dui = path.resolve(option("--dui", path.join(repoRoot, "target/debug/dui")));
const out = path.resolve(option("--out", path.join(adapterRoot, "evidence")));
assert(fs.existsSync(path.join(dist, "index.html")), "missing " + dist + "; run trunk build");
assert(fs.existsSync(dui), "missing " + dui + "; run cargo build -p dui --locked");
fs.mkdirSync(out, { recursive: true });

// Step 4: bundle size from this build.
function gzip(file) {
  const raw = fs.readFileSync(file);
  return { file: path.basename(file), raw: raw.length, gzip: zlib.gzipSync(raw, { level: 9 }).length };
}
const distFiles = fs.readdirSync(dist);
const bundle = {
  wasm: gzip(path.join(dist, distFiles.find((f) => f.endsWith(".wasm")))),
  js: gzip(path.join(dist, distFiles.find((f) => /^dui-render-gpui-web.*\.js$/.test(f)))),
  bridge: gzip(path.join(dist, "bridge.js")),
  html: gzip(path.join(dist, "index.html")),
};

// Live host: dui open over a temporary HOME, so saved runs and comments stay isolated.
const home = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gates-home-"));
const env = { ...process.env, HOME: home, DUI_GPUI_WEB_DIR: dist };
function mapRun() {
  const reply = JSON.parse(
    execFileSync(dui, ["map", path.join(adapterRoot, "fixtures/workspace"), "--entry", "App.tsx"], {
      env,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }),
  );
  assert(reply.output, "dui map wrote no run");
  return reply.output;
}
for (let i = 0; i < 3; i++) mapRun();
const open = spawn(dui, ["open", "--no-browser"], { env, stdio: ["ignore", "pipe", "pipe"] });
const liveBase = await new Promise((resolve, reject) => {
  const timer = setTimeout(() => reject(Error("dui open printed no URL")), 30000);
  const read = (chunk) => {
    const match = String(chunk).match(/http:\/\/127\.0\.0\.1:\d+\/?/);
    if (match) {
      clearTimeout(timer);
      resolve(new URL(match[0]));
    }
  };
  open.stdout.on("data", read);
  open.stderr.on("data", read);
  open.once("exit", (code) => reject(Error("dui open exited " + code)));
});
async function runs() {
  return (await fetch(new URL("/archive/runs.json", liveBase))).json();
}

// Static host shaped like Pages: the Trunk bundle plus an exported archive of a real
// run (graph, both models, inputs, diff and comments). Every response is logged so
// a 404 or an /api request fails the gate.
const overlay = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gates-static-"));
{
  const [after, before] = await runs();
  const runDir = path.join(home, ".dui/projects");
  // Run directories start with their timestamp; the newest is the manifest's first run.
  const source = fs
    .readdirSync(runDir)
    .map((project) => path.join(runDir, project, "runs"))
    .flatMap((dir) => fs.readdirSync(dir).map((run) => path.join(dir, run)))
    .sort((a, b) => path.basename(b).localeCompare(path.basename(a)))[0];
  assert(source, "exported run");
  const target = path.join(overlay, "archive/workspace");
  fs.mkdirSync(target, { recursive: true });
  for (const file of fs.readdirSync(source).filter((f) => f.endsWith(".json")))
    fs.copyFileSync(path.join(source, file), path.join(target, file));
  const api = (p, init) => fetch(new URL(p, liveBase), init).then((r) => (assert(r.ok, p), r.text()));
  await api("/api/comments", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ op: "add", run: after.key, author: "reviewer", body: "Static export check",
      target: { kind: "screen", path: "/orders" } }),
  });
  fs.writeFileSync(path.join(target, "comments.json"), await api("/api/comments?run=" + after.key));
  fs.writeFileSync(path.join(target, "diff.json"),
    await api(`/api/diff?before=${before.key}&after=${after.key}&pixels=0`));
  fs.writeFileSync(path.join(overlay, "archive/runs.json"), JSON.stringify([{ key: "workspace",
    project: "Workspace", archive: "workspace/graph.json", diff: "workspace/diff.json",
    comments: "workspace/comments.json", liveAvailable: false }]));
  fs.mkdirSync(path.join(overlay, "gates"));
  fs.writeFileSync(path.join(overlay, "gates/city.json"),
    JSON.stringify({ projects: [{ key: "city-guide", name: "City Guide · 40", builtin: "demo" }] }));
}
const staticRequests = [];
const types = { html: "text/html", js: "text/javascript", wasm: "application/wasm",
  json: "application/json", ttf: "font/ttf", css: "text/css" };
const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const name = decodeURIComponent(url.pathname);
  const file = [overlay, dist]
    .map((root) => path.join(root, name))
    .find((f, i) => f.startsWith([overlay, dist][i] + path.sep) && fs.existsSync(f) && fs.statSync(f).isFile());
  staticRequests.push({ path: url.pathname + url.search, status: file ? 200 : 404 });
  if (!file) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": types[path.extname(file).slice(1)] ?? "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const staticBase = `http://127.0.0.1:${server.address().port}/index.html`;

const frameDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gates-frames-"));
const frames = [];
const report = { bundle, viewports: [] };

async function verify(width, height) {
  const { ws, call, errors, chrome, userDataDir } = await launchChrome(width, height);
  const requests = [];
  ws.addEventListener("message", ({ data }) => {
    const { method, params } = JSON.parse(data);
    if (method === "Network.requestWillBeSent") {
      const u = new URL(params.request.url);
      requests.push({ method: params.request.method, path: u.pathname + u.search, origin: u.origin });
    }
    if (method === "Network.loadingFailed" && !params.canceled) errors.push(params.errorText);
    if (
      (method === "Runtime.consoleAPICalled" && params.type === "error") ||
      (method === "Log.entryAdded" && params.entry.level === "error")
    )
      errors.push(JSON.stringify(params));
  });
  await call("Log.enable");
  await call("Page.addScriptToEvaluateOnNewDocument", {
    source: `addEventListener("TrunkApplicationStarted", e => {
      window.memories = Object.values(e.detail.wasm).filter(v => v instanceof WebAssembly.Memory);
    }, {once: true});
    new MutationObserver((_, observer) => {
      const state = JSON.parse(document.documentElement?.dataset.duiGpui || "null");
      if (!state?.ready || !state.painted || state.painted !== state.cards) return;
      observer.disconnect();
      requestAnimationFrame(() => requestAnimationFrame(() => { window.firstMapFrame = performance.now(); }));
    }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-dui-gpui"] });
    addEventListener("DOMContentLoaded", () => {
      window.compositionEvents = [];
      for (const id of ["find", "comment"])
        for (const name of ["compositionstart", "compositionupdate", "compositionend"])
          document.getElementById(id).addEventListener(name, () => window.compositionEvents.push(id + ":" + name));
    });`,
  });
  async function evaluate(expression) {
    const reply = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    assert(!reply.exceptionDetails, JSON.stringify(reply.exceptionDetails));
    return reply.result.value;
  }
  const readState = () => evaluate('JSON.parse(document.documentElement.dataset.duiGpui || "{}")');
  async function waitFor(check, label, timeout = 30000) {
    const deadline = Date.now() + timeout;
    let state;
    do {
      await pause(80);
      assert.deepEqual(errors, [], label);
      state = await readState();
      assert(!state.error, state.error);
      if (state.ready && check(state)) return state;
    } while (Date.now() < deadline);
    throw Error(label + " timeout " + JSON.stringify(state).slice(0, 600));
  }
  const codes = { Enter: 13, Escape: 27, Tab: 9, ArrowLeft: 37, ArrowRight: 39 };
  async function key(name, code = name) {
    const text = name.length === 1 ? name : name === "Enter" ? "\r" : "";
    const vk = codes[name] ?? (name.length === 1 ? name.toUpperCase().charCodeAt(0) : 0);
    await call("Input.dispatchKeyEvent", { type: "keyDown", key: name, code, text, windowsVirtualKeyCode: vk });
    await call("Input.dispatchKeyEvent", { type: "keyUp", key: name, code, windowsVirtualKeyCode: vk });
  }
  async function compose(steps) {
    for (const text of steps) {
      await call("Input.imeSetComposition", { text, selectionStart: text.length, selectionEnd: text.length });
      await pause(60);
    }
  }
  const active = () => evaluate("document.activeElement?.id || document.activeElement?.tagName");
  const focusMap = () => evaluate('document.querySelector("textarea").focus()');
  async function frame(name) {
    await pause(350);
    const { data } = await call("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
    const file = path.join(frameDir, `${width}-${String(frames.length).padStart(2, "0")}-${name}.png`);
    fs.writeFileSync(file, Buffer.from(data, "base64"));
    frames.push({ file, name, width });
    return file;
  }
  async function navigate(url) {
    await call("Page.navigate", { url });
    await pause(200);
  }
  const result = { width, height };
  try {
    // Step 4: first frame and memory on the 40-card City Guide.
    await navigate(staticBase + "?manifest=gates/city.json");
    const city = await waitFor((s) => s.cards === 40 && s.painted === 40, "city guide");
    result.cityGuide = await evaluate(`new Promise(r => { const t = () => window.firstMapFrame ? r({
      firstFrameMs: Math.round(window.firstMapFrame), cards: ${city.cards}, painted: ${city.painted},
      memories: window.memories.length,
      sharedMemories: window.memories.filter(m => !(m.buffer instanceof ArrayBuffer)).length,
      wasmBytes: window.memories[0].buffer.byteLength, crossOriginIsolated }) : setTimeout(t, 50); t(); })`);
    result.cityGuide.jsHeapUsed = (await call("Runtime.getHeapUsage")).usedSize;
    assert.equal(result.cityGuide.sharedMemories, 0);
    assert.equal(result.cityGuide.crossOriginIsolated, false);

    // Korean IME on the City Guide, whose screen names carry Hangul: the filter
    // follows the composition without ending it.
    await focusMap();
    await key("/", "Slash");
    assert.equal(await active(), "find");
    await compose(["ㅅ", "서", "서우", "서울"]);
    const composing = await waitFor((s) => s.filter === "서울", "IME update");
    const midComposition = await evaluate(`({ active: document.activeElement.id,
      value: document.getElementById("find").value, events: compositionEvents.slice() })`);
    assert.equal(midComposition.active, "find");
    assert.equal(midComposition.value, "서울");
    assert.equal(midComposition.events.at(-1), "find:compositionupdate");
    assert(!midComposition.events.includes("find:compositionend"));
    assert.equal(composing.visible, 5);
    await frame("ime-composing");
    await call("Input.insertText", { text: "서울" });
    const committed = await waitFor((s) => s.filter === "서울" && s.visible === 5, "IME commit");
    const events = await evaluate("compositionEvents.filter(e => e.startsWith('find:'))");
    assert.equal(events[0], "find:compositionstart");
    assert.equal(events.at(-1), "find:compositionend");
    assert.equal(await evaluate('document.getElementById("find").value'), "서울");
    result.ime = { search: "서울", midCompositionVisible: composing.visible, visible: committed.visible,
      cards: committed.cards, events: [...new Set(events)] };
    await key("Escape");
    await waitFor((s) => s.filter === "" && s.visible === s.cards, "Escape clears");
    assert.equal(await active(), "TEXTAREA");

    // Static deep link on a Pages-shaped archive: ?run=…&view=compare opens Diff.
    await navigate(staticBase + "?run=workspace&view=compare");
    const compare = await waitFor((s) => s.painted > 0 && s.tab === "diff" && s.selection, "view=compare");
    assert.equal(compare.activeProject, "workspace");
    assert.equal(compare.selected, 0);
    assert(compare.hasDiff && !compare.writableComments && compare.commentCount === 1);
    await frame("static-compare");

    // Accessibility: live region, names on every visible control.
    const a11y = await evaluate(`(() => {
      const visible = el => el.getClientRects().length && getComputedStyle(el).visibility !== "hidden";
      const unnamed = [...document.querySelectorAll("button, input, select, textarea, canvas")]
        .filter(el => (el.tagName !== "TEXTAREA" && el.tagName !== "CANVAS") ? visible(el) : true)
        .filter(el => !(el.getAttribute("aria-label") || el.labels?.length || el.textContent.trim()))
        .map(el => el.id || el.tagName);
      const status = document.querySelector("#status");
      return { unnamed, live: status.getAttribute("aria-live"), role: status.getAttribute("role"),
        status: status.textContent, composerHidden: document.querySelector("#composer").hidden };
    })()`);
    assert.deepEqual(a11y.unnamed, []);
    assert.equal(a11y.live, "polite");
    assert.equal(a11y.role, "status");
    assert(a11y.status.includes("diff"), a11y.status);
    assert(a11y.composerHidden);
    result.accessibility = a11y;

    // Keyboard: tabs, arrows, find, Escape, Tab order.
    await focusMap();
    for (const [n, tab] of [["1", "inspect"], ["3", "comments"], ["2", "diff"]]) {
      await key(n, "Digit" + n);
      await waitFor((s) => s.tab === tab, "tab " + tab);
    }
    assert(await evaluate('document.querySelector("#composer").hidden'), "static composer stays hidden");
    await key("ArrowRight");
    const second = await waitFor((s) => s.selected === 1, "ArrowRight");
    await key("ArrowLeft");
    await waitFor((s) => s.selected === 0, "ArrowLeft");
    await evaluate("document.activeElement.blur(); document.body.focus()");
    const order = [];
    for (let i = 0; i < 10; i++) {
      await key("Tab");
      order.push(await active());
    }
    for (const id of ["find", "viewport", "theme"]) assert(order.includes(id), "Tab reaches " + id);
    result.keyboard = { tabOrder: order, arrows: [0, second.selected, 0], tabs: ["inspect", "comments", "diff"] };

    // Text selection and copy.
    await focusMap();
    await key("ArrowRight");
    await waitFor((s) => s.selection?.source, "selection");
    const copy = await evaluate(`(async () => {
      const field = document.querySelector("#field");
      const value = document.querySelector("#value");
      const choice = [...field.options].find(o => o.value === "text" && !o.disabled) ? "text" : "source";
      field.value = choice; field.dispatchEvent(new Event("change"));
      document.querySelector("#copy").click();
      await new Promise(r => setTimeout(r, 200));
      return { field: choice, value: value.value, selected: value.selectionStart === 0 && value.selectionEnd === value.value.length,
        status: document.querySelector("#status").textContent };
    })()`);
    assert(copy.value && copy.selected, JSON.stringify(copy));
    assert(/Copied|Text selected/.test(copy.status), copy.status);
    result.selection = copy;

    // Themes.
    const before = (await readState()).theme;
    await evaluate('document.querySelector("#theme").click()');
    const dark = await waitFor((s) => s.theme !== before, "theme");
    assert.equal(await evaluate("document.documentElement.dataset.theme"), dark.theme);
    await frame("theme-" + dark.theme);
    await evaluate('document.querySelector("#theme").click()');
    await waitFor((s) => s.theme === before, "theme back");
    assert.equal(await evaluate("document.documentElement.dataset.theme"), before);
    result.themes = [before, dark.theme, before];

    // Static hosts stay read-only and quiet: no API calls, no polling, no 404s.
    await pause(4500);
    const staticOrigin = new URL(staticBase).origin;
    const staticApi = requests.filter((r) => r.origin === staticOrigin && r.path.startsWith("/api/"));
    assert.deepEqual(staticApi, []);
    assert.deepEqual(staticRequests.filter((r) => r.status !== 200), []);
    result.static = { requests: requests.filter((r) => r.origin === staticOrigin).length, apiRequests: 0, notFound: 0 };

    // Live dui open: ?compare=<older run> fetches the live diff for the newest run.
    const list = await runs();
    assert(list.length >= 3 && list[0].writableComments, "dui open lists writable runs");
    const [after, , oldest] = list;
    requests.length = 0;
    await navigate(new URL("/?compare=" + oldest.key, liveBase).href);
    const live = await waitFor((s) => s.painted > 0 && s.tab === "diff" && s.selection, "live compare");
    assert.equal(live.activeProject, after.key);
    assert(live.hasDiff && live.writableComments);
    const diffPath = `/api/diff?before=${oldest.key}&after=${after.key}&pixels=0`;
    assert(requests.some((r) => r.path === diffPath), "live diff request");
    await frame("live-compare");

    // Live comments: compose Hangul, Enter sends once, resolve, then reload.
    await focusMap();
    await key("3", "Digit3");
    const tab = await waitFor((s) => s.tab === "comments", "comments tab");
    assert.equal(await evaluate('document.querySelector("#composer").hidden'), false);
    const body = "주문 확인 " + width;
    await evaluate('document.querySelector("#comment").focus()');
    await key("/", "Slash");
    assert.equal(await evaluate('document.getElementById("comment").value'), "/", "native field keeps '/'");
    await evaluate('document.getElementById("comment").value = ""');
    await compose(["ㅈ", "주", "주문", "주문 ", "주문 확", "주문 확인"]);
    await call("Input.insertText", { text: "주문 확인" });
    await call("Input.insertText", { text: " " + width });
    assert.equal(await evaluate('document.getElementById("comment").value'), body);
    const commentEvents = await evaluate("[...new Set(compositionEvents.filter(e => e.startsWith('comment:')))]");
    assert.deepEqual(commentEvents, ["comment:compositionstart", "comment:compositionupdate", "comment:compositionend"]);
    const postsBefore = requests.filter((r) => r.method === "POST").length;
    assert.equal(postsBefore, 0, "composition sends nothing");
    await key("Enter");
    const added = await waitFor(
      (s) => s.screenComments === tab.screenComments + 1 && s.screenThreads.some((t) => t.body === body),
      "comment added",
    );
    assert.equal(requests.filter((r) => r.method === "POST" && r.path === "/api/comments").length, 1);
    assert.equal(await evaluate('document.getElementById("comment").value'), "");
    const thread = added.screenThreads.find((t) => t.body === body);
    await evaluate(`(() => { const select = document.getElementById("thread"); select.value = ${JSON.stringify(thread.id)};
      select.dispatchEvent(new Event("change")); document.getElementById("resolve").click(); })()`);
    const resolved = await waitFor(
      (s) => s.screenThreads.find((t) => t.id === thread.id)?.status === "resolved",
      "comment resolved",
    );
    await frame("live-comment");
    await call("Page.reload");
    await pause(200);
    await waitFor((s) => s.painted > 0 && s.tab === "diff" && s.selection, "reload");
    await focusMap();
    await key("3", "Digit3");
    const persisted = await waitFor((s) => s.tab === "comments" && s.screenThreads?.length, "persisted");
    assert.equal(persisted.screenThreads.find((t) => t.id === thread.id)?.status, "resolved");
    result.liveComments = {
      run: after.key,
      route: added.selection.route,
      body,
      imeEvents: commentEvents,
      before: tab.screenComments,
      after: added.screenComments,
      resolved: resolved.screenThreads.find((t) => t.id === thread.id).status,
      persistedAfterReload: true,
    };

    // Hot-reload awareness: a newly saved run raises the accessible reload signal.
    mapRun();
    const deadline = Date.now() + 15000;
    let reload;
    while (Date.now() < deadline) {
      reload = await evaluate(`({ hidden: document.querySelector("#reload").hidden,
        status: document.querySelector("#status").textContent })`);
      if (!reload.hidden) break;
      await pause(250);
    }
    assert(!reload.hidden && reload.status.includes("Archive updated"), JSON.stringify(reload));
    result.reloadSignal = reload;
    const evidence = await frame("live-reload");
    fs.copyFileSync(evidence, path.join(out, `gpui-gates-${width}x${height}.png`));

    const metrics = await evaluate(`(() => {
      const controls = [...document.querySelectorAll("#tools > *, #selection > *, #composer button, #composer input, #composer select, #reload")]
        .filter(el => el.getClientRects().length);
      for (const el of controls) {
        const r = el.getBoundingClientRect();
        if (!r.width || r.left < 0 || r.right > innerWidth || r.bottom > innerHeight)
          throw Error("Clipped " + el.id + " " + JSON.stringify(r));
      }
      return { overflow: document.documentElement.scrollWidth - innerWidth, canvases: document.querySelectorAll("canvas").length,
        controls: controls.map(el => el.id) };
    })()`);
    assert.deepEqual({ ...metrics, controls: undefined }, { overflow: 0, canvases: 1, controls: undefined });
    for (const id of ["find", "viewport", "theme", "comment", "send", "reload"]) assert(metrics.controls.includes(id), id);
    assert.deepEqual(errors, []);
    result.layout = metrics;
    result.errors = errors;
    result.httpErrors = 0;
    return result;
  } finally {
    ws.close();
    chrome.kill();
    await new Promise((resolve) => chrome.once("exit", resolve));
    fs.rmSync(userDataDir, { recursive: true, force: true });
  }
}

try {
  for (const [w, h] of [[1440, 920], [390, 844]]) {
    const result = await verify(w, h);
    report.viewports.push(result);
    console.log(JSON.stringify(result));
  }
  // One video across both viewports, each frame centred on a 1440x920 stage.
  const list = [];
  for (const [i, f] of frames.entries()) {
    const norm = path.join(frameDir, `norm-${String(i).padStart(2, "0")}.png`);
    execFileSync("ffmpeg", ["-y", "-i", f.file, "-vf",
      "scale=1440:920:force_original_aspect_ratio=decrease,pad=1440:920:(ow-iw)/2:(oh-ih)/2:color=#171717", norm],
      { stdio: "ignore" });
    list.push(`file '${norm}'`, "duration 1.4");
  }
  list.push(list.at(-2));
  fs.writeFileSync(path.join(frameDir, "frames.txt"), list.join("\n") + "\n");
  execFileSync("ffmpeg", ["-y", "-f", "concat", "-safe", "0", "-i", path.join(frameDir, "frames.txt"),
    "-vf", "fps=15,format=yuv420p", "-c:v", "libx264", "-crf", "26", "-movflags", "+faststart",
    path.join(out, "gpui-gates.mp4")], { stdio: "ignore" });
  report.frames = frames.map((f) => `${f.width}:${f.name}`);
  report.environment = {
    date: new Date().toISOString().slice(0, 10),
    platform: `${os.platform()} ${os.release()} ${os.arch()}`,
    node: process.version,
  };
  fs.writeFileSync(path.join(out, "gates.json"), JSON.stringify(report, null, 2) + "\n");
  console.log(JSON.stringify({ bundle, frames: frames.length, out }));
} finally {
  open.kill();
  server.close();
  fs.rmSync(home, { recursive: true, force: true });
  fs.rmSync(overlay, { recursive: true, force: true });
  fs.rmSync(frameDir, { recursive: true, force: true });
}
