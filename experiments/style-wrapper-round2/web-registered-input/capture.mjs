// Chrome paired capture for the registered control.edit path.
// Reference pages are independent HTML. The drawer never reads them.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { authoredBoxes } from "./box.mjs";
import { extraModels } from "./cases.mjs";
import { buildPlan, edit } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "../../..");
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
const vm = process.env.CAPTURE_VM || "";
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const modelText = readFileSync(join(here, "model/control-edit.json"), "utf8");
const model = JSON.parse(modelText);
const component = model.components.find((item) => item.id === model.screens[0].component);
const componentId = component.id;
const plan = buildPlan(model, componentId);
const boxes = authoredBoxes(model, componentId);
const supported = plan.nodes.filter((node) => node.supported);
const empty = supported.find((node) => node.valueFrom === "defaultValue" && node.fields.value === "");
const filled = supported.find((node) => node.valueFrom === "defaultValue" && node.fields.value !== "");
if (supported.length !== 2 || !empty || !filled) throw Error("frozen text inputs did not lower");
if (boxes.length !== 2) throw Error("expected a box for each frozen input");
const boxSignature = JSON.stringify(boxes[0].style);
if (!boxes.every((box) => JSON.stringify(box.style) === boxSignature)) throw Error("frozen input boxes differ");

const valuePlan = edit(plan, filled.id, "value", "Bea");
const hintPlan = edit(plan, empty.id, "hint", "Hint");
const disabledPlan = edit(plan, filled.id, "enabled", false);
const inputCss = "input {\n" + Object.entries(boxes[0].style).map(([key, value]) => `  ${key}: ${value};`).join("\n") + "\n}";

function sha256(text) {
  return createHash("sha256").update(text).digest("hex");
}

function escapeAttr(value) {
  return String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
}

function inputHtml(node, withResidual) {
  const attrs = ['type="text"'];
  if (Object.hasOwn(node.fields, "value")) attrs.push(`value="${escapeAttr(node.fields.value)}"`);
  if (Object.hasOwn(node.fields, "hint")) attrs.push(`placeholder="${escapeAttr(node.fields.hint)}"`);
  if (node.fields.enabled === false) attrs.push("disabled");
  if (withResidual) {
    for (const [key, value] of Object.entries(node.source?.residual || {})) {
      if (key === "defaultValue" || typeof value !== "string") continue;
      if (!/^[A-Za-z][A-Za-z0-9:-]*$/.test(key)) continue;
      attrs.push(`${key}="${escapeAttr(value)}"`);
    }
  }
  return `<input ${attrs.join(" ")}>`;
}

function page(nodes, withResidual) {
  const body = nodes.filter((node) => node.supported).map((node) => inputHtml(node, withResidual)).join("");
  return `<!doctype html>
<meta charset="utf-8">
<style>
  * { box-sizing: border-box }
  html, body { margin: 0; background: #fff }
  body { font: 16px system-ui, sans-serif }
${inputCss}
</style>
<section>${body}</section>
`;
}

const references = {
  chrome: page(plan.nodes, true),
  value: page(valuePlan.nodes, true),
  hint: page(hintPlan.nodes, true),
  disabled: page(disabledPlan.nodes, true),
};

function compact(item) {
  return {
    componentId: item.componentId,
    rootId: item.rootId,
    table: item.table,
    nodes: item.nodes.map((node) => ({
      id: node.id,
      componentId: node.componentId,
      path: node.path,
      location: node.location,
      typeSource: node.typeSource,
      valueFrom: node.valueFrom,
      supported: node.supported,
      operation: node.operation,
      meaning: node.meaning,
      fields: node.fields,
      residual: node.source?.residual || {},
      loss: node.loss,
      diagnostics: (node.diagnostics || []).map((entry) => ({
        code: entry.code,
        field: entry.field || null,
        key: entry.key || null,
        detail: entry.detail || null,
        location: entry.location || null,
      })),
    })),
  };
}

