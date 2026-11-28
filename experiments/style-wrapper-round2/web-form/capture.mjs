// Fresh control.edit capture. Chrome reference pages stay in this process.
// The field wrapper receives only the frozen model and a plan.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { authoredBoxes } from "./box.mjs";
import { buildPlan, editDisabled, editValue } from "./fields.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
const vm = process.env.CAPTURE_VM || "";
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const componentId = "src/control-edit.tsx#Edit";
const modelText = readFileSync(join(here, "model/control-edit.json"), "utf8");
const model = JSON.parse(modelText);
const plan = buildPlan(model);
const boxes = authoredBoxes(model);
const emptyPlan = editValue(editValue(plan, 0, ""), 1, "");
const changedPlan = editValue(plan, 1, "Bea");
const disabledPlan = editDisabled(plan, 1, true);
const css = "input { display: block; width: 120px; height: 28px; margin-bottom: 8px; }";

function shell(body) {
  return `<!doctype html>
<meta charset="utf-8">
<style>
  * { box-sizing: border-box }
  html, body { margin: 0; background: #fff }
  body { font: 16px system-ui, sans-serif }
${css}
</style>
${body}
`;
}

const references = {
  chrome: shell(`<section><input aria-label="Name" value=""><input aria-label="Name" value="Ada"></section>`),
  empty: shell(`<section><input aria-label="Name" value=""><input aria-label="Name" value=""></section>`),
  changed: shell(`<section><input aria-label="Name" value=""><input aria-label="Name" value="Bea"></section>`),
  disabled: shell(`<section><input aria-label="Name" value=""><input aria-label="Name" value="Ada" disabled></section>`),
};

function sha256(text) {
  return createHash("sha256").update(text).digest("hex");
}

