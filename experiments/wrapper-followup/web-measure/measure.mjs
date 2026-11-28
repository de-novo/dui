// Web wrapper measurement. Mounts the pinned product card, then calls replay
// on that card Document only for the four targeted fixtures.
// Chrome oracle is captured twice at 390 and 1440. Thresholds are the
// preregistered run39 gates: channel delta 20, align ratio under 5%,
// nonblank above 20, negative mismatch above 30. Loopback only.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { buildPlan, replay } from "../web/wrapper.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const harness = process.env.HARNESS || join(homedir(), "run39-rule-fixtures");
const phase = process.argv[2] || "all";
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const alignRatio = 0.05;
const nonblankMin = 20;
const negativeMin = 30;
const targets = new Set(["layout.grid", "image.fit", "style.winner", "layout.overlay"]);
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const { rows } = await import(pathToFileURL(join(harness, "fixtures.mjs")).href);

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function fileSha(path) {
  return existsSync(path) ? sha256(readFileSync(path)) : null;
}

const markPath = join(harness, "source/pkg/src/mark.png");
const markBytes = readFileSync(markPath);
const assetMap = { "./mark.png": `data:image/png;base64,${markBytes.toString("base64")}` };

function modelPath(row, width) {
  return join(harness, "evidence/models", `${row.file}-${width}.json`);
}
function cssText(row) {
  const path = join(harness, "source/pkg/src", `${row.file}.css`);
  return existsSync(path) ? readFileSync(path, "utf8") : "";
}
function declarationsOf(plan) {
  const declarations = [];
  for (const node of plan.nodes || []) {
    for (const fact of node.facts || []) {
      for (const [field, value] of Object.entries(fact.fields || {})) {
        declarations.push({
          node: node.id,
          meaning: fact.meaning ?? null,
          draw: fact.draw ?? null,
          field,
          property: value?.property ?? null,
          value: value?.value ?? null,
          important: value?.important ?? null,
        });
      }
    }
    if (node.image) {
      declarations.push({
        node: node.id,
        image: {
          alt: node.image.alt ?? "",
          srcIsDataUri: typeof node.image.src === "string" && node.image.src.startsWith("data:image/png;base64,"),
          srcBytes: typeof node.image.src === "string" ? node.image.src.length : 0,
          style: node.image.style || {},
        },
      });
    }
  }
  return declarations;
}
function highlight(id, declarations) {
  const want = {
    "layout.grid": new Set(["grid-template-columns", "grid-column"]),
    "image.fit": new Set(["object-fit"]),
    "style.winner": new Set(["background-color", "color", "padding-top", "padding-bottom", "padding-inline-start", "padding-inline-end"]),
    "layout.overlay": new Set(["margin-left", "left", "top", "position"]),
  }[id];
  if (!want) return declarations;
  return declarations.filter((item) => item.image || want.has(item.property));
}

const plans = {};
for (const row of rows) {
  plans[row.id] = {};
  for (const [width] of widths) {
    const path = modelPath(row, width);
    const record = { model: existsSync(path) ? `${row.file}-${width}.json` : null, modelSha256: fileSha(path) };
    if (!record.model) {
      record.error = "missing model";
      plans[row.id][width] = record;
      continue;
    }
    try {
      const model = JSON.parse(readFileSync(path, "utf8"));
      const plan = buildPlan(model, cssText(row), assetMap);
      const declarations = declarationsOf(plan);
      record.diagnostics = plan.diagnostics || [];
      record.nodeCount = (plan.nodes || []).length;
      record.declarations = declarations;
      record.highlight = highlight(row.id, declarations);
      record.plan = plan;
    } catch (error) {
      record.error = String(error && error.stack || error);
    }
    plans[row.id][width] = record;
  }
}
mkdirSync(evidence, { recursive: true });
writeFileSync(join(evidence, "plans.json"), JSON.stringify(plans, null, 2));
console.log("plans", targets.size, "targets", "asset", assetMap["./mark.png"].length, "mark", sha256(markBytes));
for (const id of targets) {
  for (const [width] of widths) console.log("plan", id, width, JSON.stringify(plans[id][width].highlight || plans[id][width].error));
}
if (phase === "plans") process.exit(0);