const extras = extraModels(model);
const classification = {
  frozen: compact(plan),
  emptyDefault: compact(buildPlan(extras.emptyDefault, "src/sample.tsx#Empty")),
  absentValue: compact(buildPlan(extras.absentValue, "src/sample.tsx#Absent")),
  runtimeValue: compact(buildPlan(extras.runtimeValue, "src/sample.tsx#Runtime")),
  controlledEmpty: compact(buildPlan(extras.controlledEmpty, "src/sample.tsx#Controlled")),
  checkbox: compact(buildPlan(extras.checkbox, "src/sample.tsx#Check")),
  password: compact(buildPlan(extras.password, "src/sample.tsx#Secret")),
  email: compact(buildPlan(extras.email, "src/sample.tsx#Mail")),
  runtimeType: compact(buildPlan(extras.runtimeType, "src/sample.tsx#Type")),
  explicitText: compact(buildPlan(extras.explicitText, "src/sample.tsx#Text")),
  badDisabled: compact(buildPlan(extras.badDisabled, "src/sample.tsx#Bad")),
  twinEdit: compact(buildPlan(extras.twin, componentId)),
  twinOther: compact(buildPlan(extras.twin, "src/other.tsx#Twin")),
};

const rawDir = join(here, "evidence/raw");
mkdirSync(rawDir, { recursive: true });
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".png": "image/png" };
let server;
let browser;
const observations = { widths: {} };

