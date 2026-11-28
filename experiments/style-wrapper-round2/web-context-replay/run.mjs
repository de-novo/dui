// Five web cells. The reference is the authored oracle document.
// The card receives lowered facts from the generic reader. A negative and
// each field probe change only that fact. Loopback Chrome, no published port.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { chooseNegative, influenceFields, mutateFact, primaryField, readContext, sha256, unseenSource, withFact } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const fixturesRoot = join(repo, "experiments/run39-rule-fixtures");
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;
const files = ["text-run", "list-items", "layout-overlay", "style-default", "length-resolve"];

function fileSha(path) {
  return sha256(readFileSync(path));
}
function pngSize(bytes) {
  if (bytes.length < 24 || bytes.toString("ascii", 1, 4) !== "PNG") return null;
  return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20) };
}
function loadRow(file) {
  const cssPath = `src/${file}.css`;
  const css = readFileSync(join(fixturesRoot, "source/pkg", cssPath), "utf8");
  const narrowPath = join(fixturesRoot, "evidence/models", `${file}-390.json`);
  const widePath = join(fixturesRoot, "evidence/models", `${file}-1440.json`);
  const oraclePath = join(fixturesRoot, "source/oracle", `${file}.html`);
  const oracle = readFileSync(oraclePath, "utf8");
  if (!oracle.includes(css.trim())) throw Error(file + " oracle is not the authored css");
  const narrow = readFileSync(narrowPath, "utf8");
  const wide = readFileSync(widePath, "utf8");
  const model = JSON.parse(narrow);
  const plan = readContext(model, css, cssPath);
  if (plan.diagnostics.some((item) => item.code === "css-identity")) throw Error(file + " css identity failed");
  const negativeFact = chooseNegative(plan.facts);
  const negativeField = primaryField(negativeFact);
  const gen = unseenSource(plan.corpus);
  const replacement = mutateFact(negativeFact, negativeField, gen);
  const probes = [];
  for (const fact of plan.facts) {
    for (const field of influenceFields(fact)) {
      const name = `${probes.length}-${fact.meaning}-${field}`.replace(/[^a-z0-9.-]+/gi, "-");
      probes.push({ name, factId: fact.id, field, fact: mutateFact(fact, field, unseenSource(plan.corpus)) });
    }
  }
  let identity = null;
  const list = plan.facts.find((fact) => fact.meaning === "list.items");
  if (list) {
    const inserted = structuredClone(list);
    const key = gen.text("k");
    const text = gen.text("row");
    inserted.fields.keys = [list.fields.keys[0], key, ...list.fields.keys.slice(1)];
    inserted.fields.items = [list.fields.items[0], text, ...list.fields.items.slice(1)];
    identity = { key, text, plan: { facts: withFact(plan.facts, inserted), visuals: plan.visuals, tagVisuals: plan.tagVisuals } };
  }
  return {
    file,
    cssPath,
    modelText: narrow,
    componentId: plan.componentId,
    plan: { facts: plan.facts, visuals: plan.visuals, tagVisuals: plan.tagVisuals },
    diagnostics: plan.diagnostics,
    negative: { field: negativeField, factId: negativeFact.id, plan: { facts: withFact(plan.facts, replacement), visuals: plan.visuals, tagVisuals: plan.tagVisuals } },
    probes,
    identity,
    hashes: {
      model390: fileSha(narrowPath),
      model1440: fileSha(widePath),
      modelsAgree: narrow === wide,
      css: sha256(css),
      oracle: sha256(oracle),
    },
  };
}

const rows = files.map(loadRow);
mkdirSync(raw, { recursive: true });
writeFileSync(join(evidence, "plan.json"), JSON.stringify({
  rows: rows.map((row) => ({
    file: row.file,
    componentId: row.componentId,
    hashes: row.hashes,
    diagnostics: row.diagnostics,
    facts: row.plan.facts,
    visuals: row.plan.visuals,
    negative: { factId: row.negative.factId, field: row.negative.field, fields: row.negative.plan.facts.find((fact) => fact.id.startsWith(row.negative.factId))?.fields || null },
    influence: row.probes.map((probe) => ({ name: probe.name, factId: probe.factId, field: probe.field })),
    identity: row.identity ? { key: row.identity.key, text: row.identity.text } : null,
  })),
}, null, 2));
console.log(rows.map((row) => `${row.file} facts=${row.plan.facts.length} probes=${row.probes.length} negative=${row.negative.factId} ${row.negative.field}`).join("\n"));

