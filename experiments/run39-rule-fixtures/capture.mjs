// Opt-in headless Chrome. The debugging port and the file server bind to 127.0.0.1 only.
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { rows } from "./fixtures.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const phase = process.argv[2] || "all";
const wantChrome = phase === "all" || phase === "chrome";
const wantCard = phase === "all" || phase === "card";
const wantMetrics = phase === "all" || phase === "metrics" || phase === "card";
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const raw = join(root, "evidence/raw");
mkdirSync(raw, { recursive: true });

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json", ".png": "image/png" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (url.pathname === "/blank.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  }
  if (url.pathname === "/harness.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}iframe{border:0;display:block}</style><iframe id=card></iframe><script src=/bundle.js></script>");
  }
  const file = join(root, decodeURIComponent(url.pathname));
  if (!file.startsWith(root) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `run39-chrome-${process.pid}`);
mkdirSync(profile, { recursive: true });
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const wsUrl = await new Promise((resolve, reject) => {
  const timer = setTimeout(() => reject(Error("chrome debugging port did not open\n" + debugLog)), 20000);
  browser.stderr.on("data", (buf) => {
    debugLog += buf;
    const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
    if (match) { clearTimeout(timer); resolve(match[0]); }
  });
});
const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
const socket = new WebSocket(version.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = () => reject(Error("devtools socket")); });
let seq = 0;
const pending = new Map();
socket.onmessage = (event) => {
  const message = JSON.parse(event.data);
  if (!message.id || !pending.has(message.id)) return;
  const { resolve, reject } = pending.get(message.id);
  pending.delete(message.id);
  message.error ? reject(Error(JSON.stringify(message.error))) : resolve(message.result);
};
const send = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
  const id = ++seq;
  pending.set(id, { resolve, reject });
  socket.send(JSON.stringify(sessionId ? { id, method, params, sessionId } : { id, method, params }));
});
const { targetId } = await send("Target.createTarget", { url: "about:blank" });
const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
await send("Page.enable", {}, sessionId);
await send("Runtime.enable", {}, sessionId);
await send("Emulation.setEmulatedMedia", { features: [
  { name: "prefers-color-scheme", value: "light" },
  { name: "prefers-reduced-motion", value: "reduce" },
] }, sessionId);

async function evaluate(expression) {
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }, sessionId);
  if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text || "evaluate failed");
  return result.value;
}
async function open(url) {
  await send("Page.navigate", { url }, sessionId);
  await evaluate("document.readyState === 'complete' ? true : new Promise((resolve) => addEventListener('load', () => resolve(true), { once: true }))");
  await evaluate("document.fonts ? document.fonts.ready : true");
}
async function png(name) {
  const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true }, sessionId);
  writeFileSync(join(raw, name), Buffer.from(data, "base64"));
}
async function size(width, height) {
  await send("Emulation.setDeviceMetricsOverride", {
    width, height, deviceScaleFactor: 1, mobile: false,
  }, sessionId);
}
function readProbe(specs, rootExpr) {
  return `(rootExpr => {
    const specs = ${JSON.stringify(specs)};
    return specs.map((spec) => {
      const all = [...rootExpr.querySelectorAll(spec.sel)];
      const el = all[spec.index || 0];
      if (!el) return { name: spec.name, missing: true, count: all.length };
      const style = rootExpr.defaultView.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const out = { name: spec.name };
      if (spec.rect) out.rect = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
      if (spec.text) out.text = (el.innerText || el.textContent || "").replace(/\\s+/g, " ").trim();
      if (spec.lines) out.lines = el.getClientRects().length;
      if (spec.scroll) out.scroll = { clientWidth: el.clientWidth, clientHeight: el.clientHeight, scrollWidth: el.scrollWidth, scrollHeight: el.scrollHeight };
      if (spec.box) out.box = { naturalWidth: el.naturalWidth || 0, naturalHeight: el.naturalHeight || 0 };
      if (spec.style) { out.style = {}; for (const key of spec.style) out.style[key] = style[key]; }
      if (spec.attr) { out.attr = {}; for (const key of spec.attr) out.attr[key] = el.getAttribute(key); }
      return out;
    });
  })(${rootExpr})`;
}

const priorPath = join(root, "evidence/observations.json");
const observations = (phase === "card" || phase === "metrics") && existsSync(priorPath)
  ? JSON.parse(readFileSync(priorPath, "utf8"))
  : { chrome: version.Browser, crop, rows: {} };
