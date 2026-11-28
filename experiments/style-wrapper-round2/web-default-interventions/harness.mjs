// Causal toggles on the product card. Chrome reference is captured twice in
// separate targets. Stock, one intervention, and one inverse are drawn with
// dui.drawModel. The negative twin is the existing oracle twin. Loopback only.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { CARD_STYLE, held, operationsFor, primary, probes } from "./operations.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const fixtures = join(repo, "experiments/run39-rule-fixtures");
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;
const ids = ["text.run", "list.items", "control.action", "navigation.destination"];
const arms = ["reference-a", "reference-b", "stock", "intervention", "inverse", "negative"];

const { rows } = await import(pathToFileURL(join(fixtures, "fixtures.mjs")).href);
const selected = ids.map((id) => {
  const row = rows.find((item) => item.id === id);
  if (!row) throw Error("missing fixture " + id);
  return row;
});

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}
function modelPath(row, width) {
  return join(fixtures, "evidence/models", `${row.file}-${width}.json`);
}

const navModels = widths.map(([width]) => readJson(modelPath(selected.find((row) => row.id === "navigation.destination"), width)));
const operations = operationsFor({ "navigation.destination": navModels });
mkdirSync(raw, { recursive: true });
writeFileSync(join(evidence, "operations.json"), JSON.stringify({
  cardStyle: CARD_STYLE,
  product: "apps/canvas/src/features/model/modelDocument.ts",
  reference: "experiments/run39-rule-fixtures/source/oracle",
  note: "Operation values are UA revert, the initial value, the card's declared body font, or the archive declaration. Reference pixels are not inputs.",
  rows: operations,
}, null, 2));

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
      if (spec.ink && el.childNodes.length) {
        const range = rootExpr.createRange();
        range.selectNodeContents(el);
        const ink = range.getBoundingClientRect();
        out.ink = { x: ink.x, y: ink.y, width: ink.width, height: ink.height };
      }
      if (spec.style) { out.style = {}; for (const key of spec.style) out.style[key] = style[key]; }
      if (spec.attr) { out.attr = {}; for (const key of spec.attr) out.attr[key] = el.getAttribute(key); }
      return out;
    });
  })(${rootExpr})`;
}

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json", ".png": "image/png", ".css": "text/css" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (url.pathname === "/blank.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.setHeader("cache-control", "no-store");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  }
  if (url.pathname === "/harness.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.setHeader("cache-control", "no-store");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}iframe{border:0;display:block}</style><iframe id=card></iframe><script src=/bundle.js></script>");
  }
  if (url.pathname === "/ua.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.setHeader("cache-control", "no-store");
    return res.end("<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box}html,body{margin:0;background:#fff}body{font:16px system-ui,sans-serif}</style><p id=p>Wrap</p><ul id=list><li>Alpha</li></ul><button id=button>Save</button><a id=a href=/inbox>Inbox</a>");
  }
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  let file = null;
  if (rel === "bundle.js") file = join(fixtures, "bundle.js");
  else if (rel.startsWith("models/")) file = join(fixtures, "evidence/models", rel.slice("models/".length));
  else if (rel.startsWith("oracle/")) file = join(fixtures, "source/oracle", rel.slice("oracle/".length));
  else if (rel.startsWith("raw/")) file = join(raw, rel.slice("raw/".length));
  if (!file || !file.startsWith(repo) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.setHeader("cache-control", "no-store");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-default-interventions-${process.pid}`);
rmSync(profile, { recursive: true, force: true });
mkdirSync(profile, { recursive: true });
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });

