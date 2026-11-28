// Frozen image.fit study. Constants below are fixed before capture.
// Production card: schema v1 image-fit model + bundled modelDocument drawModel.
// Candidate: archiveDocument + buildPlan/replay from the wrapper study.
// Reference: handwritten HTML, same fixed box, not produced by the card.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync, crc32 } from "node:zlib";
import { buildPlan, replay } from "../../wrapper-followup/web/wrapper.mjs";
import { archiveDocument } from "../../wrapper-followup/web/archive-document.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const modelDir = process.env.MODEL_DIR || join(here, "../../run39-rule-fixtures/evidence/models");
const bundlePath = process.env.BUNDLE || join(here, "../../run39-rule-fixtures/bundle.js");
const phase = process.argv[2] || "all";
const box = { w: 48, h: 32 };
const widths = [[390, 844], [1440, 920]];
const crop = { x: 0, y: 0, w: 360, h: 300 };
const channelDelta = 20;
const nonblankMin = 20;
const rectTol = 1;
const inkTol = 1;
const componentId = "src/image-fit.tsx#Fit";
const modes = ["cover", "contain", "fill", "none", "scale-down"];
const wrongOf = { cover: "contain", contain: "fill", fill: "none", none: "scale-down", "scale-down": "cover" };
const background = [0xe7, 0xe1, 0xd6];
const field = [0x6b, 0x62, 0x58];
const featureColor = [0xff, 0x00, 0xff];
const corners = {
  tl: [0xff, 0x17, 0x44],
  tr: [0x00, 0xc8, 0x53],
  bl: [0x29, 0x79, 0xff],
  br: [0xff, 0xea, 0x00],
};
const assets = {
  landscape: { w: 96, h: 48, corner: 14, feature: { x: 20, y: 6, w: 14, h: 10 } },
  portrait: { w: 48, h: 96, corner: 14, feature: { x: 6, y: 22, w: 10, h: 14 } },
  small: { w: 16, h: 16, corner: 4, feature: { x: 4, y: 10, w: 4, h: 3 } },
};
const assetNames = Object.keys(assets);

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function fileSha(path) {
  return sha256(readFileSync(path));
}
function cssFor(mode) {
  return `.crop { width: ${box.w}px; height: ${box.h}px; object-fit: ${mode}; background-color: #e7e1d6; }\n`;
}
function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const sum = Buffer.alloc(4);
  sum.writeUInt32BE(crc32(body) >>> 0);
  return Buffer.concat([len, body, sum]);
}
function paint(spec) {
  const { w, h, corner, feature } = spec;
  const rgb = Buffer.alloc(w * h * 3, 0);
  const fill = (x, y, rw, rh, color) => {
    for (let yy = y; yy < y + rh; yy++) {
      for (let xx = x; xx < x + rw; xx++) {
        if (xx < 0 || yy < 0 || xx >= w || yy >= h) continue;
        const i = (yy * w + xx) * 3;
        rgb[i] = color[0];
        rgb[i + 1] = color[1];
        rgb[i + 2] = color[2];
      }
    }
  };
  fill(0, 0, w, h, field);
  fill(0, 0, corner, corner, corners.tl);
  fill(w - corner, 0, corner, corner, corners.tr);
  fill(0, h - corner, corner, corner, corners.bl);
  fill(w - corner, h - corner, corner, corner, corners.br);
  fill(feature.x, feature.y, feature.w, feature.h, featureColor);
  return rgb;
}
function pngBytes(w, h, rgb) {
  const raw = Buffer.alloc((1 + w * 3) * h);
  for (let y = 0; y < h; y++) {
    const row = y * (1 + w * 3);
    raw[row] = 0;
    rgb.copy(raw, row + 1, y * w * 3, (y + 1) * w * 3);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
function readIhdr(bytes) {
  return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20) };
}
function at(rgb, w, x, y) {
  const i = (y * w + x) * 3;
  return [rgb[i], rgb[i + 1], rgb[i + 2]];
}
function sameColor(a, b) {
  return a[0] === b[0] && a[1] === b[1] && a[2] === b[2];
}
function predict(fit, iw, ih, bw = box.w, bh = box.h) {
  let scaleX;
  let scaleY;
  let cw;
  let ch;
  if (fit === "fill") {
    scaleX = bw / iw;
    scaleY = bh / ih;
    cw = bw;
    ch = bh;
  } else if (fit === "none" || (fit === "scale-down" && iw <= bw && ih <= bh)) {
    scaleX = 1;
    scaleY = 1;
    cw = iw;
    ch = ih;
  } else if (fit === "cover") {
    const scale = Math.max(bw / iw, bh / ih);
    scaleX = scale;
    scaleY = scale;
    cw = iw * scale;
    ch = ih * scale;
  } else {
    const scale = Math.min(bw / iw, bh / ih);
    scaleX = scale;
    scaleY = scale;
    cw = iw * scale;
    ch = ih * scale;
  }
  const x = (bw - cw) / 2;
  const y = (bh - ch) / 2;
  const left = Math.max(0, x);
  const top = Math.max(0, y);
  const right = Math.min(bw, x + cw);
  const bottom = Math.min(bh, y + ch);
  return {
    x, y, w: cw, h: ch, scaleX, scaleY,
    visible: { x: left, y: top, w: right - left, h: bottom - top },
  };
}
function nearGeom(a, b, tol = 1e-9) {
  return Math.abs(a.x - b.x) <= tol && Math.abs(a.y - b.y) <= tol
    && Math.abs(a.w - b.w) <= tol && Math.abs(a.h - b.h) <= tol
    && Math.abs(a.scaleX - b.scaleX) <= tol && Math.abs(a.scaleY - b.scaleY) <= tol;
}
function flipped(rgb, w, h, horizontal) {
  const out = Buffer.alloc(rgb.length);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const sx = horizontal ? w - 1 - x : x;
      const sy = horizontal ? y : h - 1 - y;
      const i = (y * w + x) * 3;
      const j = (sy * w + sx) * 3;
      out[i] = rgb[j];
      out[i + 1] = rgb[j + 1];
      out[i + 2] = rgb[j + 2];
    }
  }
  return out;
}

