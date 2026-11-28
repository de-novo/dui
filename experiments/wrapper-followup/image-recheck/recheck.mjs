// image.fit paired recheck. Same frozen PNG, CSS, models, oracle, and wrapper.
// Baseline draws the card unchanged. Restrictive replays on that document.
// Archive calls archiveDocument(html, plan) before the document is mounted,
// then replay(doc, plan). Loopback Chrome only. Writes this directory only.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { buildPlan, replay } from "../web/wrapper.mjs";
import { archiveDocument } from "../web/archive-document.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const harness = process.env.HARNESS || join(homedir(), "run39-rule-fixtures");
const phase = process.argv[2] || "all";
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const fitBox = { x: 0, y: 0, w: 48, h: 32 };
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;
const componentId = "src/image-fit.tsx#Fit";
const raw = join(here, "raw");
const pins = JSON.parse(readFileSync(join(here, "fixtures/manifest.json"), "utf8"));

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function fileSha(path) {
  return sha256(readFileSync(path));
}
function mustMatch(label, actual, expected) {
  if (actual !== expected) throw Error(`${label} hash ${actual} != pinned ${expected}`);
}

const paths = {
  mark: join(harness, "source/pkg/src/mark.png"),
  css: join(harness, "source/pkg/src/image-fit.css"),
  oracle: join(harness, "source/oracle/image-fit.html"),
  negative: join(harness, "source/oracle/image-fit.negative.html"),
  bundle: join(harness, "bundle.js"),
  wrapper: fileURLToPath(new URL("../web/wrapper.mjs", import.meta.url)),
  archive: fileURLToPath(new URL("../web/archive-document.mjs", import.meta.url)),
  registry: fileURLToPath(new URL("../../platform-style-rules/registry.mjs", import.meta.url)),
  table: fileURLToPath(new URL("../../platform-style-rules/table.mjs", import.meta.url)),
};
const markBytes = readFileSync(paths.mark);
const identity = {
  markSha256: sha256(markBytes),
  cssSha256: fileSha(paths.css),
  oracleSha256: fileSha(paths.oracle),
  negativeSha256: fileSha(paths.negative),
  bundleSha256: fileSha(paths.bundle),
  wrapperSha256: fileSha(paths.wrapper),
  archiveSha256: fileSha(paths.archive),
  registrySha256: fileSha(paths.registry),
  tableSha256: fileSha(paths.table),
  models: {},
};
mustMatch("mark.png", identity.markSha256, pins.files["mark.png"]);
mustMatch("image-fit.css", identity.cssSha256, pins.files["image-fit.css"]);
mustMatch("oracle", identity.oracleSha256, pins.files["image-fit.html"]);
mustMatch("negative", identity.negativeSha256, pins.files["image-fit.negative.html"]);
mustMatch("bundle", identity.bundleSha256, pins.harness["bundle.js"]);
mustMatch("wrapper", identity.wrapperSha256, pins.harness["wrapper.mjs"]);
mustMatch("archive-document", identity.archiveSha256, pins.harness["archive-document.mjs"]);
mustMatch("registry", identity.registrySha256, pins.harness["registry.mjs"]);
mustMatch("table", identity.tableSha256, pins.harness["table.mjs"]);
for (const name of ["mark.png", "image-fit.css", "image-fit.html", "image-fit.negative.html"]) {
  const local = name === "image-fit.html" ? "oracle" : name === "image-fit.negative.html" ? "negative" : name === "mark.png" ? "mark" : "css";
  mustMatch(`fixture ${name}`, fileSha(join(here, "fixtures", name)), identity[local === "mark" ? "markSha256" : local === "css" ? "cssSha256" : local === "oracle" ? "oracleSha256" : "negativeSha256"]);
}