const observations = { rows: {}, ua: {} };
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(raw, name), bytes);
  hashes[name] = sha256(bytes);
  return bytes.length;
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
  async function evaluate(sessionId, expression) {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }, sessionId);
    if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text || "evaluate failed");
    return result.value;
  }
  async function open(sessionId, url) {
    await send("Page.navigate", { url }, sessionId);
    await evaluate(sessionId, "document.readyState === 'complete' ? true : new Promise((resolve) => addEventListener('load', () => resolve(true), { once: true }))");
    await evaluate(sessionId, "document.fonts ? document.fonts.ready : true");
  }
  async function shot(sessionId, name) {
    const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true }, sessionId);
    const bytes = writePng(name, data);
    console.log("png", name, bytes);
  }
  async function session(width, height, fn) {
    const { targetId } = await send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    try {
      await send("Page.enable", {}, sessionId);
      await send("Runtime.enable", {}, sessionId);
      await send("Network.enable", {}, sessionId);
      await send("Network.setCacheDisabled", { cacheDisabled: true }, sessionId);
      await send("Emulation.setEmulatedMedia", { features: [
        { name: "prefers-color-scheme", value: "light" },
        { name: "prefers-reduced-motion", value: "reduce" },
      ] }, sessionId);
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
      return await fn(sessionId);
    } finally {
      await send("Target.closeTarget", { targetId }).catch(() => {});
    }
  }

  for (const [width, height] of widths) {
    observations.ua[width] = await session(width, height, async (sessionId) => {
      await open(sessionId, `${origin}/ua.html`);
      return evaluate(sessionId, `(() => {
        const style = (id) => getComputedStyle(document.getElementById(id));
        const pick = (id, keys) => Object.fromEntries(keys.map((key) => [key, style(id)[key]]));
        return {
          bodyFont: style("p").font,
          paragraph: pick("p", ["marginTop", "marginBottom", "fontSize"]),
          list: pick("list", ["marginTop", "marginBottom", "paddingLeft"]),
          button: pick("button", ["fontFamily", "fontSize", "fontWeight", "paddingTop", "borderTopWidth"]),
        };
      })()`);
    });
    for (const row of selected) {
      const specs = probes[row.id];
      const slot = observations.rows[row.id] ?? (observations.rows[row.id] = {});
      const record = slot[String(width)] ?? (slot[String(width)] = { files: {}, arms: {} });
      const oracle = `${origin}/oracle/${row.file}.html?arm=`;
      for (const arm of ["reference-a", "reference-b"]) {
        await session(width, height, async (sessionId) => {
          await open(sessionId, oracle + arm);
          record.arms[arm] = { probes: await evaluate(sessionId, probeSource(specs, "document")) };
          const name = `${row.file}-${width}-${arm}.png`;
          await shot(sessionId, name);
          record.files[arm] = name;
        });
      }
      await session(width, height, async (sessionId) => {
        await open(sessionId, `${origin}/oracle/${row.file}.negative.html?arm=negative`);
        record.arms.negative = { probes: await evaluate(sessionId, probeSource(specs, "document")) };
        const name = `${row.file}-${width}-negative.png`;
        await shot(sessionId, name);
        record.files.negative = name;
      });
      const componentId = `src/${row.file}.tsx#${row.fn}`;
      const modelUrl = `/models/${row.file}-${width}.json`;
      for (const arm of ["stock", "intervention", "inverse"]) {
        const op = arm === "stock" ? null : operations[row.id][arm];
        await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/harness.html?arm=${arm}`);
          record.arms[arm] = await evaluate(sessionId, `(async () => {
            const text = await fetch(${JSON.stringify(modelUrl)}).then((response) => {
              if (!response.ok) throw Error("model HTTP " + response.status);
              return response.text();
            });
            const model = dui.readModel(text);
            const drawn = dui.drawModel(model, ${JSON.stringify(componentId)});
            const doc = new DOMParser().parseFromString(drawn.html, "text/html");
            const style = doc.querySelector("style");
            const before = style ? style.textContent : "";
            const op = ${JSON.stringify(op)};
            const expected = ${JSON.stringify(CARD_STYLE)};
            if (before !== expected) throw Error("card style drifted: " + before);
            let extra = null;
            if (op && op.kind === "remove") {
              const parts = before.split(op.exact);
              if (parts.length !== 2) throw Error("remove count " + (parts.length - 1));
              style.textContent = parts.join("");
            } else if (op && op.kind === "append") {
              if (!/^[a-z-]+\\{[a-z-]+:[^;{}]+\\}$/.test(op.extra)) throw Error("not one declaration");
              const node = doc.createElement("style");
              node.setAttribute("data-causal", "1");
              node.textContent = op.extra;
              doc.head.append(node);
              extra = node.textContent;
            } else if (op) throw Error("unknown operation");
            const frame = document.querySelector("#card");
            frame.style.width = ${JSON.stringify(width + "px")};
            frame.style.height = ${JSON.stringify(height + "px")};
            const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
            frame.srcdoc = "<!doctype html>" + doc.documentElement.outerHTML;
            await ready;
            const view = frame.contentDocument;
            if (view.fonts) await view.fonts.ready;
            const rules = [...view.querySelectorAll("style")].map((node) => node.textContent);
            return { unresolved: drawn.unresolved.slice(0, 40), before, after: style.textContent, extra, rules, probes: ${probeSource(specs, "view")} };
          })()`);
          const name = `${row.file}-${width}-${arm}.png`;
          await shot(sessionId, name);
          record.files[arm] = name;
        });
      }
      console.log("captured", row.id, width);
    }
  }

  const jobs = [];
  for (const row of selected) for (const [width] of widths) jobs.push({ id: row.id, file: row.file, width });
  const metrics = await session(1600, 1000, async (sessionId) => {
    await open(sessionId, `${origin}/blank.html`);
    return evaluate(sessionId, `(async () => {
      const jobs = ${JSON.stringify(jobs)};
      const arms = ${JSON.stringify(arms)};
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
      const nonblank = (image, limit) => {
        const w = Math.min(image.width, limit ? limit.w : image.width);
        const h = Math.min(image.height, limit ? limit.h : image.height);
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
      const one = async (name) => { try { return pixels(await load(name)); } catch (error) { return { error: String(error) }; } };
      const out = {};
      for (const job of jobs) {
        const loaded = {};
        for (const arm of arms) loaded[arm] = await one(job.file + "-" + job.width + "-" + arm + ".png");
        const pack = (limit) => {
          const pair = (left, right) => loaded[left] && loaded[left].data && loaded[right] && loaded[right].data ? compare(loaded[left], loaded[right], limit) : null;
          return {
            repeat: pair("reference-a", "reference-b"),
            baseline: pair("stock", "reference-a"),
            baselineRepeat: pair("stock", "reference-b"),
            intervention: pair("intervention", "reference-a"),
            interventionRepeat: pair("intervention", "reference-b"),
            inverse: pair("inverse", "reference-a"),
            negative: pair("negative", "reference-a"),
            inverseVsStock: pair("inverse", "stock"),
            interventionVsStock: pair("intervention", "stock"),
            interventionVsNegative: pair("intervention", "negative"),
          };
        };
        const count = (image) => image && image.data ? { whole: nonblank(image, null), crop: nonblank(image, crop) } : null;
        out[job.id + ":" + job.width] = {
          size: Object.fromEntries(arms.map((arm) => [arm, loaded[arm] && loaded[arm].width ? [loaded[arm].width, loaded[arm].height] : null])),
          errors: Object.fromEntries(arms.map((arm) => [arm, loaded[arm] && loaded[arm].error || null])),
          nonblank: Object.fromEntries(arms.map((arm) => [arm, count(loaded[arm])])),
          whole: pack(null),
          crop: pack(crop),
        };
      }
      return out;
    })()`);
  });

  for (const [width] of widths) {
    const plate = await session(2600, 1500, async (sessionId) => {
      await open(sessionId, `${origin}/blank.html`);
      return evaluate(sessionId, `(async () => {
        const rows = ${JSON.stringify(selected.map((row) => ({ id: row.id, file: row.file })))};
        const width = ${width};
        const crop = ${JSON.stringify(crop)};
        const columns = ${JSON.stringify(["reference-a", "stock", "intervention", "inverse", "negative"])};
        const canvas = document.createElement("canvas");
        canvas.width = 188 + (columns.length + 1) * (crop.w + 8);
        canvas.height = 36 + rows.length * (crop.h + 28);
        const ctx = canvas.getContext("2d");
        ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
        ctx.fillText("width " + width + "  reference  stock  intervention  inverse  negative  intervention-reference >${channelDelta}", 8, 22);
        const load = (name) => new Promise((resolve) => {
          const image = new Image();
          image.onload = () => resolve(image);
          image.onerror = () => resolve(null);
          image.src = ${JSON.stringify(origin + "/raw/")} + name;
        });
        for (let index = 0; index < rows.length; index++) {
          const y = 36 + index * (crop.h + 28);
          ctx.fillStyle = "#1a1a1a"; ctx.font = "sans-serif";
          ctx.fillText(rows[index].id, 8, y + 16);
          const images = [];
          for (let col = 0; col < columns.length; col++) {
            const image = await load(rows[index].file + "-" + width + "-" + columns[col] + ".png");
            images.push(image);
            if (image) ctx.drawImage(image, 0, 0, crop.w, crop.h, 180 + col * (crop.w + 8), y, crop.w, crop.h);
          }
          const chrome = images[0];
          const intervention = images[2];
          if (!chrome || !intervention) continue;
          const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
          const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
          a.getContext("2d").drawImage(chrome, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
          b.getContext("2d").drawImage(intervention, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
          const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
          const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
          const diff = a.getContext("2d").createImageData(crop.w, crop.h);
          for (let i = 0; i < pa.data.length; i += 4) {
            const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
            diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
          }
          a.getContext("2d").putImageData(diff, 0, 0);
          ctx.drawImage(a, 180 + columns.length * (crop.w + 8), y);
          const url = a.toDataURL("image/png").split(",")[1];
          rows[index].diff = url;
        }
        return { plate: canvas.toDataURL("image/png").split(",")[1], diffs: Object.fromEntries(rows.map((row) => [row.file, row.diff || null])) };
      })()`);
    });
    const plateName = `plate-${width}.png`;
    writeFileSync(join(evidence, plateName), Buffer.from(plate.plate, "base64"));
    hashes[plateName] = sha256(readFileSync(join(evidence, plateName)));
    for (const [file, diff] of Object.entries(plate.diffs)) {
      if (!diff) continue;
      const name = `${file}-${width}-intervention-diff.png`;
      writePng(name, diff);
    }
    console.log("plate", width);
  }

  function valueOf(list, name, key) {
    const item = (list || []).find((probe) => probe.name === name);
    if (!item || item.missing) return { missing: true };
    if (key === "text") return item.text ?? null;
    if (item.attr && Object.hasOwn(item.attr, key)) return item.attr[key];
    if (item.rect && Object.hasOwn(item.rect, key)) return item.rect[key];
    if (item.style && Object.hasOwn(item.style, key)) return item.style[key];
    return null;
  }
  function numeric(value) {
    if (typeof value === "number") return value;
    if (typeof value !== "string") return null;
    const parsed = Number.parseFloat(value);
    return Number.isFinite(parsed) ? parsed : null;
  }
  function absent(value) {
    return value === null || value === undefined || (typeof value === "object" && value.missing);
  }
  function close(left, right, tol) {
    if (absent(left) || absent(right)) return absent(left) && absent(right);
    if (tol === 0) return left === right;
    const a = numeric(left);
    const b = numeric(right);
    if (a === null || b === null) return left === right;
    return Math.abs(a - b) <= tol;
  }
  function armProbes(seen, arm) {
    const record = seen.arms[arm];
    return record?.probes || null;
  }
  function geometry(list) {
    const out = {};
    for (const probe of list || []) {
      out[probe.name] = { missing: !!probe.missing, rect: probe.rect || null, style: probe.style || null, text: probe.text ?? null, attr: probe.attr || null, ink: probe.ink || null };
    }
    return out;
  }
  function checkFields(fields, left, right) {
    return fields.map(([name, key, tol]) => {
      const a = valueOf(left, name, key);
      const b = valueOf(right, name, key);
      return { name, key, reference: b, observed: a, match: close(a, b, tol) };
    });
  }

  const reportRows = [];
  for (const row of selected) {
    const item = { id: row.id, operation: operations[row.id], widths: {} };
    for (const [width] of widths) {
      const seen = observations.rows[row.id][String(width)];
      const metric = metrics[`${row.id}:${width}`];
      const whole = metric?.whole || {};
      const repeat = whole.repeat?.mismatch ?? null;
      const baseline = whole.baseline?.mismatch ?? null;
      const intervention = whole.intervention?.mismatch ?? null;
      const refA = armProbes(seen, "reference-a");
      const refB = armProbes(seen, "reference-b");
      const stock = armProbes(seen, "stock");
      const changed = armProbes(seen, "intervention");
      const inverse = armProbes(seen, "inverse");
      const primaryVsRef = checkFields(primary[row.id], changed, refA);
      const primaryVsRefB = checkFields(primary[row.id], changed, refB);
      const stockVsRef = checkFields(primary[row.id], stock, refA);
      const inverseVsRef = checkFields(primary[row.id], inverse, refA);
      const inverseVsStock = checkFields(primary[row.id], inverse, stock);
      const heldVsRef = checkFields(held[row.id], changed, refA);
      const heldVsStock = checkFields(held[row.id], changed, stock);
      const refAVsB = checkFields(primary[row.id], refA, refB);
      const reduced = repeat !== null && baseline !== null && intervention !== null && intervention + repeat < baseline;
      const repeatStable = repeat === 0 && refAVsB.every((field) => field.match);
      const primaryMatched = primaryVsRef.every((field) => field.match) && primaryVsRefB.every((field) => field.match);
      const stockDiffered = stockVsRef.some((field) => !field.match);
      const inverseStayed = row.id === "navigation.destination"
        ? inverseVsRef.some((field) => field.key === "x" && field.name === "inbox" && !field.match)
        : inverseVsStock.every((field) => field.match) && inverseVsRef.some((field) => !field.match);
      const isolation = heldVsStock.every((field) => field.match);
      let verdict = "unsupported";
      if (repeatStable && reduced && primaryMatched && stockDiffered && inverseStayed && isolation) {
        verdict = intervention === 0 ? "supported" : "supported-with-residual";
      } else if (repeatStable && reduced && primaryMatched) {
        verdict = "partial";
      }
      const nonblank = metric?.nonblank || {};
      item.widths[width] = {
        files: seen.files,
        unresolved: {
          stock: seen.arms.stock?.unresolved || null,
          intervention: seen.arms.intervention?.unresolved || null,
        },
        operationEvidence: {
          stockRules: seen.arms.stock?.rules || null,
          interventionRules: seen.arms.intervention?.rules || null,
          inverseRules: seen.arms.inverse?.rules || null,
          interventionExtra: seen.arms.intervention?.extra || null,
          inverseExtra: seen.arms.inverse?.extra || null,
        },
        geometry: {
          referenceA: geometry(refA),
          referenceB: geometry(refB),
          stock: geometry(stock),
          intervention: geometry(changed),
          inverse: geometry(inverse),
          negative: geometry(armProbes(seen, "negative")),
        },
        counts: {
          repeat,
          baselineMismatch: baseline,
          baselineRepeat: whole.baselineRepeat?.mismatch ?? null,
          interventionMismatch: intervention,
          interventionRepeat: whole.interventionRepeat?.mismatch ?? null,
          inverseMismatch: whole.inverse?.mismatch ?? null,
          negativeMismatch: whole.negative?.mismatch ?? null,
          interventionVsStock: whole.interventionVsStock?.mismatch ?? null,
          inverseVsStock: whole.inverseVsStock?.mismatch ?? null,
          interventionVsNegative: whole.interventionVsNegative?.mismatch ?? null,
        },
        crop: metric?.crop || null,
        imageErrors: metric?.errors || null,
        whole,
        nonblank,
        gates: {
          "nonblank-reference": (nonblank["reference-a"]?.whole || 0) > nonblankMin,
          "nonblank-stock": (nonblank.stock?.whole || 0) > nonblankMin,
          "nonblank-intervention": (nonblank.intervention?.whole || 0) > nonblankMin,
          "negative-control": (whole.negative?.mismatch || 0) > negativeMin,
          "repeat-stable": repeatStable,
        },
        checks: { primaryVsRef, primaryVsRefB, stockVsRef, inverseVsRef, inverseVsStock, heldVsRef, heldVsStock, refAVsB },
        flags: { reduced, primaryMatched, stockDiffered, inverseStayed, isolation },
        verdict,
      };
    }
    const verdicts = Object.values(item.widths).map((detail) => detail.verdict);
    item.verdict = verdicts.every((verdict) => verdict === verdicts[0]) ? verdicts[0] : "mixed";
    item.residual = Object.fromEntries(Object.entries(item.widths).map(([width, detail]) => [width, {
      interventionMismatch: detail.counts.interventionMismatch,
      cropInterventionMismatch: detail.crop?.intervention?.mismatch ?? null,
      unmatchedPrimary: detail.checks.primaryVsRef.filter((field) => !field.match),
      unmatchedHeld: detail.checks.heldVsRef.filter((field) => !field.match),
    }]));
    item.alternatives = alternativesFor(row.id, item);
    reportRows.push(item);
    console.log(row.id, item.verdict, JSON.stringify(Object.fromEntries(Object.entries(item.widths).map(([width, detail]) => [width, detail.counts]))));
  }

  const report = {
    method: {
      vm: process.env.BOAT_SANDBOX || null,
      chrome: version.Browser,
      node: process.version,
      widths,
      crop,
      channelDelta,
      nonblankMin,
      negativeMin,
      arms,
      cardStyle: CARD_STYLE,
      product: "apps/canvas/src/features/model/modelDocument.ts drawModel",
      reference: "experiments/run39-rule-fixtures/source/oracle, two fresh targets",
      inputs: "UA revert, CSS initial unset, removal of button{font:inherit}, or the archive's declared physical margin. Reference pixels are outputs only.",
      bundleSha256: sha256(readFileSync(join(fixtures, "bundle.js"))),
      cardSourceSha256: sha256(readFileSync(join(repo, "apps/canvas/src/features/model/modelDocument.ts"))),
    },
    uaObservation: observations.ua,
    rows: reportRows,
    hashes,
  };
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  console.log("wrote", join(evidence, "results.json"));
  socket.close();
} finally {
  browser.kill();
  server.close();
  rmSync(profile, { recursive: true, force: true });
}

function alternativesFor(id, item) {
  const both = (pred) => Object.values(item.widths).every(pred);
  const residual = both((detail) => (detail.counts.interventionMismatch || 0) > 0);
  if (id === "text.run") {
    return [
      { name: "ua-paragraph-margin", status: item.verdict.startsWith("supported") ? "supported" : "unsupported" },
      { name: "shaping", status: residual ? "retained" : "rejected-for-this-count", note: "Line height and width are held. A zero residual rejects shaping as the source of the stock count." },
    ];
  }
  if (id === "list.items") {
    return [
      { name: "ua-list-margin", status: item.verdict.startsWith("supported") ? "supported" : "unsupported" },
      { name: "row-identity-across-insertion", status: "retained", note: "This toggle does not insert a row or compare keys." },
    ];
  }
  if (id === "control.action") {
    const borderKeys = ["borderTopWidth", "borderTopStyle", "paddingTop", "paddingRight", "paddingBottom", "paddingLeft"];
    const borderMatches = both((detail) => {
      const left = detail.geometry.intervention.button?.style || {};
      const right = detail.geometry.referenceA.button?.style || {};
      return borderKeys.every((key) => left[key] === right[key]);
    });
    const sameAsEnabledTwin = both((detail) => detail.counts.interventionVsNegative === 0);
    return [
      { name: "button-font-inheritance", status: item.verdict.startsWith("supported") ? "supported" : "unsupported" },
      { name: "ua-button-border-and-padding", status: borderMatches ? "rejected-for-this-count" : "retained", note: "Computed border and padding are compared with the reference." },
      { name: "disabled-attribute", status: "retained", note: sameAsEnabledTwin ? "The card omits the disabled attribute. Intervention pixels match the enabled negative twin, so the remaining count is that omission." : "The card omits the disabled attribute. Activation is not tested." },
    ];
  }
  return [
    { name: "physical-margin-right", status: item.verdict.startsWith("supported") ? "supported" : "unsupported" },
    { name: "logical-margin-mapping", status: "retained", note: "The model still stores the declaration as unresolved marginStart and marginEnd. This arm paints the archive text; it does not change extraction." },
    { name: "destination-and-history", status: "retained", note: "Both hrefs are compared. Back-stack behavior is not." },
    { name: "underline", status: residual ? "retained" : "rejected-for-this-count" },
  ];
}