const assetDir = join(here, "assets");
const referenceDir = join(here, "references");
const rawDir = join(here, "raw");
mkdirSync(assetDir, { recursive: true });
mkdirSync(referenceDir, { recursive: true });
mkdirSync(rawDir, { recursive: true });

const painted = {};
const files = {};
for (const name of assetNames) {
  const spec = assets[name];
  const rgb = paint(spec);
  const bytes = pngBytes(spec.w, spec.h, rgb);
  const ihdr = readIhdr(bytes);
  if (ihdr.w !== spec.w || ihdr.h !== spec.h) throw Error(`IHDR ${name}`);
  if (!bytes.toString("base64").startsWith("iVBORw0KGgo")) throw Error(`PNG signature ${name}`);
  const path = join(assetDir, `${name}.png`);
  writeFileSync(path, bytes);
  painted[name] = rgb;
  files[name] = { sha256: sha256(bytes), ...ihdr };
  const specFeature = spec.feature;
  const checks = {
    cornerTL: sameColor(at(rgb, spec.w, 0, 0), corners.tl),
    cornerTR: sameColor(at(rgb, spec.w, spec.w - 1, 0), corners.tr),
    cornerBL: sameColor(at(rgb, spec.w, 0, spec.h - 1), corners.bl),
    cornerBR: sameColor(at(rgb, spec.w, spec.w - 1, spec.h - 1), corners.br),
    feature: sameColor(at(rgb, spec.w, specFeature.x + 1, specFeature.y + 1), featureColor),
    asymmetricX: !rgb.equals(flipped(rgb, spec.w, spec.h, true)),
    asymmetricY: !rgb.equals(flipped(rgb, spec.w, spec.h, false)),
    offCenter: Math.abs(specFeature.x + specFeature.w / 2 - spec.w / 2) > 2
      || Math.abs(specFeature.y + specFeature.h / 2 - spec.h / 2) > 2,
  };
  if (Object.values(checks).some((ok) => !ok)) throw Error(`asset ${name} ${JSON.stringify(checks)}`);
}
if (!(assets.landscape.w > assets.landscape.h && (assets.landscape.w > box.w || assets.landscape.h > box.h))) throw Error("landscape");
if (!(assets.portrait.h > assets.portrait.w && (assets.portrait.w > box.w || assets.portrait.h > box.h))) throw Error("portrait");
if (!(assets.small.w < box.w && assets.small.h < box.h)) throw Error("small");

const geometry = {};
const identical = {};
for (const name of assetNames) {
  geometry[name] = {};
  identical[name] = [];
  for (const mode of modes) geometry[name][mode] = predict(mode, assets[name].w, assets[name].h);
  for (let i = 0; i < modes.length; i++) {
    for (let j = i + 1; j < modes.length; j++) {
      if (nearGeom(geometry[name][modes[i]], geometry[name][modes[j]])) identical[name].push([modes[i], modes[j]]);
    }
  }
}
const pairwise = {};
for (let i = 0; i < modes.length; i++) {
  for (let j = i + 1; j < modes.length; j++) {
    const a = modes[i];
    const b = modes[j];
    const differed = assetNames.filter((name) => !nearGeom(geometry[name][a], geometry[name][b]));
    pairwise[`${a}|${b}`] = { differed, identicalOn: assetNames.filter((name) => !differed.includes(name)) };
    if (!differed.length) throw Error(`fixture does not separate ${a} from ${b}`);
  }
}