try {
  server = createServer((req, res) => {
    const url = new URL(req.url, "http://127.0.0.1");
    if (url.pathname.includes("..")) { res.writeHead(400); return res.end("bad path"); }
    if (url.pathname === "/harness.html") {
      res.setHeader("content-type", "text/html; charset=utf-8");
      return res.end(`<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}iframe{border:0;display:block}</style><iframe id=card></iframe><script src=/bundle.js></script><script type=module>import * as Drawer from "/drawer.mjs"; import * as Box from "/box.mjs"; window.Drawer = Drawer; window.Box = Box;</script>`);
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
  const profile = join(tmpdir(), `web-registered-input-${process.pid}`);
  mkdirSync(profile, { recursive: true });
  let debugLog = "";
  browser = spawn(chromePath, [
    "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
    "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
    `--user-data-dir=${profile}`, "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
  const wsUrl = await new Promise((resolve, reject) => {
    let settled = false;
    const finish = (fn, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      fn(value);
    };
    const timer = setTimeout(() => finish(reject, Error("chrome debugging port did not open\n" + debugLog)), 20000);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (match) finish(resolve, match[0]);
    });
    browser.on("exit", (code) => finish(reject, Error("chrome exited " + code + "\n" + debugLog)));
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
          placeholder: el.getAttribute("placeholder"),
          disabled: el.disabled,
          disabledSet: el.hasAttribute("disabled"),
          attrValue: el.getAttribute("value"),
          aria: el.getAttribute("aria-label"),
          focused: doc.activeElement === el,
          rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
          style: paint,
        };
      });
      return {
        text: (doc.body.innerText || "").replace(/\\s+/g, " ").trim(),
        forms: doc.querySelectorAll("form").length,
        active: doc.activeElement ? doc.activeElement.tagName : null,
        inputs,
      };
    };
    return read;
  })()`;

  function cardExpression(width, height, planValue, boxValue) {
    return `(async () => {
      if (!window.Drawer || !window.Box) throw Error("drawer modules did not load");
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
      const planValue = ${JSON.stringify(planValue)};
      const boxValue = ${JSON.stringify(boxValue)};
      const root = ${JSON.stringify(component.root)};
      const applied = planValue ? window.Drawer.applyCard(doc, root, planValue) : null;
      const boxed = boxValue ? window.Box.applyBoxes(doc, ${JSON.stringify(plan.rootId)}, boxValue) : null;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))));
      return { unresolved: drawn.unresolved, applied, boxed, probe: read(doc) };
    })()`;
  }

  await size(390, 844);
  await open(`${origin}/harness.html`);
  const scopeProbe = await evaluate(`(() => {
    if (!window.Drawer || !window.Box) throw Error("drawer modules did not load");
    const drawn = dui.drawModel(dui.readModel(${JSON.stringify(modelText)}), ${JSON.stringify(componentId)});
    const doc = new DOMParser().parseFromString(drawn.html, "text/html");
    const loose = doc.createElement("small");
    loose.textContent = "[input]";
    const decoy = doc.createElement("section");
    decoy.dataset.modelNode = "src/other.tsx#Twin@0";
    const mark = doc.createElement("small");
    mark.textContent = "[input]";
    decoy.append(mark);
    doc.body.insertBefore(decoy, doc.body.firstChild);
    doc.body.insertBefore(loose, doc.body.firstChild);
    const applied = window.Drawer.applyCard(doc, ${JSON.stringify(component.root)}, ${JSON.stringify(plan)});
    const boxed = window.Box.applyBoxes(doc, ${JSON.stringify(plan.rootId)}, ${JSON.stringify(boxes)});
    return {
      applied, boxed,
      loose: loose.textContent,
      decoyTag: decoy.firstElementChild.tagName,
      decoyText: decoy.firstElementChild.textContent,
      inputs: [...doc.querySelectorAll("input")].map((el) => ({
        id: el.dataset.modelNode || null,
        type: el.type,
        value: el.value,
        placeholder: el.getAttribute("placeholder"),
        disabled: el.disabled,
        aria: el.getAttribute("aria-label"),
      })),
    };
  })()`);
  console.log("scope", scopeProbe.loose, scopeProbe.decoyTag, scopeProbe.inputs.map((item) => item.value).join("|"));

  const arms = ["chrome", "chrome-repeat", "card", "lowered", "registered", "registered-repeat", "value", "chrome-value", "hint", "chrome-hint", "disabled", "chrome-disabled"];
  for (const [width, height] of widths) {
    await size(width, height);
    const slot = observations.widths[String(width)] = { arms: {} };
    async function reference(file, name) {
      await open(`${origin}/${name}.html`);
      const probe = await evaluate(`(${probeSource})(document)`);
      await png(`${width}-${file}.png`);
      slot.arms[file] = { probe };
      console.log("captured", width, file, probe.inputs.map((item) => item.value).join("|"));
    }
    await reference("chrome", "chrome");
    await reference("chrome-repeat", "chrome");
    await reference("chrome-value", "value");
    await reference("chrome-hint", "hint");
    await reference("chrome-disabled", "disabled");

    async function card(name, planValue, boxValue) {
      await open(`${origin}/harness.html`);
      const record = await evaluate(cardExpression(width, height, planValue, boxValue));
      await png(`${width}-${name}.png`);
      slot.arms[name] = record;
      console.log("captured", width, name, record.probe?.text, record.probe?.inputs?.map((item) => item.value).join("|"));
    }
    await card("card", null, null);
    await card("lowered", plan, null);
    await card("registered", plan, boxes);
    await card("registered-repeat", plan, boxes);
    await card("value", valuePlan, boxes);
    await card("hint", hintPlan, boxes);
    await card("disabled", disabledPlan, boxes);
  }

  const metrics = await evaluate(`(async () => {
    const widths = ${JSON.stringify(widths.map(([width]) => width))};
    const arms = ${JSON.stringify(arms)};
    const pairs = ${JSON.stringify([
      ["chromeRepeat", "chrome", "chrome-repeat"],
      ["cardVsChrome", "card", "chrome"],
      ["loweredVsChrome", "lowered", "chrome"],
      ["registeredVsChrome", "registered", "chrome"],
      ["registeredRepeat", "registered", "registered-repeat"],
      ["valueVsRegistered", "value", "registered"],
      ["valueVsChromeValue", "value", "chrome-value"],
      ["hintVsRegistered", "hint", "registered"],
      ["hintVsChromeHint", "hint", "chrome-hint"],
      ["disabledVsRegistered", "disabled", "registered"],
      ["disabledVsChromeDisabled", "disabled", "chrome-disabled"],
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
    for (const width of widths) {
      const images = {};
      for (const arm of arms) images[arm] = pixels(await load(width + "-" + arm + ".png"));
      const pack = (limit) => Object.fromEntries(pairs.map(([name, a, b]) => [name, compare(images[a], images[b], limit)]));
      const count = (image) => ({ whole: nonblank(image, null), crop: nonblank(image, crop) });
      out[width] = {
        size: Object.fromEntries(arms.map((arm) => [arm, [images[arm].width, images[arm].height]])),
        nonblank: Object.fromEntries(arms.map((arm) => [arm, count(images[arm])])),
        whole: pack(null),
        crop: pack(crop),
      };
    }
    return out;
  })()`);

  function valuesOf(record) {
    return record.probe.inputs.map((item) => item.value);
  }
  function styleDiff(left, right) {
    const keys = new Set([...Object.keys(left || {}), ...Object.keys(right || {})]);
    const diff = {};
    for (const key of keys) if (left?.[key] !== right?.[key]) diff[key] = { registered: left?.[key] ?? null, chrome: right?.[key] ?? null };
    return diff;
  }

  const checks = [];
  function check(name, ok, detail) {
    checks.push({ name, ok: !!ok, detail: detail ?? null });
  }
  const aria = filled.source.residual["aria-label"];
  check("scope-loose", scopeProbe.loose === "[input]" && scopeProbe.decoyText === "[input]" && scopeProbe.decoyTag === "SMALL", scopeProbe);
  check("scope-ids", JSON.stringify(scopeProbe.inputs.map((item) => item.id)) === JSON.stringify(supported.map((node) => node.id)), scopeProbe.inputs);
  check("scope-values", JSON.stringify(scopeProbe.inputs.map((item) => item.value)) === JSON.stringify(supported.map((node) => node.fields.value)), scopeProbe.inputs);
  check("scope-aria", scopeProbe.inputs.every((item) => item.aria == null) && scopeProbe.applied?.count === 2 && scopeProbe.boxed?.applied === true, scopeProbe.applied);
  check("scope-previous", JSON.stringify(scopeProbe.applied?.replaced?.map((item) => item.previous)) === JSON.stringify(["[input]", "[input]"]), scopeProbe.applied?.replaced);

  for (const [width] of widths) {
    const slot = observations.widths[String(width)].arms;
    const want = supported.map((node) => node.fields.value);
    check(`card-${width}`, slot.card.probe.inputs.length === 0 && String(slot.card.probe.text).replace(/\s/g, "") === "[input][input]" && slot.card.unresolved.includes("input"), slot.card.probe.text);
    check(`registered-values-${width}`, JSON.stringify(valuesOf(slot.registered)) === JSON.stringify(want), valuesOf(slot.registered));
    check(`registered-aria-${width}`, slot.registered.probe.inputs.every((item) => item.aria == null && item.focused === false && item.placeholder == null), slot.registered.probe.inputs.map((item) => item.aria));
    check(`registered-active-${width}`, slot.registered.probe.active === "BODY" && slot.registered.probe.forms === 0, slot.registered.probe.active);
    check(`registered-type-${width}`, slot.registered.probe.inputs.every((item) => item.type === "text"), slot.registered.probe.inputs.map((item) => item.type));
    check(`chrome-aria-${width}`, slot.chrome.probe.inputs.every((item) => item.aria === aria) && JSON.stringify(valuesOf(slot.chrome)) === JSON.stringify(want), slot.chrome.probe.inputs.map((item) => item.aria));
    check(`chrome-active-${width}`, slot.chrome.probe.active !== "INPUT" && slot.chrome.probe.inputs.every((item) => item.focused === false), slot.chrome.probe.active);
    check(`value-dom-${width}`, JSON.stringify(valuesOf(slot.value)) === JSON.stringify(valuePlan.nodes.filter((node) => node.supported).map((node) => node.fields.value)) && slot.value.probe.inputs[1].placeholder == null, valuesOf(slot.value));
    check(`hint-dom-${width}`, slot.hint.probe.inputs[0].placeholder === "Hint" && slot.hint.probe.inputs[0].value === "" && slot.hint.probe.inputs[1].placeholder == null, slot.hint.probe.inputs.map((item) => item.placeholder));
    check(`disabled-dom-${width}`, slot.disabled.probe.inputs[1].disabled === true && slot.disabled.probe.inputs[0].disabled === false && slot.disabled.probe.inputs[1].value === filled.fields.value, slot.disabled.probe.inputs.map((item) => item.disabled));
    check(`lowered-dom-${width}`, JSON.stringify(valuesOf(slot.lowered)) === JSON.stringify(want) && slot.lowered.boxed == null, valuesOf(slot.lowered));
    const whole = metrics[width].whole;
    const region = metrics[width].crop;
    for (const [name, count] of [
      ["chromeRepeat", 0],
      ["registeredVsChrome", 0],
      ["registeredRepeat", 0],
      ["valueVsChromeValue", 0],
      ["hintVsChromeHint", 0],
      ["disabledVsChromeDisabled", 0],
    ]) {
      check(`${name}-whole-${width}`, whole[name].mismatch === count, whole[name].mismatch);
      check(`${name}-crop-${width}`, region[name].mismatch === count, region[name].mismatch);
    }
    for (const name of ["cardVsChrome", "loweredVsChrome", "valueVsRegistered", "hintVsRegistered", "disabledVsRegistered"]) {
      check(`${name}-crop-${width}`, region[name].mismatch > 30, region[name].mismatch);
    }
    check(`nonblank-chrome-${width}`, metrics[width].nonblank.chrome.whole > 20 && metrics[width].nonblank.registered.whole > 20, metrics[width].nonblank);
    slot.registered.styleVsChrome = styleDiff(slot.registered.probe.inputs[1]?.style, slot.chrome.probe.inputs[1]?.style);
    slot.lowered.styleVsChrome = styleDiff(slot.lowered.probe.inputs[1]?.style, slot.chrome.probe.inputs[1]?.style);
  }

  const columns = [
    ["Chrome", "chrome"],
    ["card", "card"],
    ["registered", "registered"],
    ["registered−chrome", "diff-registered"],
    ["lowered", "lowered"],
  ];
  const negatives = [
    ["value Bea", "value"],
    ["hint", "hint"],
    ["disabled", "disabled"],
    ["value−registered", "diff-value"],
    ["disabled−registered", "diff-disabled"],
  ];
  async function plate(width, height, mode) {
    await size(Math.max(width, 800), Math.max(height, 700));
    await open(`${origin}/harness.html`);
    const data = await evaluate(`(async () => {
      const width = ${width};
      const height = ${height};
      const mode = ${JSON.stringify(mode)};
      const crop = ${JSON.stringify(crop)};
      const delta = ${channelDelta};
      const columns = ${JSON.stringify(columns)};
      const negatives = ${JSON.stringify(negatives)};
      const metrics = ${JSON.stringify(metrics[width])};
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/evidence/raw/")} + width + "-" + name + ".png";
      });
      const images = {};
      for (const name of ["chrome", "card", "lowered", "registered", "value", "hint", "disabled"]) images[name] = await load(name);
      const frame = mode === "frame";
      const tileW = frame ? width : crop.w;
      const tileH = frame ? height : crop.h;
      const cells = frame ? [["Chrome", "chrome"], ["registered", "registered"], ["registered−chrome", "diff-registered"]] : null;
      const label = 150;
      const used = cells || columns;
      const canvas = document.createElement("canvas");
      canvas.width = label + used.length * (tileW + 8);
      canvas.height = 36 + (frame ? 1 : 2) * (tileH + 28);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a";
      ctx.font = "16px sans-serif";
      const whole = metrics.whole.registeredVsChrome.mismatch;
      const region = metrics.crop.registeredVsChrome.mismatch;
      ctx.fillText("control.edit " + width + " " + mode + "  mismatch " + whole + " whole / " + region + " crop  delta " + delta, 8, 22);
      const diff = (leftName, rightName) => {
        const left = images[leftName];
        const right = images[rightName];
        const a = document.createElement("canvas");
        a.width = tileW; a.height = tileH;
        const actx = a.getContext("2d");
        actx.drawImage(left, 0, 0, tileW, tileH, 0, 0, tileW, tileH);
        const b = document.createElement("canvas");
        b.width = tileW; b.height = tileH;
        b.getContext("2d").drawImage(right, 0, 0, tileW, tileH, 0, 0, tileW, tileH);
        const pa = actx.getImageData(0, 0, tileW, tileH);
        const pb = b.getContext("2d").getImageData(0, 0, tileW, tileH);
        const out = actx.createImageData(tileW, tileH);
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
      const paintRow = (y, row) => {
        row.forEach((cell, index) => {
          const x = label + index * (tileW + 8);
          ctx.fillStyle = "#1a1a1a";
          ctx.font = "12px sans-serif";
          ctx.fillText(cell[0], x, y + 12);
          if (cell[1] === "diff-registered") ctx.drawImage(diff("registered", "chrome"), x, y + 16);
          else if (cell[1] === "diff-value") ctx.drawImage(diff("value", "registered"), x, y + 16);
          else if (cell[1] === "diff-disabled") ctx.drawImage(diff("disabled", "registered"), x, y + 16);
          else ctx.drawImage(images[cell[1]], 0, 0, tileW, tileH, x, y + 16, tileW, tileH);
        });
      };
      paintRow(36, used);
      if (!frame) paintRow(36 + tileH + 28, negatives);
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const plateName = mode === "frame" ? `plate-frame-${width}.png` : `plate-crop-${width}.png`;
    writeFileSync(join(here, "evidence", plateName), Buffer.from(data, "base64"));
    console.log("plate", plateName);
  }
  for (const [width, height] of widths) {
    await plate(width, height, "crop");
    await plate(width, height, "frame");
  }

  function fileHash(path) {
    return sha256(readFileSync(path));
  }
  const results = {
    fixture: "control.edit",
    path: "registry input:text → control.edit → text-input",
    vm,
    chrome: version.Browser,
    node: process.version,
    protocol: version["Protocol-Version"] || null,
    userAgent: version["User-Agent"] || null,
    capturedAt: new Date().toISOString(),
    channelDelta,
    crop,
    viewports: widths,
    componentId,
    rootId: plan.rootId,
    table: plan.table,
    scope: {
      aria: "aria-label is a residual platform field. The independent page keeps it. The drawer does not copy residual fields, so the registered input's aria-label is absent.",
      focus: "Focus is not a control.edit field. This capture does not call focus(). The probed active element is the body.",
      ime: `${plan.table.loss}. IME, composition, caret, and selection are outside the frozen model and are not drawn.`,
      exercised: { focus: false, ime: false, ariaCopied: false },
    },
    edits: {
      value: { id: filled.id, field: "value", value: "Bea" },
      hint: { id: empty.id, field: "hint", value: "Hint" },
      enabled: { id: filled.id, field: "enabled", value: false },
    },
    hashes: {
      model: sha256(modelText),
      read: fileHash(join(here, "read.mjs")),
      drawer: fileHash(join(here, "drawer.mjs")),
      box: fileHash(join(here, "box.mjs")),
      cases: fileHash(join(here, "cases.mjs")),
      capture: fileHash(join(here, "capture.mjs")),
      test: fileHash(join(here, "read.test.mjs")),
      registry: fileHash(join(repo, "experiments/platform-style-rules/registry.mjs")),
      table: fileHash(join(repo, "experiments/platform-style-rules/table.mjs")),
      meanings: fileHash(join(repo, "experiments/platform-style-rules/meanings.json")),
      web: fileHash(join(repo, "experiments/platform-style-rules/platforms/web.json")),
      bundle: fileHash(join(here, "bundle.js")),
      card: fileHash(join(repo, "apps/canvas/src/features/model/modelDocument.ts")),
      references: Object.fromEntries(Object.entries(references).map(([key, html]) => [key, sha256(html)])),
    },
    classification,
    scopeProbe,
    metrics,
    checks,
    observations,
  };
  writeFileSync(join(here, "evidence/results.json"), JSON.stringify(results, null, 2));
  const failed = checks.filter((item) => !item.ok);
  console.log(JSON.stringify({
    chrome: version.Browser,
    node: process.version,
    failed,
    crop390: metrics["390"]?.crop,
    whole390: metrics["390"]?.whole,
    crop1440: metrics["1440"]?.crop,
    whole1440: metrics["1440"]?.whole,
  }, null, 2));
  if (failed.length) process.exitCode = 1;
} catch (error) {
  writeFileSync(join(here, "evidence/blocker.json"), JSON.stringify({
    error: String(error && error.stack || error),
    chrome: chromePath,
    vm,
    at: new Date().toISOString(),
    classification,
  }, null, 2));
  console.error(error);
  process.exitCode = 1;
} finally {
  if (browser) browser.kill();
  if (server) server.close();
}