const assetMap = { "./mark.png": `data:image/png;base64,${markBytes.toString("base64")}` };
const css = readFileSync(paths.css, "utf8");
const plans = {};
for (const [width] of widths) {
  const modelFile = join(harness, "evidence/models", `image-fit-${width}.json`);
  const modelSha = fileSha(modelFile);
  mustMatch(`model ${width}`, modelSha, pins.files[`image-fit-${width}.json`]);
  mustMatch(`fixture model ${width}`, fileSha(join(here, "fixtures", `image-fit-${width}.json`)), modelSha);
  identity.models[width] = modelSha;
  const model = JSON.parse(readFileSync(modelFile, "utf8"));
  plans[width] = buildPlan(model, css, assetMap);
}
const sampleHtml = `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'"></head><body></body></html>`;
const sampleArchived = archiveDocument(sampleHtml, plans[390]);
if (!sampleArchived.includes("img-src data:")) throw Error("archiveDocument did not allow archive PNG bytes");
if (sampleArchived === sampleHtml) throw Error("archiveDocument returned the restrictive document");
console.log("plan", JSON.stringify({
  nodeCount: plans[390].nodes.length,
  diagnostics: plans[390].diagnostics,
  image: plans[390].nodes[0]?.image && {
    alt: plans[390].nodes[0].image.alt,
    srcBytes: plans[390].nodes[0].image.src.length,
    style: plans[390].nodes[0].image.style,
  },
  objectFit: plans[390].nodes[0]?.facts?.map((fact) => fact.fields),
}));
if (phase === "plan") process.exit(0);

const specs = [
  { name: "img", sel: "img", rect: true, attr: ["alt", "src"], box: true, style: ["objectFit", "objectPosition", "width", "height", "backgroundColor"] },
  { name: "fallback", sel: "section", text: true },
];
function probeSource(rootExpr) {
  return `(rootExpr => {
    const specs = ${JSON.stringify(specs)};
    const policy = rootExpr.querySelector('meta[http-equiv="Content-Security-Policy" i]')?.content ?? null;
    return {
      policy,
      probes: specs.map((spec) => {
        const all = [...rootExpr.querySelectorAll(spec.sel)];
        const el = all[spec.index || 0];
        if (!el) return { name: spec.name, missing: true, count: all.length };
        const style = rootExpr.defaultView.getComputedStyle(el);
        const rect = el.getBoundingClientRect();
        const out = { name: spec.name, tag: el.tagName };
        if (spec.rect) out.rect = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
        if (spec.text) out.text = (el.innerText || el.textContent || "").replace(/\\s+/g, " ").trim();
        if (spec.box) out.box = { naturalWidth: el.naturalWidth || 0, naturalHeight: el.naturalHeight || 0, complete: !!el.complete };
        if (spec.style) {
          out.style = {};
          for (const key of spec.style) out.style[key] = style[key];
          out.inline = { width: el.style.width || "", height: el.style.height || "", objectFit: el.style.objectFit || "", backgroundColor: el.style.backgroundColor || "" };
        }
        if (spec.attr) {
          out.attr = {};
          for (const key of spec.attr) {
            const value = el.getAttribute(key);
            out.attr[key] = key === "src" && value ? (value.startsWith("data:image/png;base64,") ? "data:image/png;base64," + value.length : value) : value;
          }
        }
        return out;
      }),
    };
  })(${rootExpr})`;
}

mkdirSync(raw, { recursive: true });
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
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  const base = rel.startsWith("recheck-raw/") ? raw : harness;
  const file = join(base, rel.startsWith("recheck-raw/") ? rel.slice("recheck-raw/".length) : rel);
  if (!file.startsWith(base) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `image-recheck-chrome-${process.pid}`);
mkdirSync(profile, { recursive: true });
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(raw, name), bytes);
  hashes[name] = sha256(bytes);
  return hashes[name];
}