const modelText = {};
const modelSha = {};
for (const [width] of widths) {
  const path = join(modelDir, `image-fit-${width}.json`);
  modelText[width] = readFileSync(path, "utf8");
  modelSha[width] = sha256(modelText[width]);
}
const parsedModel = JSON.parse(modelText[390]);
if (parsedModel.schemaVersion !== 1) throw Error("model is not schema v1");
const plans = {};
for (const name of assetNames) {
  const dataUri = `data:image/png;base64,${readFileSync(join(assetDir, `${name}.png`)).toString("base64")}`;
  plans[name] = {};
  for (const mode of modes) {
    const plan = buildPlan(parsedModel, cssFor(mode), { "./mark.png": dataUri });
    const fitFact = plan.nodes[0]?.facts?.find((fact) => fact.meaning === "image.fit");
    const authored = fitFact?.fields?.fit;
    if (authored?.property !== "object-fit" || authored.value !== mode) {
      throw Error(`buildPlan did not keep object-fit ${mode}: ${JSON.stringify(plan.nodes[0]?.facts)}`);
    }
    plans[name][mode] = plan;
  }
}
for (const name of assetNames) {
  for (const mode of modes) {
    const html = `<!doctype html>\n<meta charset="utf-8">\n<style>\n  * { box-sizing: border-box }\n  html, body { margin: 0; background: #fff }\n  body { font: 16px system-ui, sans-serif }\n${cssFor(mode)}</style>\n<section><img class="crop" src="/assets/${name}.png" alt="Mark"></section>\n`;
    writeFileSync(join(referenceDir, `${name}-${mode}.html`), html);
  }
}
const precheck = {
  box, modes, wrongOf, channelDelta, nonblankMin, rectTol, inkTol, crop, widths,
  assets: files,
  geometry, identical, pairwise,
  modelSha,
  extractor: parsedModel.extractor,
  wrapperSha256: fileSha(fileURLToPath(new URL("../../wrapper-followup/web/wrapper.mjs", import.meta.url))),
  archiveSha256: fileSha(fileURLToPath(new URL("../../wrapper-followup/web/archive-document.mjs", import.meta.url))),
  bundleSha256: fileSha(bundlePath),
};
writeFileSync(join(here, "precheck.json"), JSON.stringify(precheck, null, 2));
console.log("precheck", JSON.stringify({ identical, pairwise: Object.fromEntries(Object.entries(pairwise).map(([k, v]) => [k, v.differed])) }));
if (phase === "precheck") process.exit(0);

const specs = [{ name: "img", sel: "img", rect: true, attr: ["alt", "src"], box: true, style: ["objectFit", "objectPosition", "width", "height", "backgroundColor"] }];
function probeSource(rootExpr) {
  return `(root => {
    const specs = ${JSON.stringify(specs)};
    const policy = root.querySelector('meta[http-equiv="Content-Security-Policy" i]')?.content ?? null;
    const probes = specs.map((spec) => {
      const all = [...root.querySelectorAll(spec.sel)];
      const el = all[0];
      if (!el) return { name: spec.name, missing: true, count: all.length };
      const style = root.defaultView.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const out = { name: spec.name, tag: el.tagName, rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height } };
      out.box = { naturalWidth: el.naturalWidth || 0, naturalHeight: el.naturalHeight || 0, complete: !!el.complete };
      out.style = {};
      for (const key of spec.style) out.style[key] = style[key];
      out.attr = {};
      for (const key of spec.attr) {
        const value = el.getAttribute(key);
        out.attr[key] = key === "src" && value && value.startsWith("data:") ? value.slice(0, 32) + ":" + value.length : value;
      }
      return out;
    });
    return { policy, probes };
  })(${rootExpr})`;
}

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json", ".png": "image/png", ".css": "text/css" };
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
  if (url.pathname === "/bundle.js") {
    res.setHeader("content-type", "text/javascript");
    return res.end(readFileSync(bundlePath));
  }
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  const file = join(here, rel);
  if (!file.startsWith(here) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `fit-chrome-${process.pid}`);
mkdirSync(profile, { recursive: true });
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const observations = { origin, widths: {} };
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(rawDir, name), bytes);
  hashes[name] = sha256(bytes);
  return hashes[name];
}