const uname = execFileSync("uname", ["-srm"], { encoding: "utf8" }).trim();
if (uname.startsWith("Darwin")) {
  console.error("refusing capture on Mac");
  process.exit(2);
}

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".png": "image/png", ".css": "text/css" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (url.pathname === "/harness.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end(`<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff;overflow:hidden;width:100%;height:100%}iframe{border:0;display:block;width:100%;height:100%}</style><iframe id=card></iframe><script src=/bundle.js></script><script type=module>import { replay, readTree } from "/replay.mjs"; window.contextReplay = { replay, readTree };</script>`);
  }
  if (url.pathname === "/blank.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  }
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  let file = null;
  if (rel === "bundle.js") file = join(fixturesRoot, "bundle.js");
  else if (rel === "replay.mjs") file = join(here, "replay.mjs");
  else if (rel.startsWith("oracle/")) file = join(fixturesRoot, "source/oracle", rel.slice("oracle/".length));
  else if (rel.startsWith("raw/")) file = join(raw, rel.slice("raw/".length));
  if (!file || file.includes("..")) { res.writeHead(404); return res.end("missing"); }
  try {
    const bytes = readFileSync(file);
    res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
    res.end(bytes);
  } catch {
    res.writeHead(404);
    res.end("missing");
  }
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-context-replay-${process.pid}`);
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
  hashes[name] = { sha256: sha256(bytes), size: pngSize(bytes), bytes: bytes.length };
}

const observations = {};
let chromeVersion = null;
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
  chromeVersion = version.Browser;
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
    socket.send(JSON.stringify({ id, method, params, sessionId }));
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
  function treeSource() {
    return `(() => {
      const root = document.body && document.body.firstElementChild;
      const view = root ? root.ownerDocument.defaultView : window;
      const walk = (el, path, out) => {
        const rect = el.getBoundingClientRect();
        const style = view.getComputedStyle(el);
        out.push({
          path, tag: el.tagName,
          text: [...el.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent).join(""),
          rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
          computed: { display: style.display, position: style.position, marginTop: style.marginTop, marginLeft: style.marginLeft, color: style.color, fontSize: style.fontSize, width: style.width, left: style.left, top: style.top },
        });
        [...el.children].forEach((child, index) => walk(child, path.concat(index), out));
      };
      const tree = [];
      if (root) walk(root, [], tree);
      return { tree, viewport: { innerWidth: window.innerWidth, innerHeight: window.innerHeight } };
    })()`;
  }
  function cardSource(row, plan, width, height) {
    return `(async () => {
      const api = window.contextReplay;
      if (!api) throw Error("replay module missing");
      const frame = document.querySelector("#card");
      frame.style.width = ${JSON.stringify(width + "px")};
      frame.style.height = ${JSON.stringify(height + "px")};
      const drawn = dui.drawModel(dui.readModel(${JSON.stringify(row.modelText)}), ${JSON.stringify(row.componentId)});
      const ready = new Promise((resolve) => {
        frame.onload = () => resolve(true);
        frame.srcdoc = drawn.html;
        setTimeout(() => {
          if (frame.contentDocument && frame.contentDocument.body && frame.contentDocument.body.childElementCount) resolve(true);
        }, 200);
      });
      await Promise.race([ready, new Promise((_, reject) => setTimeout(() => reject(Error("srcdoc timeout")), 4000))]);
      const doc = frame.contentDocument;
      const report = api.replay(doc, ${JSON.stringify(plan)});
      if (doc.fonts) await doc.fonts.ready;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      const root = doc.body.firstElementChild;
      return { unresolved: drawn.unresolved, report, tree: api.readTree(root), viewport: { innerWidth: doc.defaultView.innerWidth, innerHeight: doc.defaultView.innerHeight }, rootFont: doc.defaultView.getComputedStyle(doc.documentElement).fontSize };
    })()`;
  }

  for (const [width, height] of widths) {
    await size(width, height);
    for (const row of rows) {
      const slot = observations[row.file] ?? (observations[row.file] = {});
      const record = slot[String(width)] ?? (slot[String(width)] = { files: {}, arms: {} });
      await open(`${origin}/oracle/${row.file}.html`);
      record.reference = await evaluate(treeSource());
      await png(`${row.file}-${width}-reference.png`);
      await open(`${origin}/oracle/${row.file}.html`);
      record.repeat = await evaluate(treeSource());
      await png(`${row.file}-${width}-reference-repeat.png`);
      await open(`${origin}/harness.html`);
      await evaluate("window.contextReplay ? true : new Promise((resolve) => { const start = Date.now(); const tick = () => window.contextReplay || Date.now() - start > 4000 ? resolve(!!window.contextReplay) : setTimeout(tick, 20); tick(); })");
      record.arms.candidate = await evaluate(cardSource(row, row.plan, width, height));
      await png(`${row.file}-${width}-candidate.png`);
      if (row.identity) {
        record.identity = await evaluate(`(async () => window.contextReplay.replay(document.querySelector("#card").contentDocument, ${JSON.stringify(row.identity.plan)}))()`);
      }
      record.arms.negative = await evaluate(cardSource(row, row.negative.plan, width, height));
      await png(`${row.file}-${width}-negative.png`);
      for (const probe of row.probes) {
        try {
          const reading = await evaluate(cardSource(row, { facts: withFact(row.plan.facts, probe.fact), visuals: row.plan.visuals, tagVisuals: row.plan.tagVisuals }, width, height));
          record.arms[probe.name] = { field: probe.field, factId: probe.factId, applied: (reading.report?.applied || []).map((item) => ({ id: item.id, applied: item.applied, diagnostic: item.diagnostic || null, value: item.value ?? null })) };
          await png(`${row.file}-${width}-field-${probe.name}.png`);
          record.files[probe.name] = `${row.file}-${width}-field-${probe.name}.png`;
        } catch (error) {
          record.arms[probe.name] = { field: probe.field, factId: probe.factId, error: String(error).split("\n")[0] };
        }
      }
      record.files.reference = `${row.file}-${width}-reference.png`;
      record.files.repeat = `${row.file}-${width}-reference-repeat.png`;
      record.files.candidate = `${row.file}-${width}-candidate.png`;
      record.files.negative = `${row.file}-${width}-negative.png`;
      console.log("captured", row.file, width, Object.keys(record.files).length);
    }
  }

  const jobs = [];
  for (const row of rows) {
    for (const [width] of widths) {
      const record = observations[row.file][String(width)];
      jobs.push({ file: row.file, width, fields: Object.keys(record.files).filter((name) => record.files[name].includes("-field-")) });
    }
  }
  const metrics = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(jobs)};
    const crop = ${JSON.stringify(crop)};
    const delta = ${channelDelta};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/raw/")} + name;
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
    const compare = (a, b, limit) => {
      const w = Math.min(a.width, b.width, limit ? limit.w : Infinity);
      const h = Math.min(a.height, b.height, limit ? limit.h : Infinity);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4, j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h };
    };
    const out = {};
    for (const job of jobs) {
      const prefix = job.file + "-" + job.width + "-";
      const reference = pixels(await load(prefix + "reference.png"));
      const repeat = pixels(await load(prefix + "reference-repeat.png"));
      const candidate = pixels(await load(prefix + "candidate.png"));
      const negative = pixels(await load(prefix + "negative.png"));
      const row = {
        repeat: compare(reference, repeat, null),
        repeatCrop: compare(reference, repeat, crop),
        candidate: compare(candidate, reference, null),
        candidateCrop: compare(candidate, reference, crop),
        negative: compare(negative, reference, null),
        negativeCrop: compare(negative, reference, crop),
        negativeVsCandidate: compare(negative, candidate, null),
        negativeVsCandidateCrop: compare(negative, candidate, crop),
        nonblank: { reference: nonblank(reference), candidate: nonblank(candidate), negative: nonblank(negative), repeat: nonblank(repeat) },
        size: [reference.width, reference.height],
        fields: {},
      };
      for (const name of job.fields) {
        const image = pixels(await load(job.file + "-" + job.width + "-field-" + name + ".png"));
        row.fields[name] = { versusCandidate: compare(image, candidate, null), versusReference: compare(image, reference, null), nonblank: nonblank(image) };
      }
      out[job.file + ":" + job.width] = row;
    }
    return out;
  })()`);

  const plates = {};
  for (const [width] of widths) {
    await size(1800, 1700);
    await open(`${origin}/blank.html`);
    const plate = await evaluate(`(async () => {
      const rows = ${JSON.stringify(rows.map((row) => row.file))};
      const width = ${width};
      const crop = ${JSON.stringify(crop)};
      const canvas = document.createElement("canvas");
      canvas.width = 160 + 4 * (crop.w + 8);
      canvas.height = 36 + rows.length * (crop.h + 8);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
      ctx.fillText("reference  candidate  diff  negative   " + width, 8, 22);
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/raw/")} + name;
      });
      for (let index = 0; index < rows.length; index++) {
        const y = 36 + index * (crop.h + 8);
        ctx.fillStyle = "#333"; ctx.font = "12px sans-serif";
        ctx.fillText(rows[index], 8, y + 24);
        const reference = await load(rows[index] + "-" + width + "-reference.png");
        const candidate = await load(rows[index] + "-" + width + "-candidate.png");
        const negative = await load(rows[index] + "-" + width + "-negative.png");
        const draw = (image, column) => ctx.drawImage(image, 0, 0, crop.w, crop.h, 160 + column * (crop.w + 8), y, crop.w, crop.h);
        draw(reference, 0); draw(candidate, 1); draw(negative, 3);
        const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
        const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
        a.getContext("2d").drawImage(reference, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        b.getContext("2d").drawImage(candidate, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const diff = a.getContext("2d").createImageData(crop.w, crop.h);
        for (let i = 0; i < pa.data.length; i += 4) {
          const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
          diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
        }
        a.getContext("2d").putImageData(diff, 0, 0);
        ctx.drawImage(a, 160 + 2 * (crop.w + 8), y);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const name = `plate-${width}.png`;
    const bytes = Buffer.from(plate, "base64");
    writeFileSync(join(evidence, name), bytes);
    plates[name] = { sha256: sha256(bytes), size: pngSize(bytes), bytes: bytes.length };
    console.log("plate", width, plates[name].size);
  }

  function near(a, b) {
    return typeof a === "number" && typeof b === "number" && Math.abs(a - b) <= 1;
  }
  function geometry(reference, candidate) {
    const count = Math.max(reference?.tree?.length || 0, candidate?.tree?.length || 0);
    const nodes = [];
    for (let index = 0; index < count; index++) {
      const left = reference?.tree?.[index] || null;
      const right = candidate?.tree?.[index] || null;
      const rect = ["x", "y", "width", "height"].every((key) => near(left?.rect?.[key], right?.rect?.[key]));
      nodes.push({
        path: left?.path || right?.path || [],
        tag: left?.tag || null,
        text: { reference: left?.text ?? null, candidate: right?.text ?? null, same: (left?.text || "") === (right?.text || "") },
        rect: { reference: left?.rect || null, candidate: right?.rect || null, same: rect },
        computed: { reference: left?.computed || null, candidate: right?.computed || null },
      });
    }
    return nodes;
  }
  function identityRecord(before, after, inserted) {
    const left = before?.report?.applied?.find((item) => item.operation === "list-boxes")?.identity || null;
    const right = after?.applied?.find((item) => item.operation === "list-boxes")?.identity || null;
    if (!left || !right) return { recorded: false };
    const beforeKeys = left.map((item) => item.key);
    const preserved = left.filter((item) => {
      const found = right.find((entry) => entry.key === item.key);
      return found && found.identity === item.identity && found.text === item.text;
    }).map((item) => item.key);
    return {
      recorded: true,
      before: left,
      after: right,
      inserted,
      preserved,
      orderKept: preserved.join(",") === beforeKeys.join(","),
      pixelComparison: false,
    };
  }

  const report = {
    chrome: chromeVersion,
    uname,
    node: process.version,
    channelDelta,
    crop,
    scope: "text.run, list.items, layout.overlay, style.default, and length.resolve only. Not a general CSS or UI implementation.",
    plates,
    widths: {},
  };
  for (const [width] of widths) {
    report.widths[width] = {};
    for (const row of rows) {
      const seen = observations[row.file][String(width)];
      const metric = metrics[`${row.file}:${width}`];
      const repeatMismatch = metric?.repeat?.mismatch ?? 1;
      const influence = {};
      for (const probe of row.probes) {
        const pixels = metric?.fields?.[probe.name] || null;
        const arm = seen.arms[probe.name];
        influence[`${probe.factId} ${probe.field}`] = {
          field: probe.field,
          factId: probe.factId,
          influencesDrawing: pixels ? pixels.versusCandidate.mismatch > repeatMismatch : false,
          versusCandidate: pixels?.versusCandidate || null,
          versusReference: pixels?.versusReference || null,
          error: arm?.error || null,
        };
      }
      const nodes = geometry(seen.reference, seen.arms.candidate);
      report.widths[width][row.file] = {
        files: seen.files,
        hashes: row.hashes,
        viewport: { reference: seen.reference?.viewport || null, candidate: seen.arms.candidate?.viewport || null, repeat: seen.repeat?.viewport || null },
        rootFont: seen.arms.candidate?.rootFont || null,
        pixels: metric,
        gates: {
          "reference-repeat": repeatMismatch === 0,
          "candidate-within-repeat": (metric?.candidate?.mismatch ?? 1) <= repeatMismatch,
          "negative-distinguishes": (metric?.negativeCrop?.mismatch ?? 0) > negativeMin && (metric?.negativeVsCandidateCrop?.mismatch ?? 0) > (metric?.repeatCrop?.mismatch ?? 0),
          "negative-has-ink": (metric?.nonblank?.negative ?? 0) > nonblankMin,
          "reference-has-ink": (metric?.nonblank?.reference ?? 0) > nonblankMin,
        },
        negative: { factId: row.negative.factId, field: row.negative.field },
        influence,
        geometry: nodes,
        ink: {
          reference: (seen.reference?.tree || []).map((node) => node.text).filter(Boolean),
          candidate: (seen.arms.candidate?.tree || []).map((node) => node.text).filter(Boolean),
          nonblank: metric?.nonblank || null,
        },
        identity: identityRecord(seen.arms.candidate, seen.identity, row.identity ? { key: row.identity.key, text: row.identity.text } : null),
        diagnostics: row.diagnostics,
        unresolved: seen.arms.candidate?.unresolved || null,
      };
    }
  }
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  const brief = {};
  for (const [width] of widths) {
    brief[width] = {};
    for (const row of rows) {
      const item = report.widths[width][row.file];
      brief[width][row.file] = {
        gates: item.gates,
        pixels: {
          repeat: item.pixels?.repeat || null,
          candidate: item.pixels?.candidate || null,
          candidateCrop: item.pixels?.candidateCrop || null,
          negative: item.pixels?.negative || null,
          negativeCrop: item.pixels?.negativeCrop || null,
          negativeVsCandidate: item.pixels?.negativeVsCandidate || null,
          negativeVsCandidateCrop: item.pixels?.negativeVsCandidateCrop || null,
          nonblank: item.pixels?.nonblank || null,
        },
        influence: Object.fromEntries(Object.entries(item.influence).map(([key, value]) => [key, value.influencesDrawing])),
        identity: item.identity,
        viewport: item.viewport,
        rootFont: item.rootFont,
      };
    }
  }
  writeFileSync(join(evidence, "brief.json"), JSON.stringify({ chrome: chromeVersion, uname, node: process.version, plates, brief }, null, 2));
  console.log(JSON.stringify(brief, null, 2));
} finally {
  browser.kill("SIGKILL");
  await new Promise((resolve) => server.close(resolve));
}
if (!chromeVersion) process.exit(1);