observations.chrome = observations.chrome || version.Browser;
observations.crop = crop;
if (phase !== "metrics") {
for (const [width, height] of widths) {
  await size(width, height);
  for (const row of rows) {
    const slot = observations.rows[row.id] ?? (observations.rows[row.id] = {});
    const record = slot[String(width)] ?? (slot[String(width)] = { files: {} });
    record.files ??= {};
    if (wantChrome) {
    await open(`${origin}/source/oracle/${row.file}.html`);
    record.chromeProbe = await evaluate(readProbe(row.probes, "document"));
    await png(`${row.file}-${width}-chrome.png`);
    record.files.chrome = `${row.file}-${width}-chrome.png`;
    if (row.focus) {
      await evaluate(`document.querySelector('input[value="Ada"]')?.focus()`);
      await png(`${row.file}-${width}-focused.png`);
      record.files.focused = `${row.file}-${width}-focused.png`;
    }
    await open(`${origin}/source/oracle/${row.file}.negative.html`);
    await png(`${row.file}-${width}-negative.png`);
    record.files.negative = `${row.file}-${width}-negative.png`;
    }
    if (!wantCard) {
      console.log("chrome", row.id, width);
      continue;
    }
    const modelName = existsSync(join(root, "evidence/models", `${row.file}-${width}.json`))
      ? `${row.file}-${width}.json`
      : `${row.file}.json`;
    if (!existsSync(join(root, "evidence/models", modelName))) {
      record.cardError = "missing model";
      console.log("no model", row.id, width);
      continue;
    }
    await open(`${origin}/harness.html`);
    try {
    record.cardProbe = await evaluate(`(async () => {
      const text = await fetch(${JSON.stringify("/evidence/models/" + modelName)}).then((response) => {
        if (!response.ok) throw Error("model HTTP " + response.status);
        return response.text();
      });
      const model = dui.readModel(text);
      const drawn = dui.drawModel(model, ${JSON.stringify(`src/${row.file}.tsx#${row.fn}`)});
      const frame = document.querySelector("#card");
      frame.style.width = "${width}px";
      frame.style.height = "${height}px";
      const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
      frame.srcdoc = drawn.html;
      await ready;
      if (frame.contentDocument.fonts) await frame.contentDocument.fonts.ready;
      const specs = ${JSON.stringify(row.probes)};
      const doc = frame.contentDocument;
      const probes = specs.map((spec) => {
        const all = [...doc.querySelectorAll(spec.sel)];
        const el = all[spec.index || 0];
        if (!el) return { name: spec.name, missing: true, count: all.length };
        const style = doc.defaultView.getComputedStyle(el);
        const rect = el.getBoundingClientRect();
        const out = { name: spec.name };
        if (spec.rect) out.rect = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
        if (spec.text) out.text = (el.innerText || "").replace(/\\s+/g, " ").trim();
        if (spec.lines) out.lines = el.getClientRects().length;
        if (spec.scroll) out.scroll = { clientWidth: el.clientWidth, clientHeight: el.clientHeight, scrollWidth: el.scrollWidth, scrollHeight: el.scrollHeight };
        if (spec.box) out.box = { naturalWidth: el.naturalWidth || 0, naturalHeight: el.naturalHeight || 0 };
        if (spec.style) { out.style = {}; for (const key of spec.style) out.style[key] = style[key]; }
        if (spec.attr) { out.attr = {}; for (const key of spec.attr) out.attr[key] = el.getAttribute(key); }
        return out;
      });
      return { unresolved: drawn.unresolved.slice(0, 50), text: doc.body.innerText.slice(0, 500), probes };
    })()`);
    await png(`${row.file}-${width}-card.png`);
    record.files.card = `${row.file}-${width}-card.png`;
    console.log("captured", row.id, width);
    } catch (error) {
      record.cardError = String(error);
      console.log("card fail", row.id, width, record.cardError);
    }
  }
}
}

let metrics = observations.metrics || null;
const plates = observations.plates || {};
if (wantMetrics) {
await size(1600, 1000);
await open(`${origin}/blank.html`);
const jobs = [];
for (const row of rows) for (const [width] of widths) jobs.push({ file: row.file, id: row.id, width, sample: row.sample || null });
metrics = await evaluate(`(async () => {
  const jobs = ${JSON.stringify(jobs)};
  const crop = ${JSON.stringify(crop)};
  const load = (name) => new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(Error(name));
    image.src = ${JSON.stringify(origin + "/evidence/raw/")} + name;
  });
  const pixels = (image) => {
    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(image, 0, 0);
    return ctx.getImageData(0, 0, canvas.width, canvas.height);
  };
  const nonblank = (image) => {
    let n = 0;
    for (let i = 0; i < image.data.length; i += 4) if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
    return n;
  };
  const compare = (a, b) => {
    const w = Math.min(a.width, b.width, crop.w), h = Math.min(a.height, b.height, crop.h);
    let n = 0;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const i = (y * a.width + x) * 4, j = (y * b.width + x) * 4;
      const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
      if (d > 20) n++;
    }
    return { mismatch: n, cropPixels: w * h, ratio: w * h ? n / (w * h) : 1 };
  };
  const at = (image, point) => {
    if (!point || point.y >= image.height || point.x >= image.width) return null;
    const i = (point.y * image.width + point.x) * 4;
    return [image.data[i], image.data[i + 1], image.data[i + 2]];
  };
  const out = {};
  const one = async (name) => {
    try { return pixels(await load(name)); } catch (error) { return null; }
  };
  for (const job of jobs) {
    const chrome = await one(job.file + "-" + job.width + "-chrome.png");
    const card = await one(job.file + "-" + job.width + "-card.png");
    const negative = await one(job.file + "-" + job.width + "-negative.png");
    const focused = await one(job.file + "-" + job.width + "-focused.png");
    out[job.id + ":" + job.width] = {
      size: { chrome: chrome && [chrome.width, chrome.height], card: card && [card.width, card.height] },
      nonblank: { chrome: chrome && nonblank(chrome), card: card && nonblank(card), negative: negative && nonblank(negative) },
      card: chrome && card ? compare(chrome, card) : null,
      negative: chrome && negative ? compare(chrome, negative) : null,
      focus: chrome && focused ? compare(chrome, focused) : null,
      sample: { chrome: chrome && at(chrome, job.sample), card: card && at(card, job.sample), negative: negative && at(negative, job.sample) },
    };
  }
  return out;
})()`);

for (const [width] of widths) {
  await size(1180, 16 * 100 + 36);
  await open(`${origin}/blank.html`);
  const plate = await evaluate(`(async () => {
    const rows = ${JSON.stringify(rows.map((row) => ({ id: row.id, file: row.file })))};
    const width = ${width};
    const canvas = document.createElement("canvas");
    canvas.width = 1280; canvas.height = 36 + rows.length * 100;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
    ctx.fillText("Chrome " + width + "    card    difference>20", 8, 22);
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/evidence/raw/")} + name;
    });
    for (let index = 0; index < rows.length; index++) {
      const y = 36 + index * 100;
      ctx.fillStyle = "#333"; ctx.font = "12px sans-serif";
      ctx.fillText(rows[index].id, 8, y + 40);
      const chrome = await load(rows[index].file + "-" + width + "-chrome.png").catch(() => null);
      const card = await load(rows[index].file + "-" + width + "-card.png").catch(() => null);
      if (chrome) ctx.drawImage(chrome, 0, 0, 360, 92, 180, y + 4, 360, 92);
      if (card) ctx.drawImage(card, 0, 0, 360, 92, 550, y + 4, 360, 92);
      if (!chrome || !card) continue;
      const a = document.createElement("canvas"); a.width = 360; a.height = 92;
      const b = document.createElement("canvas"); b.width = 360; b.height = 92;
      a.getContext("2d").drawImage(chrome, 0, 0, 360, 92, 0, 0, 360, 92);
      b.getContext("2d").drawImage(card, 0, 0, 360, 92, 0, 0, 360, 92);
      const pa = a.getContext("2d").getImageData(0, 0, 360, 92);
      const pb = b.getContext("2d").getImageData(0, 0, 360, 92);
      const diff = a.getContext("2d").createImageData(360, 92);
      for (let i = 0; i < pa.data.length; i += 4) {
        const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
        diff.data[i] = d > 20 ? 220 : 245; diff.data[i + 1] = d > 20 ? 40 : 245; diff.data[i + 2] = d > 20 ? 40 : 245; diff.data[i + 3] = 255;
      }
      a.getContext("2d").putImageData(diff, 0, 0);
      ctx.drawImage(a, 920, y + 4);
    }
    return canvas.toDataURL("image/png").split(",")[1];
  })()`);
  const name = `plate-${width}.png`;
  writeFileSync(join(root, "evidence", name), Buffer.from(plate, "base64"));
  plates[width] = name;
  console.log("plate", width);
}
}

writeFileSync(join(root, "evidence/observations.json"), JSON.stringify({ ...observations, metrics, plates }, null, 2));
socket.close();
const stopped = new Promise(resolve => browser.once("exit", resolve));
browser.kill();
await stopped;
server.close();
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
console.log("chrome", version.Browser);