try {
  const wsUrl = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("chrome debugging port did not open\n" + debugLog)), 20000);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (match) { clearTimeout(timer); resolve(match[0]); }
    });
  });
  const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
  observations.browser = version.Browser || version["User-Agent"] || null;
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
    await evaluate(`Promise.all([...document.images].map((img) => img.decode ? img.decode().catch(() => {}) : null))`);
    await evaluate("new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
  }
  async function png(name) {
    const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true }, sessionId);
    writePng(name, data);
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }
  const replaySource = replay.toString();
  async function draw(width) {
    return evaluate(`(() => {
      const model = dui.readModel(${JSON.stringify(modelText[width])});
      const drawn = dui.drawModel(model, ${JSON.stringify(componentId)});
      return { html: drawn.html, unresolved: drawn.unresolved };
    })()`);
  }
  async function mount(width, height, html, plan) {
    return evaluate(`(async () => {
      const replay = (0, eval)("(" + ${JSON.stringify(replaySource)} + ")");
      const plan = ${JSON.stringify(plan)};
      const frame = document.querySelector("#card");
      frame.style.width = "${width}px";
      frame.style.height = "${height}px";
      const ready = new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(Error("srcdoc timeout")), 5000);
        frame.onload = () => { clearTimeout(timer); resolve(true); };
      });
      frame.srcdoc = ${JSON.stringify(html)};
      await ready;
      const doc = frame.contentDocument;
      if (doc.fonts) await doc.fonts.ready;
      replay(doc, plan);
      const images = [...doc.images];
      await Promise.race([
        Promise.all(images.map((img) => img.complete ? true : new Promise((resolve) => {
          img.addEventListener("load", () => resolve(true), { once: true });
          img.addEventListener("error", () => resolve(false), { once: true });
        }))),
        new Promise((resolve) => setTimeout(resolve, 3000)),
      ]);
      await Promise.all([...doc.images].map((img) => img.decode ? img.decode().catch(() => {}) : null));
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const seen = ${probeSource("document.querySelector('#card').contentDocument")};
      seen.images = doc.images.length;
      return seen;
    })()`);
  }

  for (const [width, height] of widths) {
    await size(width, height);
    await open(`${origin}/harness.html`);
    const drawn = await draw(width);
    const slot = observations.widths[width] = { unresolved: drawn.unresolved, assets: {} };
    console.log("drawn", width, "unresolved", drawn.unresolved.length);
    for (const name of assetNames) {
      slot.assets[name] = {};
      for (const mode of modes) {
        const key = `${width}-${name}-${mode}`;
        const cell = {};
        await open(`${origin}/references/${name}-${mode}.html`);
        cell.chrome = await evaluate(probeSource("document"));
        await png(`${key}-chrome.png`);
        await open(`${origin}/references/${name}-${mode}.html`);
        cell.chromeRepeat = await evaluate(probeSource("document"));
        await png(`${key}-chrome-repeat.png`);
        const plan = plans[name][mode];
        let archived = null;
        let archiveError = null;
        try { archived = archiveDocument(drawn.html, plan); }
        catch (error) { archiveError = String(error && error.stack || error); }
        cell.archiveError = archiveError;
        cell.archiveChanged = archived != null && archived !== drawn.html;
        if (archived) {
          await open(`${origin}/harness.html`);
          cell.archive = await mount(width, height, archived, plan);
          await png(`${key}-archive.png`);
          await open(`${origin}/harness.html`);
          cell.archiveRepeat = await mount(width, height, archived, plan);
          await png(`${key}-archive-repeat.png`);
        }
        const wrong = wrongOf[mode];
        const wrongPlan = plans[name][wrong];
        let wrongHtml = null;
        try { wrongHtml = archiveDocument(drawn.html, wrongPlan); }
        catch (error) { cell.wrongError = String(error && error.stack || error); }
        if (wrongHtml) {
          await open(`${origin}/harness.html`);
          cell.wrong = await mount(width, height, wrongHtml, wrongPlan);
          await png(`${key}-wrong.png`);
          cell.wrongMode = wrong;
        }
        slot.assets[name][mode] = cell;
        console.log("captured", key, cell.archive ? "archive" : "no-archive", cell.chrome?.probes?.[0]?.box || null);
      }
    }
  }

  writeFileSync(join(here, "observations.json"), JSON.stringify(observations, null, 2));
  await size(1600, 1200);
  await open(`${origin}/blank.html`);
  const metrics = await evaluate(`(async () => {
    const widths = ${JSON.stringify(widths.map(([width]) => width))};
    const names = ${JSON.stringify(assetNames)};
    const modes = ${JSON.stringify(modes)};
    const crop = ${JSON.stringify(crop)};
    const delta = ${channelDelta};
    const bg = ${JSON.stringify(background)};
    const origin = ${JSON.stringify(origin + "/raw/")};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = origin + name;
    });
    const pixels = (image) => {
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      return ctx.getImageData(0, 0, canvas.width, canvas.height);
    };
    const compare = (a, b, region) => {
      if (!a || !b || !region) return null;
      const x0 = region.x, y0 = region.y;
      const w = Math.min(a.width - x0, b.width - x0, region.w);
      const h = Math.min(a.height - y0, b.height - y0, region.h);
      if (w <= 0 || h <= 0) return { mismatch: null, width: w, height: h, pixels: 0, ratio: 1 };
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((y0 + y) * a.width + x0 + x) * 4, j = ((y0 + y) * b.width + x0 + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h, pixels: w * h, ratio: n / (w * h) };
    };
    const nonblank = (image, region) => {
      if (!image || !region) return null;
      let n = 0;
      const w = Math.min(image.width - region.x, region.w);
      const h = Math.min(image.height - region.y, region.h);
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((region.y + y) * image.width + region.x + x) * 4;
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const ink = (image, region) => {
      if (!image || !region) return null;
      let minX = Infinity, minY = Infinity, maxX = -1, maxY = -1, n = 0;
      const w = Math.min(image.width - region.x, region.w);
      const h = Math.min(image.height - region.y, region.h);
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((region.y + y) * image.width + region.x + x) * 4;
        const d = Math.max(Math.abs(image.data[i] - bg[0]), Math.abs(image.data[i + 1] - bg[1]), Math.abs(image.data[i + 2] - bg[2]));
        if (d > delta) {
          n++;
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
        }
      }
      return { pixels: n, box: maxX < 0 ? null : { x: minX, y: minY, w: maxX - minX + 1, h: maxY - minY + 1 } };
    };
    const one = async (name) => { try { return pixels(await load(name)); } catch (error) { return { error: String(error) }; } };
    const out = {};
    for (const width of widths) {
      out[width] = {};
      for (const name of names) {
        const loaded = {};
        for (const mode of modes) {
          const key = width + "-" + name + "-" + mode;
          loaded[mode] = {
            chrome: await one(key + "-chrome.png"),
            repeat: await one(key + "-chrome-repeat.png"),
            archive: await one(key + "-archive.png"),
            archiveRepeat: await one(key + "-archive-repeat.png"),
            wrong: await one(key + "-wrong.png"),
          };
        }
        const fitOf = (image) => image && image.width ? { x: 0, y: 0, w: ${box.w}, h: ${box.h} } : null;
        const pack = (mode, regionOf) => {
          const item = loaded[mode];
          const region = (image) => regionOf(image);
          return {
            chromeRepeat: compare(item.chrome, item.repeat, region(item.chrome)),
            archiveVsChrome: compare(item.archive, item.chrome, region(item.chrome)),
            archiveRepeat: compare(item.archive, item.archiveRepeat, region(item.chrome)),
            wrongVsChrome: compare(item.wrong, item.chrome, region(item.chrome)),
            nonblank: {
              chrome: nonblank(item.chrome, region(item.chrome)),
              archive: nonblank(item.archive, region(item.archive)),
              wrong: nonblank(item.wrong, region(item.wrong)),
            },
            ink: regionOf === fitOf ? {
              chrome: ink(item.chrome, region(item.chrome)),
              archive: ink(item.archive, region(item.archive)),
              wrong: ink(item.wrong, region(item.wrong)),
            } : undefined,
            size: {
              chrome: item.chrome && item.chrome.width ? [item.chrome.width, item.chrome.height] : null,
              archive: item.archive && item.archive.width ? [item.archive.width, item.archive.height] : null,
              wrong: item.wrong && item.wrong.width ? [item.wrong.width, item.wrong.height] : null,
            },
          };
        };
        const wholeOf = (image) => image && image.width ? { x: 0, y: 0, w: image.width, h: image.height } : null;
        const cropOf = (image) => image && image.width ? crop : null;
        const cells = {};
        for (const mode of modes) {
          cells[mode] = { fit: pack(mode, fitOf), crop: pack(mode, cropOf), whole: pack(mode, wholeOf) };
        }
        const matrix = {};
        for (const a of modes) {
          matrix[a] = {};
          for (const b of modes) {
            matrix[a][b] = compare(loaded[a].chrome, loaded[b].chrome, fitOf(loaded[a].chrome));
          }
        }
        out[width][name] = { cells, matrix };
      }
    }
    return out;
  })()`);
  console.log("metrics", metrics && Object.keys(metrics));

  function arm(seen) {
    const img = seen?.probes?.find((probe) => probe.name === "img") || null;
    if (!img) return null;
    return {
      missing: !!img.missing,
      rect: img.rect || null,
      natural: img.box || null,
      objectFit: img.style?.objectFit || null,
      objectPosition: img.style?.objectPosition || null,
      width: img.style?.width || null,
      height: img.style?.height || null,
      backgroundColor: img.style?.backgroundColor || null,
      alt: img.attr?.alt ?? null,
      policy: seen.policy || null,
    };
  }
  function nearRect(a, b, tol = rectTol) {
    return !!a && !!b && Math.abs(a.x - b.x) <= tol && Math.abs(a.y - b.y) <= tol
      && Math.abs(a.width - b.width) <= tol && Math.abs(a.height - b.height) <= tol;
  }
  function nearInk(measured, predicted) {
    if (!measured || !predicted) return false;
    return Math.abs(measured.x - predicted.x) <= inkTol
      && Math.abs(measured.y - predicted.y) <= inkTol
      && Math.abs(measured.w - predicted.w) <= inkTol
      && Math.abs(measured.h - predicted.h) <= inkTol;
  }
  function withinRepeat(candidate, repeat) {
    if (candidate == null || repeat == null) return null;
    return candidate <= repeat;
  }

  const report = { widths: {} };
  const modeRollup = Object.fromEntries(modes.map((mode) => [mode, { failures: [] }]));
  for (const [width] of widths) {
    const seenWidth = observations.widths[width];
    const metricWidth = metrics[width];
    const row = { assets: {} };
    for (const name of assetNames) {
      row.assets[name] = { modes: {} };
      for (const mode of modes) {
        const seen = seenWidth.assets[name][mode];
        const metric = metricWidth[name].cells[mode];
        const chrome = arm(seen.chrome);
        const chromeRepeat = arm(seen.chromeRepeat);
        const archive = arm(seen.archive);
        const archiveRepeat = arm(seen.archiveRepeat);
        const wrong = arm(seen.wrong);
        const predicted = geometry[name][mode];
        const wrongMode = wrongOf[mode];
        const chromePair = metricWidth[name].matrix[mode][wrongMode];
        const repeatFit = metric.fit.chromeRepeat?.mismatch ?? null;
        const modesDiffer = chromePair?.mismatch != null && repeatFit != null && chromePair.mismatch > repeatFit;
        const checks = {
          "natural-chrome": chrome?.natural?.naturalWidth === assets[name].w && chrome?.natural?.naturalHeight === assets[name].h,
          "natural-archive": !!archive?.natural && archive.natural.naturalWidth === assets[name].w && archive.natural.naturalHeight === assets[name].h,
          "object-fit-chrome": chrome?.objectFit === mode,
          "object-fit-archive": archive?.objectFit === mode,
          "object-fit-wrong": wrong?.objectFit === wrongMode,
          "rect-fixed": nearRect(chrome?.rect, { x: 0, y: 0, width: box.w, height: box.h }, rectTol),
          "rect-archive": nearRect(archive?.rect, chrome?.rect, rectTol),
          "rect-repeat": nearRect(chromeRepeat?.rect, chrome?.rect, 0),
          "ink-chrome": nearInk(metric.fit.ink?.chrome?.box, predicted.visible),
          "ink-archive": nearInk(metric.fit.ink?.archive?.box, predicted.visible),
          "content-nonblank": (metric.fit.ink?.chrome?.pixels || 0) > nonblankMin && (metric.fit.ink?.archive?.pixels || 0) > nonblankMin,
          "positive-fit": withinRepeat(metric.fit.archiveVsChrome?.mismatch, repeatFit) === true,
          "positive-crop": withinRepeat(metric.crop.archiveVsChrome?.mismatch, metric.crop.chromeRepeat?.mismatch) === true,
          "positive-whole": withinRepeat(metric.whole.archiveVsChrome?.mismatch, metric.whole.chromeRepeat?.mismatch) === true,
          "archive-repeat-fit": withinRepeat(metric.fit.archiveRepeat?.mismatch, repeatFit) === true,
          "wrong-control": modesDiffer
            ? (metric.fit.wrongVsChrome?.mismatch ?? 0) > repeatFit
            : withinRepeat(metric.fit.wrongVsChrome?.mismatch, repeatFit) === true,
        };
        for (const [check, ok] of Object.entries(checks)) if (!ok) modeRollup[mode].failures.push(`${width}:${name}:${check}`);
        row.assets[name].modes[mode] = {
          wrongMode,
          modesDiffer,
          predicted,
          arms: { chrome, chromeRepeat, archive, archiveRepeat, wrong },
          pixels: metric,
          checks,
        };
      }
    }
    const matrix = {};
    for (const a of modes) {
      matrix[a] = {};
      for (const b of modes) {
        const perAsset = {};
        for (const name of assetNames) {
          const pair = metricWidth[name].matrix[a][b];
          const repeat = metricWidth[name].cells[a].fit.chromeRepeat?.mismatch ?? 0;
          perAsset[name] = {
            mismatch: pair?.mismatch ?? null,
            pixels: pair?.pixels ?? null,
            distinguishable: pair?.mismatch != null && pair.mismatch > repeat,
          };
        }
        const archivePerAsset = {};
        for (const name of assetNames) {
          const compared = a === b
            ? metricWidth[name].cells[a].fit.archiveVsChrome
            : null;
          archivePerAsset[name] = compared ? { mismatch: compared.mismatch, pixels: compared.pixels } : undefined;
        }
        matrix[a][b] = {
          chrome: perAsset,
          distinguishableOn: Object.entries(perAsset).filter(([, v]) => v.distinguishable).map(([k]) => k),
          identicalOn: Object.entries(perAsset).filter(([, v]) => v.mismatch === 0).map(([k]) => k),
          diagonalArchive: a === b ? archivePerAsset : undefined,
        };
      }
    }
    report.widths[width] = { unresolved: seenWidth.unresolved, assets: row.assets, matrix };
  }

  const measuredPairs = {};
  for (let i = 0; i < modes.length; i++) {
    for (let j = i + 1; j < modes.length; j++) {
      const a = modes[i];
      const b = modes[j];
      const on = new Set();
      for (const [width] of widths) {
        for (const name of report.widths[width].matrix[a][b].distinguishableOn) on.add(`${width}:${name}`);
      }
      measuredPairs[`${a}|${b}`] = [...on];
    }
  }
  const pairwisePass = Object.values(measuredPairs).every((list) => list.length > 0);
  for (const mode of modes) {
    modeRollup[mode].accepted = pairwisePass && modeRollup[mode].failures.length === 0;
  }

  const confusion = {};
  for (const [width] of widths) {
    confusion[width] = Object.fromEntries(modes.map((mode) => [mode, Object.fromEntries(modes.map((other) => [other, 0]))]));
    for (const name of assetNames) {
      for (const mode of modes) {
        const cell = report.widths[width].assets[name].modes[mode];
        cell.selfDistance = cell.pixels.fit.archiveVsChrome?.mismatch ?? null;
      }
    }
  }

  await open(`${origin}/blank.html`);
  const cross = await evaluate(`(async () => {
    const widths = ${JSON.stringify(widths.map(([w]) => w))};
    const names = ${JSON.stringify(assetNames)};
    const modes = ${JSON.stringify(modes)};
    const delta = ${channelDelta};
    const origin = ${JSON.stringify(origin + "/raw/")};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = origin + name;
    });
    const pixels = async (name) => {
      try {
        const image = await load(name);
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        ctx.drawImage(image, 0, 0);
        return ctx.getImageData(0, 0, ${box.w}, ${box.h});
      } catch { return null; }
    };
    const mismatch = (a, b) => {
      if (!a || !b) return null;
      let n = 0;
      for (let i = 0; i < a.data.length; i += 4) {
        const d = Math.max(Math.abs(a.data[i] - b.data[i]), Math.abs(a.data[i + 1] - b.data[i + 1]), Math.abs(a.data[i + 2] - b.data[i + 2]));
        if (d > delta) n++;
      }
      return n;
    };
    const out = {};
    for (const width of widths) {
      out[width] = {};
      for (const name of names) {
        out[width][name] = {};
        const chrome = {};
        const archive = {};
        for (const mode of modes) {
          const key = width + "-" + name + "-" + mode;
          chrome[mode] = await pixels(key + "-chrome.png");
          archive[mode] = await pixels(key + "-archive.png");
        }
        for (const actual of modes) {
          out[width][name][actual] = {};
          for (const guessed of modes) out[width][name][actual][guessed] = mismatch(archive[actual], chrome[guessed]);
        }
      }
    }
    return out;
  })()`);

  for (const [width] of widths) {
    for (const name of assetNames) {
      for (const mode of modes) {
        const distances = cross[width][name][mode];
        let best = [];
        let bestN = Infinity;
        for (const other of modes) {
          const n = distances[other];
          if (n == null) continue;
          if (n < bestN) { bestN = n; best = [other]; }
          else if (n === bestN) best.push(other);
        }
        const cell = confusion[width][mode];
        if (best.length === 1) cell[best[0]] += 1;
        report.widths[width].assets[name].modes[mode].nearest = { modes: best, mismatch: bestN, distances };
      }
    }
  }

  const summary = {
    boat: process.env.BOAT_ID || null,
    browser: observations.browser,
    node: process.version,
    pairwisePass,
    measuredPairs,
    predictedIdentical: identical,
    modes: modeRollup,
    confusion,
  };

  const plates = {};
  async function plate(name, expression) {
    await open(`${origin}/blank.html`);
    const data = await evaluate(expression);
    const file = join(here, name);
    writeFileSync(file, Buffer.from(data, "base64"));
    plates[name] = sha256(readFileSync(file));
    console.log("plate", name);
  }
  for (const [width] of widths) {
    await size(1700, 900);
    await plate(`plate-chrome-${width}.png`, `(async () => {
      const modes = ${JSON.stringify(modes)};
      const names = ${JSON.stringify(assetNames)};
      const zoom = 4;
      const cell = ${box.w} * zoom;
      const rowH = ${box.h} * zoom;
      const canvas = document.createElement("canvas");
      canvas.width = 120 + modes.length * (cell + 12);
      canvas.height = 48 + names.length * (rowH + 28);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "14px sans-serif";
      modes.forEach((mode, i) => ctx.fillText(mode, 120 + i * (cell + 12), 24));
      const load = (name) => new Promise((resolve) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => resolve(null);
        image.src = ${JSON.stringify(origin + "/raw/")} + name;
      });
      for (let r = 0; r < names.length; r++) {
        ctx.fillStyle = "#1a1a1a"; ctx.fillText(names[r], 8, 56 + r * (rowH + 28) + 20);
        for (let c = 0; c < modes.length; c++) {
          const image = await load(${JSON.stringify(String(width))} + "-" + names[r] + "-" + modes[c] + "-chrome.png");
          if (image) ctx.drawImage(image, 0, 0, ${box.w}, ${box.h}, 120 + c * (cell + 12), 44 + r * (rowH + 28), cell, rowH);
        }
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    await plate(`plate-archive-${width}.png`, `(async () => {
      const modes = ${JSON.stringify(modes)};
      const names = ${JSON.stringify(assetNames)};
      const zoom = 4;
      const cell = ${box.w} * zoom;
      const rowH = ${box.h} * zoom;
      const canvas = document.createElement("canvas");
      canvas.width = 120 + modes.length * (cell + 12);
      canvas.height = 48 + names.length * (rowH + 28);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "14px sans-serif";
      modes.forEach((mode, i) => ctx.fillText(mode, 120 + i * (cell + 12), 24));
      const load = (name) => new Promise((resolve) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => resolve(null);
        image.src = ${JSON.stringify(origin + "/raw/")} + name;
      });
      for (let r = 0; r < names.length; r++) {
        ctx.fillStyle = "#1a1a1a"; ctx.fillText(names[r], 8, 56 + r * (rowH + 28) + 20);
        for (let c = 0; c < modes.length; c++) {
          const image = await load(${JSON.stringify(String(width))} + "-" + names[r] + "-" + modes[c] + "-archive.png");
          if (image) ctx.drawImage(image, 0, 0, ${box.w}, ${box.h}, 120 + c * (cell + 12), 44 + r * (rowH + 28), cell, rowH);
        }
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    await plate(`plate-matrix-${width}.png`, `(async () => {
      const matrix = ${JSON.stringify(report.widths[width].matrix)};
      const modes = ${JSON.stringify(modes)};
      const canvas = document.createElement("canvas");
      const cell = 150;
      canvas.width = 160 + modes.length * cell;
      canvas.height = 80 + modes.length * cell;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.font = "13px sans-serif";
      modes.forEach((mode, i) => {
        ctx.fillStyle = "#1a1a1a";
        ctx.fillText(mode, 160 + i * cell + 8, 28);
        ctx.fillText(mode, 8, 70 + i * cell + 24);
      });
      for (let r = 0; r < modes.length; r++) for (let c = 0; c < modes.length; c++) {
        const item = matrix[modes[r]][modes[c]];
        const same = r === c;
        const ok = same ? Object.values(item.diagonalArchive).every((v) => v && v.mismatch === 0) : item.distinguishableOn.length > 0;
        ctx.fillStyle = ok ? "#e5f6e8" : "#fde8e6";
        ctx.fillRect(160 + c * cell, 44 + r * cell, cell - 8, cell - 8);
        ctx.fillStyle = "#1a1a1a";
        const lines = same
          ? Object.entries(item.diagonalArchive).map(([name, v]) => name + " " + (v ? v.mismatch : "na"))
          : item.distinguishableOn.length ? ("differs " + item.distinguishableOn.join(",")) : "identical";
        const text = Array.isArray(lines) ? lines : [lines];
        text.forEach((line, i) => ctx.fillText(line, 168 + c * cell, 68 + r * cell + i * 16));
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
  }

  const output = {
    ...precheck,
    summary,
    report,
    hashes,
    plates,
    background, field, feature: featureColor, corners,
  };
  writeFileSync(join(here, "observations.json"), JSON.stringify(observations, null, 2));
  writeFileSync(join(here, "results.json"), JSON.stringify(output, null, 2));
  console.log("summary", JSON.stringify(summary));
} finally {
  browser.kill("SIGKILL");
  server.close();
}