const extraStyle = {
  "layout.grid": { fixed: ["gridTemplateColumns", "columnGap", "rowGap"], span: ["gridColumn"], fit: ["gridTemplateColumns"] },
  "layout.overlay": { stage: ["marginLeft", "marginTop", "position"], badge: ["position", "left", "top", "marginLeft"] },
  "image.fit": { img: ["objectFit", "width", "height", "backgroundColor"] },
  "style.winner": { card: ["backgroundColor", "paddingTop", "paddingBottom", "paddingInlineStart", "paddingInlineEnd", "color"] },
};
function probesFor(row) {
  const extra = extraStyle[row.id] || {};
  return row.probes.map((spec) => ({
    ...spec,
    style: [...new Set([...(spec.style || []), ...(extra[spec.name] || [])])],
  }));
}
function probeSource(specs, rootExpr) {
  return `(rootExpr => {
    const specs = ${JSON.stringify(specs)};
    return specs.map((spec) => {
      const all = [...rootExpr.querySelectorAll(spec.sel)];
      const el = all[spec.index || 0];
      if (!el) return { name: spec.name, missing: true, count: all.length };
      const style = rootExpr.defaultView.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const out = { name: spec.name, tag: el.tagName };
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

rmSync(raw, { recursive: true, force: true });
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
  const base = rel.startsWith("measure-raw/") ? raw : harness;
  const file = join(base, rel.startsWith("measure-raw/") ? rel.slice("measure-raw/".length) : rel);
  const root = base === raw ? raw : harness;
  if (!file.startsWith(root) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-measure-chrome-${process.pid}`);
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
  const observations = {
    chrome: version.Browser,
    crop,
    widths,
    harness,
    wrapperSha256: fileSha(fileURLToPath(new URL("../web/wrapper.mjs", import.meta.url))),
    registrySha256: fileSha(fileURLToPath(new URL("../../platform-style-rules/registry.mjs", import.meta.url))),
    tableSha256: fileSha(fileURLToPath(new URL("../../platform-style-rules/table.mjs", import.meta.url))),
    bundleSha256: fileSha(join(harness, "bundle.js")),
    markSha256: sha256(markBytes),
    rows: {},
  };

  for (const [width, height] of widths) {
    await size(width, height);
    for (const row of rows) {
      const specs = probesFor(row);
      const slot = observations.rows[row.id] ?? (observations.rows[row.id] = { targeted: targets.has(row.id) });
      const record = slot[String(width)] ?? (slot[String(width)] = { files: {} });
      await open(`${origin}/source/oracle/${row.file}.html`);
      record.chromeProbe = await evaluate(probeSource(specs, "document"));
      await png(`${row.file}-${width}-chrome.png`);
      record.files.chrome = `${row.file}-${width}-chrome.png`;
      if (row.focus) {
        await evaluate(`document.querySelector('input[value="Ada"]')?.focus()`);
        await png(`${row.file}-${width}-focused.png`);
        record.files.focused = `${row.file}-${width}-focused.png`;
      }
      await open(`${origin}/source/oracle/${row.file}.html`);
      record.chromeRepeatProbe = await evaluate(probeSource(specs, "document"));
      await png(`${row.file}-${width}-chrome-repeat.png`);
      record.files.chromeRepeat = `${row.file}-${width}-chrome-repeat.png`;
      await open(`${origin}/source/oracle/${row.file}.negative.html`);
      record.negativeProbe = await evaluate(probeSource(specs, "document"));
      await png(`${row.file}-${width}-negative.png`);
      record.files.negative = `${row.file}-${width}-negative.png`;

      const modelName = `${row.file}-${width}.json`;
      await open(`${origin}/harness.html`);
      try {
        record.baselineProbe = await evaluate(`(async () => {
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
          return { unresolved: drawn.unresolved.slice(0, 50), text: frame.contentDocument.body.innerText.slice(0, 500), probes: ${probeSource(specs, "document.querySelector('#card').contentDocument")} };
        })()`);
        await png(`${row.file}-${width}-baseline.png`);
        record.files.baseline = `${row.file}-${width}-baseline.png`;
      } catch (error) {
        record.baselineError = String(error);
        console.log("baseline fail", row.id, width, record.baselineError);
      }
      if (record.files.baseline && targets.has(row.id)) {
        try {
          const plan = plans[row.id][width].plan;
          record.candidateProbe = await evaluate(`(async () => {
            const replay = (0, eval)("(" + ${JSON.stringify(replaySource)} + ")");
            const plan = ${JSON.stringify(plan)};
            const doc = document.querySelector("#card").contentDocument;
            replay(doc, plan);
            if (doc.fonts) await doc.fonts.ready;
            const images = [...doc.images];
            await Promise.race([
              Promise.all(images.map((img) => img.complete ? true : new Promise((resolve) => { img.addEventListener("load", () => resolve(true), { once: true }); img.addEventListener("error", () => resolve(false), { once: true }); }))),
              new Promise((resolve) => setTimeout(resolve, 3000)),
            ]);
            return { replayed: true, images: images.length, probes: ${probeSource(specs, "document.querySelector('#card').contentDocument")} };
          })()`);
          record.replayed = true;
        } catch (error) {
          record.candidateError = String(error);
          console.log("replay fail", row.id, width, record.candidateError);
        }
      } else if (record.files.baseline) {
        record.candidateProbe = await evaluate(`({ replayed: false, probes: ${probeSource(specs, "document.querySelector('#card').contentDocument")} })`);
        record.replayed = false;
      }
      if (record.files.baseline) {
        await png(`${row.file}-${width}-candidate.png`);
        record.files.candidate = `${row.file}-${width}-candidate.png`;
      }
      console.log("captured", row.id, width, record.replayed ? "replayed" : "preserved");
    }
  }

  await size(1600, 1000);
  await open(`${origin}/blank.html`);
  const jobs = [];
  for (const row of rows) for (const [width] of widths) jobs.push({ file: row.file, id: row.id, width, sample: row.sample || null });
  const metrics = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(jobs)};
    const crop = ${JSON.stringify(crop)};
    const delta = ${channelDelta};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/measure-raw/")} + name;
    });
    const pixels = (image) => {
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      return ctx.getImageData(0, 0, canvas.width, canvas.height);
    };
    const region = (image, limit) => ({ w: Math.min(image.width, limit ? limit.w : image.width), h: Math.min(image.height, limit ? limit.h : image.height) });
    const nonblank = (image, limit) => {
      const { w, h } = region(image, limit);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * image.width + x) * 4;
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const compare = (a, b, limit) => {
      const w = Math.min(a.width, b.width, limit ? limit.w : Infinity);
      const h = Math.min(a.height, b.height, limit ? limit.h : Infinity);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4, j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h, pixels: w * h, ratio: w * h ? n / (w * h) : 1 };
    };
    const at = (image, point) => {
      if (!point || point.y >= image.height || point.x >= image.width) return null;
      const i = (point.y * image.width + point.x) * 4;
      return [image.data[i], image.data[i + 1], image.data[i + 2]];
    };
    const one = async (name) => { try { return pixels(await load(name)); } catch { return null; } };
    const out = {};
    for (const job of jobs) {
      const chrome = await one(job.file + "-" + job.width + "-chrome.png");
      const repeat = await one(job.file + "-" + job.width + "-chrome-repeat.png");
      const negative = await one(job.file + "-" + job.width + "-negative.png");
      const baseline = await one(job.file + "-" + job.width + "-baseline.png");
      const candidate = await one(job.file + "-" + job.width + "-candidate.png");
      const focused = await one(job.file + "-" + job.width + "-focused.png");
      const pack = (limit) => ({
        chromeRepeat: chrome && repeat ? compare(chrome, repeat, limit) : null,
        baselineVsChrome: chrome && baseline ? compare(baseline, chrome, limit) : null,
        candidateVsChrome: chrome && candidate ? compare(candidate, chrome, limit) : null,
        paired: baseline && candidate ? compare(baseline, candidate, limit) : null,
        negativeVsChrome: chrome && negative ? compare(negative, chrome, limit) : null,
        candidateVsNegative: candidate && negative ? compare(candidate, negative, limit) : null,
        focus: chrome && focused ? compare(focused, chrome, limit) : null,
      });
      const count = (image) => image && { whole: nonblank(image, null), crop: nonblank(image, crop) };
      out[job.id + ":" + job.width] = {
        size: {
          chrome: chrome && [chrome.width, chrome.height],
          repeat: repeat && [repeat.width, repeat.height],
          baseline: baseline && [baseline.width, baseline.height],
          candidate: candidate && [candidate.width, candidate.height],
          negative: negative && [negative.width, negative.height],
        },
        nonblank: { chrome: count(chrome), repeat: count(repeat), baseline: count(baseline), candidate: count(candidate), negative: count(negative) },
        whole: pack(null),
        crop: pack(crop),
        sample: { chrome: chrome && at(chrome, job.sample), baseline: baseline && at(baseline, job.sample), candidate: candidate && at(candidate, job.sample), negative: negative && at(negative, job.sample) },
      };
    }
    return out;
  })()`);

  const plates = {};
  for (const [width] of widths) {
    await size(1700, 1200);
    await open(`${origin}/blank.html`);
    const cropPlate = await evaluate(`(async () => {
      const rows = ${JSON.stringify(rows.map((row) => ({ id: row.id, file: row.file, targeted: targets.has(row.id) })))};
      const width = ${width};
      const crop = ${JSON.stringify(crop)};
      const canvas = document.createElement("canvas");
      canvas.width = 168 + 4 * (crop.w + 8);
      canvas.height = 36 + rows.length * (crop.h + 8);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
      ctx.fillText("Chrome " + width + "    baseline    candidate    candidate-chrome >20    crop " + crop.w + "x" + crop.h, 8, 22);
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/measure-raw/")} + name;
      });
      for (let index = 0; index < rows.length; index++) {
        const y = 36 + index * (crop.h + 8);
        ctx.fillStyle = rows[index].targeted ? "#921c36" : "#333";
        ctx.font = "12px sans-serif";
        ctx.fillText(rows[index].id, 8, y + 24);
        const chrome = await load(rows[index].file + "-" + width + "-chrome.png").catch(() => null);
        const baseline = await load(rows[index].file + "-" + width + "-baseline.png").catch(() => null);
        const candidate = await load(rows[index].file + "-" + width + "-candidate.png").catch(() => null);
        if (chrome) ctx.drawImage(chrome, 0, 0, crop.w, crop.h, 160, y, crop.w, crop.h);
        if (baseline) ctx.drawImage(baseline, 0, 0, crop.w, crop.h, 160 + crop.w + 8, y, crop.w, crop.h);
        if (candidate) ctx.drawImage(candidate, 0, 0, crop.w, crop.h, 160 + 2 * (crop.w + 8), y, crop.w, crop.h);
        if (!chrome || !candidate) continue;
        const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
        const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
        a.getContext("2d").drawImage(chrome, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        b.getContext("2d").drawImage(candidate, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const diff = a.getContext("2d").createImageData(crop.w, crop.h);
        for (let i = 0; i < pa.data.length; i += 4) {
          const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
          diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
        }
        a.getContext("2d").putImageData(diff, 0, 0);
        ctx.drawImage(a, 160 + 3 * (crop.w + 8), y);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const plateName = `plate-crop-${width}.png`;
    writeFileSync(join(evidence, plateName), Buffer.from(cropPlate, "base64"));
    plates[plateName] = fileSha(join(evidence, plateName));

    const framePlate = await evaluate(`(async () => {
      const rows = ${JSON.stringify(rows.map((row) => ({ id: row.id, file: row.file, targeted: targets.has(row.id) })))};
      const width = ${width};
      const height = ${width === 390 ? 844 : 920};
      const cellW = 180;
      const scale = cellW / width;
      const cellH = Math.round(height * scale);
      const canvas = document.createElement("canvas");
      canvas.width = 168 + 3 * (cellW + 8);
      canvas.height = 36 + rows.length * (cellH + 8);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
      ctx.fillText("Whole frame " + width + "x" + height + " scaled    chrome    baseline    candidate", 8, 22);
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/measure-raw/")} + name;
      });
      for (let index = 0; index < rows.length; index++) {
        const y = 36 + index * (cellH + 8);
        ctx.fillStyle = rows[index].targeted ? "#921c36" : "#333";
        ctx.font = "12px sans-serif";
        ctx.fillText(rows[index].id, 8, y + 16);
        const names = ["chrome", "baseline", "candidate"];
        for (let col = 0; col < names.length; col++) {
          const image = await load(rows[index].file + "-" + width + "-" + names[col] + ".png").catch(() => null);
          if (image) ctx.drawImage(image, 160 + col * (cellW + 8), y, cellW, cellH);
        }
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const frameName = `plate-frame-${width}.png`;
    writeFileSync(join(evidence, frameName), Buffer.from(framePlate, "base64"));
    plates[frameName] = fileSha(join(evidence, frameName));
    console.log("plate", width);
  }

  function rectOf(list, name) {
    return list?.find((item) => item.name === name)?.rect || null;
  }
  function styleOf(list, name) {
    return list?.find((item) => item.name === name)?.style || null;
  }
  function near(a, b, tol = 1) {
    return typeof a === "number" && typeof b === "number" && Math.abs(a - b) <= tol;
  }
  function beyond(baselineRatio, candidateRatio, repeatRatio) {
    const repeat = repeatRatio || 0;
    if (candidateRatio + 1e-12 < baselineRatio - repeat) return "reduced-beyond-repeat";
    if (candidateRatio > baselineRatio + repeat) return "increased-beyond-repeat";
    return "within-repeat";
  }
  const reportRows = [];
  for (const row of rows) {
    const item = { id: row.id, align: !!row.align, targeted: targets.has(row.id), widths: {} };
    for (const [width] of widths) {
      const seen = observations.rows[row.id][String(width)];
      const metric = metrics[`${row.id}:${width}`];
      const cropMetric = metric?.crop || {};
      const whole = metric?.whole || {};
      const baselineNonblank = metric?.nonblank?.baseline?.whole ?? 0;
      const candidateNonblank = metric?.nonblank?.candidate?.whole ?? 0;
      const chromeNonblank = metric?.nonblank?.chrome?.whole ?? 0;
      const gates = {
        "nonblank-chrome": chromeNonblank > nonblankMin,
        "nonblank-baseline": baselineNonblank > nonblankMin,
        "nonblank-candidate": candidateNonblank > nonblankMin,
        "negative-control": (cropMetric.negativeVsChrome?.mismatch || 0) > negativeMin,
        "pixel-baseline": row.align ? (cropMetric.baselineVsChrome?.ratio ?? 1) < alignRatio : !!cropMetric.baselineVsChrome,
        "pixel-candidate": row.align ? (cropMetric.candidateVsChrome?.ratio ?? 1) < alignRatio : !!cropMetric.candidateVsChrome,
      };
      if (row.focus) gates["focus-pixels-differ"] = (cropMetric.focus?.mismatch || 0) > negativeMin;
      if (row.id === "paint.order" && width === 390) {
        const sample = metric?.sample?.chrome;
        gates["chrome-intersection-green"] = !!(sample && sample[1] > sample[0] && sample[1] > 80);
      }
      const chromeRects = Object.fromEntries((seen.chromeProbe || []).filter((probe) => probe.rect).map((probe) => [probe.name, probe.rect]));
      const repeatRects = Object.fromEntries((seen.chromeRepeatProbe || []).filter((probe) => probe.rect).map((probe) => [probe.name, probe.rect]));
      const baselineRects = Object.fromEntries((seen.baselineProbe?.probes || []).filter((probe) => probe.rect).map((probe) => [probe.name, probe.rect]));
      const candidateRects = Object.fromEntries((seen.candidateProbe?.probes || []).filter((probe) => probe.rect).map((probe) => [probe.name, probe.rect]));
      item.widths[width] = {
        replayed: !!seen.replayed,
        errors: { baseline: seen.baselineError || null, candidate: seen.candidateError || null },
        files: seen.files,
        rects: { chrome: chromeRects, chromeRepeat: repeatRects, baseline: baselineRects, candidate: candidateRects },
        style: {
          chrome: Object.fromEntries((seen.chromeProbe || []).filter((probe) => probe.style).map((probe) => [probe.name, probe.style])),
          baseline: Object.fromEntries((seen.baselineProbe?.probes || []).filter((probe) => probe.style).map((probe) => [probe.name, probe.style])),
          candidate: Object.fromEntries((seen.candidateProbe?.probes || []).filter((probe) => probe.style).map((probe) => [probe.name, probe.style])),
        },
        box: {
          chrome: seen.chromeProbe?.find((probe) => probe.box)?.box || null,
          baseline: seen.baselineProbe?.probes?.find((probe) => probe.box)?.box || null,
          candidate: seen.candidateProbe?.probes?.find((probe) => probe.box)?.box || null,
        },
        pixels: {
          whole: whole,
          crop: cropMetric,
          nonblank: metric?.nonblank || null,
          sample: metric?.sample || null,
          size: metric?.size || null,
        },
        cropVerdict: cropMetric.baselineVsChrome && cropMetric.candidateVsChrome
          ? beyond(cropMetric.baselineVsChrome.ratio, cropMetric.candidateVsChrome.ratio, cropMetric.chromeRepeat?.ratio || 0)
          : null,
        wholeVerdict: whole.baselineVsChrome && whole.candidateVsChrome
          ? beyond(whole.baselineVsChrome.ratio, whole.candidateVsChrome.ratio, whole.chromeRepeat?.ratio || 0)
          : null,
        gates,
        unresolved: seen.baselineProbe?.unresolved || null,
      };
      if (row.id === "layout.overlay") {
        const side = (rects) => {
          const stage = rects.stage, badge = rects.badge;
          return stage && badge ? { stageX: stage.x, badgeDx: badge.x - stage.x, badgeDy: badge.y - stage.y } : null;
        };
        item.widths[width].overlay = {
          chrome: side(chromeRects),
          baseline: side(baselineRects),
          candidate: side(candidateRects),
          marginLeft: {
            chrome: styleOf(seen.chromeProbe, "stage")?.marginLeft || null,
            baseline: styleOf(seen.baselineProbe?.probes, "stage")?.marginLeft || null,
            candidate: styleOf(seen.candidateProbe?.probes, "stage")?.marginLeft || null,
          },
        };
      }
      if (row.id === "layout.grid") {
        item.widths[width].grid = {
          spanWidth: { chrome: rectOf(seen.chromeProbe, "span")?.width ?? null, baseline: rectOf(seen.baselineProbe?.probes, "span")?.width ?? null, candidate: rectOf(seen.candidateProbe?.probes, "span")?.width ?? null },
          fitHeight: { chrome: rectOf(seen.chromeProbe, "fit")?.height ?? null, baseline: rectOf(seen.baselineProbe?.probes, "fit")?.height ?? null, candidate: rectOf(seen.candidateProbe?.probes, "fit")?.height ?? null },
          columns: {
            chrome: styleOf(seen.chromeProbe, "fixed")?.gridTemplateColumns || null,
            baseline: styleOf(seen.baselineProbe?.probes, "fixed")?.gridTemplateColumns || null,
            candidate: styleOf(seen.candidateProbe?.probes, "fixed")?.gridTemplateColumns || null,
          },
        };
      }
      if (row.id === "style.winner") {
        item.widths[width].winner = {
          chrome: styleOf(seen.chromeProbe, "card"),
          baseline: styleOf(seen.baselineProbe?.probes, "card"),
          candidate: styleOf(seen.candidateProbe?.probes, "card"),
          paddingMatchesChrome: near(Number.parseFloat(styleOf(seen.candidateProbe?.probes, "card")?.paddingTop), Number.parseFloat(styleOf(seen.chromeProbe, "card")?.paddingTop)),
        };
      }
    }
    const failedBaseline = [];
    const failedCandidate = [];
    for (const [width, detail] of Object.entries(item.widths)) {
      for (const [name, pass] of Object.entries(detail.gates)) if (!pass) {
        (name.includes("candidate") ? failedCandidate : failedBaseline).push(`${name}-${width}`);
      }
    }
    item.baselineFailed = failedBaseline;
    item.candidateFailed = failedCandidate;
    item.baselinePass = failedBaseline.length === 0;
    item.candidatePass = failedCandidate.length === 0;
    reportRows.push(item);
    console.log(item.targeted ? "TARGET" : "control", item.id, "baseline", item.baselinePass ? "pass" : item.baselineFailed.join(","), "candidate", item.candidatePass ? "pass" : item.candidateFailed.join(","));
  }

  const controls = reportRows.filter((row) => !row.targeted);
  const report = {
    method: {
      vm: "cascade",
      chrome: version.Browser,
      crop,
      channelDelta,
      alignRatio,
      nonblankMin,
      negativeMin,
      targets: [...targets],
      replay: "buildPlan(model, authored css, assetMap from source/pkg/src/mark.png); replay(card contentDocument, plan) after drawModel, targeted rows only",
      referenceInput: false,
    },
    identity: {
      chrome: version.Browser,
      wrapperSha256: observations.wrapperSha256,
      registrySha256: observations.registrySha256,
      tableSha256: observations.tableSha256,
      bundleSha256: observations.bundleSha256,
      markSha256: observations.markSha256,
    },
    plans: Object.fromEntries([...targets].map((id) => [id, Object.fromEntries(widths.map(([width]) => [width, {
      diagnostics: plans[id][width].diagnostics,
      nodeCount: plans[id][width].nodeCount,
      highlight: plans[id][width].highlight,
      error: plans[id][width].error || null,
    }]))])),
    plates,
    rows: reportRows,
    controlsPreserved: controls.every((row) => row.baselinePass && row.candidatePass && row.widths[390].replayed === false && row.widths[1440].replayed === false),
    controlPairedExact: controls.every((row) => [390, 1440].every((width) => (row.widths[width].pixels.crop.paired?.mismatch ?? 1) === 0 && (row.widths[width].pixels.whole.paired?.mismatch ?? 1) === 0)),
  };
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  const stored = { ...observations };
  for (const row of Object.values(stored.rows)) for (const width of Object.values(row)) delete width.plan;
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(stored, null, 2));
  writeFileSync(join(evidence, "hashes.json"), JSON.stringify(hashes, null, 2));
  console.log("controlsPreserved", report.controlsPreserved, "pairedExact", report.controlPairedExact);
  socket.close();
} finally {
  const stopped = new Promise((resolve) => browser.once("exit", resolve));
  browser.kill();
  await stopped;
  server.close();
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
}