const observations = { widths: {} };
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
    writePng(name, data);
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }
  const replaySource = replay.toString();

  async function draw(width) {
    await open(`${origin}/harness.html`);
    return evaluate(`(async () => {
      const text = await fetch(${JSON.stringify(`/evidence/models/image-fit-${width}.json`)}).then((response) => {
        if (!response.ok) throw Error("model HTTP " + response.status);
        return response.text();
      });
      const model = dui.readModel(text);
      const drawn = dui.drawModel(model, ${JSON.stringify(componentId)});
      return { html: drawn.html, unresolved: drawn.unresolved };
    })()`);
  }
  async function mount(width, height, html, plan, replayArm) {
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
      let replayed = false;
      if (${replayArm ? "true" : "false"}) {
        replay(doc, plan);
        replayed = true;
        const images = [...doc.images];
        await Promise.race([
          Promise.all(images.map((img) => img.complete ? true : new Promise((resolve) => {
            img.addEventListener("load", () => resolve(true), { once: true });
            img.addEventListener("error", () => resolve(false), { once: true });
          }))),
          new Promise((resolve) => setTimeout(resolve, 3000)),
        ]);
        await Promise.all([...doc.images].map((img) => img.decode ? img.decode().catch(() => {}) : null));
      }
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const seen = ${probeSource("document.querySelector('#card').contentDocument")};
      seen.replayed = replayed;
      seen.images = doc.images.length;
      return seen;
    })()`);
  }

  for (const [width, height] of widths) {
    await size(width, height);
    const slot = observations.widths[width] = { files: {} };
    await open(`${origin}/source/oracle/image-fit.html`);
    slot.chrome = await evaluate(probeSource("document"));
    await png(`image-fit-${width}-chrome.png`);
    slot.files.chrome = `image-fit-${width}-chrome.png`;
    await open(`${origin}/source/oracle/image-fit.html`);
    slot.chromeRepeat = await evaluate(probeSource("document"));
    await png(`image-fit-${width}-chrome-repeat.png`);
    slot.files.chromeRepeat = `image-fit-${width}-chrome-repeat.png`;
    await open(`${origin}/source/oracle/image-fit.negative.html`);
    slot.negative = await evaluate(probeSource("document"));
    await png(`image-fit-${width}-negative.png`);
    slot.files.negative = `image-fit-${width}-negative.png`;

    const drawn = await draw(width);
    slot.unresolved = drawn.unresolved;
    slot.drawnPolicy = (drawn.html.match(/content="([^"]*)"/) || [])[1] || null;
    let archived = null;
    let archiveError = null;
    try {
      archived = archiveDocument(drawn.html, plans[width]);
    } catch (error) {
      archiveError = String(error && error.stack || error);
    }
    slot.archiveError = archiveError;
    slot.archiveChanged = archived != null && archived !== drawn.html;
    slot.archivedPolicy = archived ? ((archived.match(/content="([^"]*)"/) || [])[1] || null) : null;

    await open(`${origin}/harness.html`);
    slot.baseline = await mount(width, height, drawn.html, null, false);
    await png(`image-fit-${width}-baseline.png`);
    slot.files.baseline = `image-fit-${width}-baseline.png`;

    await open(`${origin}/harness.html`);
    slot.restrictive = await mount(width, height, drawn.html, plans[width], true);
    await png(`image-fit-${width}-restrictive.png`);
    slot.files.restrictive = `image-fit-${width}-restrictive.png`;

    if (archived) {
      await open(`${origin}/harness.html`);
      slot.archive = await mount(width, height, archived, plans[width], true);
      await png(`image-fit-${width}-archive.png`);
      slot.files.archive = `image-fit-${width}-archive.png`;
      await open(`${origin}/harness.html`);
      slot.archiveRepeat = await mount(width, height, archived, plans[width], true);
      await png(`image-fit-${width}-archive-repeat.png`);
      slot.files.archiveRepeat = `image-fit-${width}-archive-repeat.png`;
    }
    console.log("captured", width, slot.archiveChanged ? "archived" : "archive-failed");
  }

  await size(1600, 1100);
  await open(`${origin}/blank.html`);
  const metrics = await evaluate(`(async () => {
    const widths = ${JSON.stringify(widths.map(([width]) => width))};
    const crop = ${JSON.stringify(crop)};
    const fit = ${JSON.stringify(fitBox)};
    const delta = ${channelDelta};
    const origin = ${JSON.stringify(origin + "/recheck-raw/")};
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
    const nonblank = (image, box) => {
      const x0 = box?.x || 0, y0 = box?.y || 0;
      const w = Math.min(image.width - x0, box ? box.w : image.width);
      const h = Math.min(image.height - y0, box ? box.h : image.height);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((y0 + y) * image.width + x0 + x) * 4;
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const compare = (a, b, box) => {
      if (!a || !b) return null;
      const x0 = box?.x || 0, y0 = box?.y || 0;
      const w = Math.min(a.width - x0, b.width - x0, box ? box.w : Infinity);
      const h = Math.min(a.height - y0, b.height - y0, box ? box.h : Infinity);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((y0 + y) * a.width + x0 + x) * 4, j = ((y0 + y) * b.width + x0 + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h, pixels: w * h, ratio: w * h ? n / (w * h) : 1 };
    };
    const one = async (name) => { try { return pixels(await load(name)); } catch { return null; } };
    const out = {};
    for (const width of widths) {
      const chrome = await one("image-fit-" + width + "-chrome.png");
      const repeat = await one("image-fit-" + width + "-chrome-repeat.png");
      const negative = await one("image-fit-" + width + "-negative.png");
      const baseline = await one("image-fit-" + width + "-baseline.png");
      const restrictive = await one("image-fit-" + width + "-restrictive.png");
      const archive = await one("image-fit-" + width + "-archive.png");
      const archiveRepeat = await one("image-fit-" + width + "-archive-repeat.png");
      const pack = (box) => ({
        chromeRepeat: compare(chrome, repeat, box),
        baselineVsChrome: compare(baseline, chrome, box),
        restrictiveVsChrome: compare(restrictive, chrome, box),
        archiveVsChrome: compare(archive, chrome, box),
        archiveRepeat: compare(archive, archiveRepeat, box),
        pairedRestrictiveBaseline: compare(restrictive, baseline, box),
        pairedArchiveRestrictive: compare(archive, restrictive, box),
        pairedArchiveBaseline: compare(archive, baseline, box),
        negativeVsChrome: compare(negative, chrome, box),
        archiveVsNegative: compare(archive, negative, box),
        restrictiveVsNegative: compare(restrictive, negative, box),
      });
      const count = (image) => image && { whole: nonblank(image, null), crop: nonblank(image, crop), fit: nonblank(image, fit) };
      out[width] = {
        size: {
          chrome: chrome && [chrome.width, chrome.height],
          repeat: repeat && [repeat.width, repeat.height],
          negative: negative && [negative.width, negative.height],
          baseline: baseline && [baseline.width, baseline.height],
          restrictive: restrictive && [restrictive.width, restrictive.height],
          archive: archive && [archive.width, archive.height],
          archiveRepeat: archiveRepeat && [archiveRepeat.width, archiveRepeat.height],
        },
        nonblank: {
          chrome: count(chrome), repeat: count(repeat), negative: count(negative),
          baseline: count(baseline), restrictive: count(restrictive), archive: count(archive),
        },
        whole: pack(null),
        crop: pack(crop),
        fit: pack(fit),
      };
    }
    return out;
  })()`);

  const plates = {};
  async function plate(name, width, height, expression) {
    await size(width, height);
    await open(`${origin}/blank.html`);
    const data = await evaluate(expression);
    const file = join(here, name);
    writeFileSync(file, Buffer.from(data, "base64"));
    plates[name] = sha256(readFileSync(file));
    console.log("plate", name);
  }
  const columns = [
    ["chrome", "Chrome"],
    ["baseline", "Baseline"],
    ["restrictive", "Restrictive"],
    ["archive", "Archive"],
    ["diff", "Archive−Chrome"],
    ["negative", "Negative"],
  ];
  for (const [width, height] of widths) {
    await plate(`plate-crop-${width}.png`, 2500, 420, `(async () => {
      const width = ${width};
      const crop = ${JSON.stringify(crop)};
      const columns = ${JSON.stringify(columns)};
      const canvas = document.createElement("canvas");
      canvas.width = 8 + columns.length * (crop.w + 8);
      canvas.height = 36 + crop.h + 8;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
      const load = (name) => new Promise((resolve) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => resolve(null);
        image.src = ${JSON.stringify(origin + "/recheck-raw/")} + name;
      });
      const loaded = {};
      for (const [key] of columns) {
        if (key === "diff") continue;
        loaded[key] = await load("image-fit-" + width + "-" + key + ".png");
      }
      columns.forEach(([key, label], index) => {
        const x = 8 + index * (crop.w + 8);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "14px sans-serif";
        ctx.fillText(label, x, 22);
        if (key !== "diff" && loaded[key]) ctx.drawImage(loaded[key], 0, 0, crop.w, crop.h, x, 32, crop.w, crop.h);
      });
      if (loaded.chrome && loaded.archive) {
        const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
        const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
        a.getContext("2d").drawImage(loaded.chrome, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        b.getContext("2d").drawImage(loaded.archive, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const diff = a.getContext("2d").createImageData(crop.w, crop.h);
        for (let i = 0; i < pa.data.length; i += 4) {
          const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
          diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
        }
        a.getContext("2d").putImageData(diff, 0, 0);
        const index = columns.findIndex(([key]) => key === "diff");
        ctx.drawImage(a, 8 + index * (crop.w + 8), 32);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);

    const cellW = 180;
    const scale = cellW / width;
    const cellH = Math.round(height * scale);
    await plate(`plate-frame-${width}.png`, 1100, cellH + 80, `(async () => {
      const width = ${width};
      const columns = [["chrome","Chrome"],["baseline","Baseline"],["restrictive","Restrictive"],["archive","Archive"]];
      const cellW = ${cellW};
      const cellH = ${cellH};
      const canvas = document.createElement("canvas");
      canvas.width = 16 + columns.length * (cellW + 8);
      canvas.height = 36 + cellH + 8;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      const load = (name) => new Promise((resolve) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => resolve(null);
        image.src = ${JSON.stringify(origin + "/recheck-raw/")} + name;
      });
      for (let index = 0; index < columns.length; index++) {
        const x = 8 + index * (cellW + 8);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "14px sans-serif";
        ctx.fillText(columns[index][1] + " " + width, x, 22);
        const image = await load("image-fit-" + width + "-" + columns[index][0] + ".png");
        if (image) ctx.drawImage(image, x, 32, cellW, cellH);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);

    const zoom = 8;
    await plate(`plate-fit-${width}.png`, 2200, fitBox.h * zoom + 80, `(async () => {
      const width = ${width};
      const fit = ${JSON.stringify(fitBox)};
      const zoom = ${zoom};
      const columns = [["chrome","Chrome"],["restrictive","Restrictive"],["archive","Archive"],["diff","Archive−Chrome"],["negative","Negative"]];
      const cellW = fit.w * zoom, cellH = fit.h * zoom;
      const canvas = document.createElement("canvas");
      canvas.width = 16 + columns.length * (cellW + 12);
      canvas.height = 40 + cellH + 8;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      const load = (name) => new Promise((resolve) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => resolve(null);
        image.src = ${JSON.stringify(origin + "/recheck-raw/")} + name;
      });
      const loaded = {};
      for (const [key] of columns) if (key !== "diff") loaded[key] = await load("image-fit-" + width + "-" + key + ".png");
      columns.forEach(([key, label], index) => {
        const x = 8 + index * (cellW + 12);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "14px sans-serif";
        ctx.fillText(label, x, 24);
        if (key !== "diff" && loaded[key]) ctx.drawImage(loaded[key], fit.x, fit.y, fit.w, fit.h, x, 36, cellW, cellH);
      });
      if (loaded.chrome && loaded.archive) {
        const a = document.createElement("canvas"); a.width = fit.w; a.height = fit.h;
        const b = document.createElement("canvas"); b.width = fit.w; b.height = fit.h;
        a.getContext("2d").drawImage(loaded.chrome, fit.x, fit.y, fit.w, fit.h, 0, 0, fit.w, fit.h);
        b.getContext("2d").drawImage(loaded.archive, fit.x, fit.y, fit.w, fit.h, 0, 0, fit.w, fit.h);
        const pa = a.getContext("2d").getImageData(0, 0, fit.w, fit.h);
        const pb = b.getContext("2d").getImageData(0, 0, fit.w, fit.h);
        const diff = a.getContext("2d").createImageData(fit.w, fit.h);
        for (let i = 0; i < pa.data.length; i += 4) {
          const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
          diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
        }
        a.getContext("2d").putImageData(diff, 0, 0);
        const index = columns.findIndex(([key]) => key === "diff");
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(a, 8 + index * (cellW + 12), 36, cellW, cellH);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
  }

  function imgProbe(seen) {
    return seen?.probes?.find((probe) => probe.name === "img") || seen?.probes && null;
  }
  function armView(seen) {
    const img = seen?.probes ? seen.probes.find((probe) => probe.name === "img") : seen?.chrome ? null : null;
    const probe = seen?.probes ? seen.probes.find((item) => item.name === "img") : null;
    if (!seen) return null;
    const item = probe || (seen.name ? seen : null);
    const direct = seen.probes ? item : seen;
    const imgItem = seen.probes ? seen.probes.find((entry) => entry.name === "img") : (seen.name === "img" ? seen : null);
    return {
      missing: !!imgItem?.missing,
      rect: imgItem?.rect || null,
      natural: imgItem?.box || null,
      objectFit: imgItem?.style?.objectFit || null,
      objectPosition: imgItem?.style?.objectPosition || null,
      width: imgItem?.style?.width || null,
      height: imgItem?.style?.height || null,
      backgroundColor: imgItem?.style?.backgroundColor || null,
      inline: imgItem?.inline || null,
      alt: imgItem?.attr?.alt ?? null,
      src: imgItem?.attr?.src ?? null,
      policy: seen.policy || null,
      replayed: seen.replayed ?? null,
      images: seen.images ?? null,
    };
  }
  function nearRect(a, b, tol = 1) {
    return !!a && !!b && Math.abs(a.x - b.x) <= tol && Math.abs(a.y - b.y) <= tol && Math.abs(a.width - b.width) <= tol && Math.abs(a.height - b.height) <= tol;
  }
  function beyond(baselineRatio, candidateRatio, repeatRatio) {
    const repeat = repeatRatio || 0;
    if (candidateRatio + 1e-12 < baselineRatio - repeat) return "reduced-beyond-repeat";
    if (candidateRatio > baselineRatio + repeat) return "increased-beyond-repeat";
    return "within-repeat";
  }
  function residualNote(fitMismatch, fitPixels, repeatMismatch) {
    if (fitMismatch == null) return "archive frame missing";
    if (fitMismatch === 0) return "no residual in the 48×32 object-fit box";
    const ratio = fitPixels ? fitMismatch / fitPixels : 1;
    if (fitMismatch <= (repeatMismatch || 0)) return `residual ${fitMismatch}px is within chrome repeat variation`;
    return `residual ${fitMismatch} of ${fitPixels} fit-box pixels (${(ratio * 100).toFixed(2)}%) above channel delta ${channelDelta}`;
  }

  const reportWidths = {};
  for (const [width] of widths) {
    const seen = observations.widths[width];
    const metric = metrics[width];
    const arms = {
      chrome: armView(seen.chrome),
      chromeRepeat: armView(seen.chromeRepeat),
      negative: armView(seen.negative),
      baseline: armView(seen.baseline),
      restrictive: armView(seen.restrictive),
      archive: seen.archive ? armView(seen.archive) : null,
      archiveRepeat: seen.archiveRepeat ? armView(seen.archiveRepeat) : null,
    };
    const fitArchive = metric.fit.archiveVsChrome;
    const cropArchive = metric.crop.archiveVsChrome;
    const wholeArchive = metric.whole.archiveVsChrome;
    const repeat = metric.whole.chromeRepeat;
    reportWidths[width] = {
      files: seen.files,
      unresolved: seen.unresolved,
      drawnPolicy: seen.drawnPolicy,
      archivedPolicy: seen.archivedPolicy,
      archiveChanged: seen.archiveChanged,
      archiveError: seen.archiveError,
      arms,
      natural: {
        chrome: arms.chrome?.natural || null,
        baseline: arms.baseline?.natural || null,
        restrictive: arms.restrictive?.natural || null,
        archive: arms.archive?.natural || null,
        archiveRepeat: arms.archiveRepeat?.natural || null,
      },
      rect: {
        chrome: arms.chrome?.rect || null,
        chromeRepeat: arms.chromeRepeat?.rect || null,
        baseline: arms.baseline?.rect || null,
        restrictive: arms.restrictive?.rect || null,
        archive: arms.archive?.rect || null,
        negative: arms.negative?.rect || null,
      },
      objectFit: {
        chrome: arms.chrome?.objectFit || null,
        restrictive: arms.restrictive?.objectFit || null,
        archive: arms.archive?.objectFit || null,
        archivePosition: arms.archive?.objectPosition || null,
        chromePosition: arms.chrome?.objectPosition || null,
      },
      pixels: { whole: metric.whole, crop: metric.crop, fit: metric.fit, nonblank: metric.nonblank, size: metric.size },
      residual: {
        fitMismatch: fitArchive?.mismatch ?? null,
        fitPixels: fitArchive?.pixels ?? null,
        fitRatio: fitArchive?.ratio ?? null,
        cropMismatch: cropArchive?.mismatch ?? null,
        cropRatio: cropArchive?.ratio ?? null,
        wholeMismatch: wholeArchive?.mismatch ?? null,
        wholeRatio: wholeArchive?.ratio ?? null,
        chromeRepeatWhole: repeat?.mismatch ?? null,
        archiveRepeatFit: metric.fit.archiveRepeat?.mismatch ?? null,
        note: residualNote(fitArchive?.mismatch, fitArchive?.pixels, metric.fit.chromeRepeat?.mismatch),
      },
      verdict: {
        crop: metric.crop.baselineVsChrome && metric.crop.archiveVsChrome
          ? beyond(metric.crop.baselineVsChrome.ratio, metric.crop.archiveVsChrome.ratio, metric.crop.chromeRepeat?.ratio || 0)
          : null,
        whole: metric.whole.baselineVsChrome && metric.whole.archiveVsChrome
          ? beyond(metric.whole.baselineVsChrome.ratio, metric.whole.archiveVsChrome.ratio, metric.whole.chromeRepeat?.ratio || 0)
          : null,
        fit: metric.fit.baselineVsChrome && metric.fit.archiveVsChrome
          ? beyond(metric.fit.baselineVsChrome.ratio, metric.fit.archiveVsChrome.ratio, metric.fit.chromeRepeat?.ratio || 0)
          : null,
        restrictiveCrop: metric.crop.baselineVsChrome && metric.crop.restrictiveVsChrome
          ? beyond(metric.crop.baselineVsChrome.ratio, metric.crop.restrictiveVsChrome.ratio, metric.crop.chromeRepeat?.ratio || 0)
          : null,
      },
      checks: {
        "natural-chrome-32x24": arms.chrome?.natural?.naturalWidth === 32 && arms.chrome?.natural?.naturalHeight === 24,
        "natural-archive-matches-chrome": !!arms.archive?.natural && arms.archive.natural.naturalWidth === arms.chrome?.natural?.naturalWidth && arms.archive.natural.naturalHeight === arms.chrome?.natural?.naturalHeight,
        "natural-restrictive-zero": arms.restrictive?.natural?.naturalWidth === 0 && arms.restrictive?.natural?.naturalHeight === 0,
        "baseline-img-missing": !!arms.baseline?.missing,
        "rect-archive-near-chrome": nearRect(arms.archive?.rect, arms.chrome?.rect),
        "rect-repeat-matches": nearRect(arms.chromeRepeat?.rect, arms.chrome?.rect, 0),
        "object-fit-chrome-cover": arms.chrome?.objectFit === "cover",
        "object-fit-restrictive-cover": arms.restrictive?.objectFit === "cover",
        "object-fit-archive-cover": arms.archive?.objectFit === "cover",
        "object-fit-archive-matches-chrome": !!arms.archive?.objectFit && arms.archive.objectFit === arms.chrome?.objectFit,
        "nonblank-chrome": (metric.nonblank.chrome?.whole || 0) > nonblankMin,
        "nonblank-baseline": (metric.nonblank.baseline?.whole || 0) > nonblankMin,
        "nonblank-restrictive": (metric.nonblank.restrictive?.whole || 0) > nonblankMin,
        "nonblank-archive": (metric.nonblank.archive?.whole || 0) > nonblankMin,
        "negative-control": (metric.crop.negativeVsChrome?.mismatch || 0) > negativeMin,
        "chrome-repeat-whole-zero": (metric.whole.chromeRepeat?.mismatch || 0) === 0,
        "archive-repeat-fit-stable": (metric.fit.archiveRepeat?.mismatch ?? 1) === 0,
        "policy-archive-img-src": typeof seen.archivedPolicy === "string" && seen.archivedPolicy.includes("img-src data:"),
        "policy-restrictive-blocks-img": typeof seen.drawnPolicy === "string" && !seen.drawnPolicy.includes("img-src"),
      },
    };
    const failed = Object.entries(reportWidths[width].checks).filter(([, pass]) => !pass).map(([name]) => name);
    reportWidths[width].failed = failed;
    console.log("width", width, failed.length ? failed.join(",") : "checks-pass", reportWidths[width].residual.note);
  }

  const report = {
    method: {
      vm: process.env.BOAT_SANDBOX || "cascade",
      study: "image.fit paired recheck",
      chrome: version.Browser,
      crop,
      fitBox,
      channelDelta,
      nonblankMin,
      negativeMin,
      widths,
      baseline: "drawModel srcdoc, no replay",
      restrictive: "replay(doc, plan) on the unmodified drawModel document",
      archive: "archiveDocument(html, plan) in the parent before srcdoc mount, then replay(doc, plan)",
      oracle: "source/oracle/image-fit.html captured twice; negative twin source/oracle/image-fit.negative.html",
      inputs: "prior harness mark.png, image-fit.css, frozen image-fit-390/1440 models, bundle.js",
      referenceInput: false,
    },
    identity,
    plan: {
      diagnostics: plans[390].diagnostics,
      nodeCount: plans[390].nodes.length,
      samePlanBothWidths: JSON.stringify(plans[390]) === JSON.stringify(plans[1440]),
      facts: plans[390].nodes[0]?.facts || [],
      image: plans[390].nodes[0]?.image ? {
        alt: plans[390].nodes[0].image.alt,
        srcIsDataUri: plans[390].nodes[0].image.src.startsWith("data:image/png;base64,"),
        srcBytes: plans[390].nodes[0].image.src.length,
        style: plans[390].nodes[0].image.style,
      } : null,
    },
    plates,
    raw: hashes,
    widths: reportWidths,
  };
  writeFileSync(join(here, "results.json"), JSON.stringify(report, null, 2));
  writeFileSync(join(here, "observations.json"), JSON.stringify(observations, null, 2));
  console.log("wrote", join(here, "results.json"));
  socket.close();
} finally {
  const stopped = new Promise((resolve) => browser.once("exit", resolve));
  browser.kill();
  await stopped;
  server.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