const rawDir = join(here, "evidence/raw");
mkdirSync(rawDir, { recursive: true });
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".png": "image/png" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (url.pathname === "/harness.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end(`<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}iframe{border:0;display:block}</style><iframe id=card></iframe><script src=/bundle.js></script><script type=module>import * as Fields from "/fields.mjs"; import * as Box from "/box.mjs"; window.Fields = Fields; window.Box = Box;</script>`);
  }
  const reference = references[url.pathname.slice(1).replace(/\.html$/, "")];
  if (reference && url.pathname.endsWith(".html")) {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end(reference);
  }
  const file = join(here, decodeURIComponent(url.pathname));
  if (!file.startsWith(here) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-form-chrome-${process.pid}`);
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
  writeFileSync(join(rawDir, name), Buffer.from(data, "base64"));
}
async function size(width, height) {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
}

const probeSource = `(() => {
  const keys = ["display","width","height","marginBottom","fontFamily","fontSize","color","backgroundColor","borderTopWidth","borderTopStyle","borderTopColor","paddingTop","paddingLeft","appearance","outlineStyle","outlineWidth","boxSizing"];
  const read = (doc) => {
    const inputs = [...doc.querySelectorAll("input")].map((el) => {
      const style = doc.defaultView.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const paint = {};
      for (const key of keys) paint[key] = style[key];
      return {
        id: el.dataset.modelNode || null,
        type: el.type,
        value: el.value,
        defaultValue: el.defaultValue,
        placeholder: el.placeholder,
        disabled: el.disabled,
        attrValue: el.getAttribute("value"),
        aria: el.getAttribute("aria-label"),
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        style: paint,
      };
    });
    return {
      text: (doc.body.innerText || "").replace(/\\s+/g, " ").trim(),
      forms: doc.querySelectorAll("form").length,
      compat: doc.compatMode,
      inputs,
    };
  };
  return read;
})()`;

function cardExpression(width, height, planValue, boxValue, focus) {
  return `(async () => {
    if (!window.Fields || !window.Box) throw Error("wrapper modules did not load");
    const read = ${probeSource};
    const drawn = dui.drawModel(dui.readModel(${JSON.stringify(modelText)}), ${JSON.stringify(componentId)});
    const frame = document.querySelector("#card");
    frame.style.width = "${width}px";
    frame.style.height = "${height}px";
    const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
    frame.srcdoc = drawn.html;
    await ready;
    const doc = frame.contentDocument;
    if (doc.fonts) await doc.fonts.ready;
    const plan = ${JSON.stringify(planValue)};
    const boxes = ${JSON.stringify(boxValue)};
    const applied = plan ? window.Fields.applyPlan(doc, plan) : null;
    const boxed = boxes ? window.Box.applyBoxes(doc, boxes) : null;
    let focused = false;
    if (${focus ? "true" : "false"}) {
      const field = doc.querySelectorAll("input")[1];
      if (field) { field.focus(); focused = doc.activeElement === field; }
    }
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))));
    return { unresolved: drawn.unresolved, applied, boxed, focused, probe: read(doc) };
  })()`;
}

const observations = { widths: {}, plans: { original: plan, empty: emptyPlan, changed: changedPlan, disabled: disabledPlan } };

for (const [width, height] of widths) {
  await size(width, height);
  const slot = observations.widths[String(width)] = { arms: {} };
  async function reference(file, page, focus) {
    await open(`${origin}/${page}.html`);
    let focused = false;
    if (focus) {
      focused = await evaluate(`(() => { const el = document.querySelector('input[value="Ada"]'); if (!el) return false; el.focus(); return document.activeElement === el; })()`);
      await evaluate("new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))");
    }
    const probe = await evaluate(`(${probeSource})(document)`);
    await png(`${width}-${file}.png`);
    return { probe, focused };
  }
  slot.arms.chrome = await reference("chrome", "chrome", false);
  slot.arms["chrome-repeat"] = await reference("chrome-repeat", "chrome", false);
  slot.arms["chrome-focus"] = await reference("chrome-focus", "chrome", true);
  slot.arms["chrome-empty"] = await reference("chrome-empty", "empty", false);
  slot.arms["chrome-changed"] = await reference("chrome-changed", "changed", false);
  slot.arms["chrome-disabled"] = await reference("chrome-disabled", "disabled", false);

  async function card(name, planValue, boxValue, focus) {
    await open(`${origin}/harness.html`);
    const record = await evaluate(cardExpression(width, height, planValue, boxValue, focus));
    await png(`${width}-${name}.png`);
    slot.arms[name] = record;
    console.log("captured", width, name, record.probe?.text, record.probe?.inputs?.map((item) => item.value).join("|"));
  }
  await card("draw", null, null, false);
  await card("fields", plan, null, false);
  await card("repair", plan, boxes, false);
  await card("repair-repeat", plan, boxes, false);
  await card("empty", emptyPlan, boxes, false);
  await card("changed", changedPlan, boxes, false);
  await card("disabled", disabledPlan, boxes, false);
  await card("focus", plan, boxes, true);
}

const jobs = [];
for (const [width] of widths) jobs.push(width);
const metrics = await evaluate(`(async () => {
  const widths = ${JSON.stringify(widths.map(([width]) => width))};
  const arms = ${JSON.stringify(["chrome", "chrome-repeat", "chrome-focus", "chrome-empty", "chrome-changed", "chrome-disabled", "draw", "fields", "repair", "repair-repeat", "empty", "changed", "disabled", "focus"])};
  const pairs = ${JSON.stringify([
    ["chromeRepeat", "chrome", "chrome-repeat"],
    ["drawVsChrome", "draw", "chrome"],
    ["fieldsVsChrome", "fields", "chrome"],
    ["repairVsChrome", "repair", "chrome"],
    ["repairRepeat", "repair", "repair-repeat"],
    ["emptyVsRepair", "empty", "repair"],
    ["emptyVsChrome", "chrome-empty", "chrome"],
    ["changedVsRepair", "changed", "repair"],
    ["changedVsChromeChanged", "changed", "chrome-changed"],
    ["disabledVsRepair", "disabled", "repair"],
    ["disabledVsChromeDisabled", "disabled", "chrome-disabled"],
    ["focusVsRepair", "focus", "repair"],
    ["chromeFocusVsChrome", "chrome-focus", "chrome"],
    ["fieldsVsRepair", "fields", "repair"],
  ])};
  const crop = ${JSON.stringify(crop)};
  const delta = ${channelDelta};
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
  const out = {};
  const cache = {};
  for (const width of widths) {
    const images = {};
    for (const arm of arms) images[arm] = pixels(await load(width + "-" + arm + ".png"));
    cache[width] = images;
    const pack = (limit) => Object.fromEntries(pairs.map(([name, a, b]) => [name, compare(images[a], images[b], limit)]));
    const count = (image) => ({ whole: nonblank(image, null), crop: nonblank(image, crop) });
    out[width] = {
      size: Object.fromEntries(arms.map((arm) => [arm, [images[arm].width, images[arm].height]])),
      nonblank: Object.fromEntries(arms.map((arm) => [arm, count(images[arm])])),
      whole: pack(null),
      crop: pack(crop),
    };
  }
  window.__frames = cache;
  return out;
})()`);

function styleDiff(a, b) {
  const keys = new Set([...Object.keys(a || {}), ...Object.keys(b || {})]);
  const diff = {};
  for (const key of keys) if (a?.[key] !== b?.[key]) diff[key] = { chrome: b?.[key] ?? null, other: a?.[key] ?? null };
  return diff;
}

const checks = [];
function check(name, ok, detail) {
  checks.push({ name, ok: !!ok, detail: detail ?? null });
}

for (const [width] of widths) {
  const arms = observations.widths[String(width)].arms;
  const values = (name) => arms[name].probe.inputs.map((item) => item.value);
  check(`draw-placeholder-${width}`, arms.draw.probe.text === "[input][input]" && arms.draw.probe.inputs.length === 0 && arms.draw.unresolved.includes("input"), arms.draw.probe.text);
  check(`repair-dom-${width}`, values("repair").join(",") === ",Ada" && arms.repair.probe.inputs.every((item) => item.aria == null) && arms.repair.probe.forms === 0, values("repair"));
  check(`changed-dom-${width}`, values("changed").join(",") === ",Bea" && arms.changed.probe.inputs[1].rect.width === arms.repair.probe.inputs[1].rect.width, values("changed"));
  check(`empty-dom-${width}`, values("empty").join(",") === ",", values("empty"));
  check(`disabled-dom-${width}`, arms.disabled.probe.inputs[1].disabled === true && arms.disabled.probe.inputs[1].value === "Ada" && arms.disabled.probe.inputs[0].disabled === false, arms.disabled.probe.inputs.map((item) => item.disabled));
  check(`focus-dom-${width}`, arms.focus.focused === true && arms.focus.probe.inputs[1].value === "Ada", arms.focus.focused);
  check(`chrome-dom-${width}`, values("chrome").join(",") === ",Ada" && arms.chrome.probe.inputs[1].aria === "Name", values("chrome"));
  check(`fields-dom-${width}`, values("fields").join(",") === ",Ada" && arms.fields.boxed == null, values("fields"));
  const repairStyle = styleDiff(arms.repair.probe.inputs[1]?.style, arms.chrome.probe.inputs[1]?.style);
  const fieldsStyle = styleDiff(arms.fields.probe.inputs[1]?.style, arms.chrome.probe.inputs[1]?.style);
  observations.widths[String(width)].style = {
    repairVsChrome: repairStyle,
    fieldsVsChrome: fieldsStyle,
    chromeFilled: arms.chrome.probe.inputs[1],
    repairFilled: arms.repair.probe.inputs[1],
    fieldsFilled: arms.fields.probe.inputs[1],
    draw: { text: arms.draw.probe.text, unresolved: arms.draw.unresolved },
  };
}

const columns = [
  ["Chrome", "chrome"],
  ["drawModel", "draw"],
  ["fields", "fields"],
  ["repair", "repair"],
  ["repair−chrome", "diff-repair"],
];
const negatives = [
  ["empty", "empty"],
  ["value Bea", "changed"],
  ["disabled", "disabled"],
  ["runtime focus", "focus"],
  ["focus−repair", "diff-focus"],
];

await size(2100, 760);
for (const [width] of widths) {
  await open(`${origin}/harness.html`);
  const plate = await evaluate(`(async () => {
    const width = ${width};
    const crop = ${JSON.stringify(crop)};
    const delta = ${channelDelta};
    const columns = ${JSON.stringify(columns)};
    const negatives = ${JSON.stringify(negatives)};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/evidence/raw/")} + width + "-" + name + ".png";
    });
    const canvas = document.createElement("canvas");
    const label = 150;
    canvas.width = label + columns.length * (crop.w + 8);
    canvas.height = 36 + 2 * (crop.h + 28);
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "#1a1a1a";
    ctx.font = "16px sans-serif";
    ctx.fillText("control.edit " + width + "  channel delta " + delta + "  crop " + crop.w + "x" + crop.h, 8, 22);
    const images = {};
    for (const name of ["chrome", "draw", "fields", "repair", "empty", "changed", "disabled", "focus"]) images[name] = await load(name);
    const diff = (left, right) => {
      const a = document.createElement("canvas");
      a.width = crop.w; a.height = crop.h;
      const actx = a.getContext("2d");
      actx.drawImage(images[left], 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
      const b = document.createElement("canvas");
      b.width = crop.w; b.height = crop.h;
      b.getContext("2d").drawImage(images[right], 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
      const pa = actx.getImageData(0, 0, crop.w, crop.h);
      const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
      const out = actx.createImageData(crop.w, crop.h);
      for (let i = 0; i < pa.data.length; i += 4) {
        const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
        out.data[i] = d > delta ? 220 : 245;
        out.data[i + 1] = d > delta ? 40 : 245;
        out.data[i + 2] = d > delta ? 40 : 245;
        out.data[i + 3] = 255;
      }
      actx.putImageData(out, 0, 0);
      return a;
    };
    const paintRow = (y, cells) => {
      cells.forEach((cell, index) => {
        const x = label + index * (crop.w + 8);
        ctx.fillStyle = "#1a1a1a";
        ctx.font = "12px sans-serif";
        ctx.fillText(cell[0], x, y + 12);
        if (cell[1] === "diff-repair") ctx.drawImage(diff("repair", "chrome"), x, y + 16);
        else if (cell[1] === "diff-focus") ctx.drawImage(diff("focus", "repair"), x, y + 16);
        else ctx.drawImage(images[cell[1]], 0, 0, crop.w, crop.h, x, y + 16, crop.w, crop.h);
      });
    };
    paintRow(36, columns);
    paintRow(36 + crop.h + 28, negatives);
    return canvas.toDataURL("image/png").split(",")[1];
  })()`);
  writeFileSync(join(here, "evidence", `plate-crop-${width}.png`), Buffer.from(plate, "base64"));
  console.log("plate", width);
}

const nodeVersion = process.version;
const results = {
  fixture: "control.edit",
  vm,
  chrome: version.Browser,
  node: nodeVersion,
  protocol: version["Protocol-Version"] || null,
  userAgent: version["User-Agent"] || null,
  capturedAt: new Date().toISOString(),
  channelDelta,
  crop,
  viewports: widths,
  componentId,
  hashes: {
    model: sha256(modelText),
    fields: sha256(readFileSync(join(here, "fields.mjs"))),
    box: sha256(readFileSync(join(here, "box.mjs"))),
    bundle: sha256(readFileSync(join(here, "bundle.js"))),
    references: Object.fromEntries(Object.entries(references).map(([key, html]) => [key, sha256(html)])),
  },
  planReads: plan.reads,
  distinction: {
    unsupportedModel: ["focus", "selection", "caret", "composition", "ime"],
    fixtureUnsupportedProps: plan.nodes.map((node) => ({ id: node.id, unsupported: node.unsupported, dropped: node.dropped })),
    runtimeFocus: "focus() after paint. The plan is not edited. IME and composition are not implemented.",
    uaDefaults: "A real input keeps the user-agent border, padding, font, and background. Those are not plan fields. The authored box is applied from the model style channel by box.mjs, separately from fields.mjs.",
    oracleMarkupCopied: false,
  },
  metrics,
  checks,
  observations,
};
writeFileSync(join(here, "evidence/results.json"), JSON.stringify(results, null, 2));
const failed = checks.filter((item) => !item.ok);
console.log(JSON.stringify({ chrome: version.Browser, node: nodeVersion, failed, crop390: metrics["390"]?.crop, whole390: metrics["390"]?.whole, crop1440: metrics["1440"]?.crop }, null, 2));
browser.kill();
server.close();
if (failed.length) process.exit(1);
