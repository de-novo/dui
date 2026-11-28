// Chrome source versus used-length candidates. Loopback only.
// Does not create, fork, resume, or stop a VM. Refuses macOS.
// Fixture helpers come from ../fixture.mjs. Used lengths come from ../read.mjs.
// The oracle bytes are the copied frozen stylesheet, not a candidate page.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { draw } from "../fixture-page.mjs";
import { completedReplayLabels, loadSource, readLengths, swapWidthBases } from "../fixture.mjs";
import { usedLength } from "../read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const frozenDir = join(here, "frozen");
const evidence = process.env.DUI_CAPTURE_OUT || join(here, "out");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const channelDelta = 20;
const nonblankMin = 20;

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function pngSize(bytes) {
  if (bytes.length < 24 || bytes.toString("ascii", 1, 4) !== "PNG") return null;
  return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20) };
}
function replaceOnce(text, from, to) {
  const parts = text.split(from);
  if (parts.length !== 2) throw Error(`expected one occurrence of ${JSON.stringify(from)}, found ${parts.length - 1}`);
  return parts.join(to);
}
function without(context, key) {
  const next = { ...context };
  delete next[key];
  return next;
}
function linkedPage(href) {
  const html = `<!doctype html>
<meta charset="utf-8">
<title>length bases</title>
<link rel="stylesheet" href="${href}">
<div class="parent" data-role="parent">
<div class="em-width" data-case="em-width"></div>
<div class="em-font" data-case="em-font">Ag</div>
<div class="pct" data-case="pct"></div>
<div class="rem" data-case="rem"></div>
</div>
`;
  if (html.includes("<style") || html.includes("{")) throw Error("css-only oracle shell contains a style rule");
  return html;
}
function withOldReferences(plan, labels) {
  const next = structuredClone(plan);
  for (const row of next.cases) {
    const label = labels.fields.find((item) => item.id === row.id && item.property === row.property);
    if (!label) throw Error(`old wrapper has no ${row.id} ${row.property}`);
    row.fields = { value: label.value, unit: label.unit, reference: label.reference };
  }
  return next;
}

const uname = execFileSync("uname", ["-srm"], { encoding: "utf8" }).trim();
if (uname.startsWith("Darwin")) {
  console.error("refusing capture on Mac");
  process.exit(2);
}

const frozenCss = readFileSync(join(frozenDir, "lengths.css"), "utf8");
const frozenContext = JSON.parse(readFileSync(join(frozenDir, "context.json"), "utf8"));
const frozenHashes = JSON.parse(readFileSync(join(frozenDir, "hashes.json"), "utf8"));
const cssHash = sha(frozenCss);
const contextHash = sha(JSON.stringify(frozenContext));
if (frozenHashes.files["lengths.css"].sha256 !== cssHash) throw Error("frozen lengths.css hash drifted");
if (frozenHashes.files["context.json"].sha256 !== sha(readFileSync(join(frozenDir, "context.json")))) {
  throw Error("frozen context.json hash drifted");
}
const loaded = loadSource();
const frozenMatchesLoadSource = loaded.css === frozenCss && JSON.stringify(loaded.context) === JSON.stringify(frozenContext);
const oracleHtmlHash = sha(readFileSync(join(frozenDir, "oracle.html")));
const plan = readLengths(frozenCss, frozenContext);
if (plan.diagnostics.some((item) => item.code === "context-disagreement" || item.code === "ambiguous-basis")) {
  throw Error(JSON.stringify(plan.diagnostics));
}
const labels = completedReplayLabels(frozenCss);
const oldPlan = withOldReferences(plan, labels);
const swapped = swapWidthBases(plan);
const parentFont = { ...plan.context, parentFontPx: 18 };
const elementFont = { ...plan.context, childFontPx: 14 };
const lostElementContext = without(plan.context, "childFontPx");
const lostParentContext = without(plan.context, "parentFontPx");
const row = (rows, id) => rows.find((item) => item.id === id);

const basisUsed = draw(plan, plan.context, "used");
const oldUsed = draw(oldPlan, plan.context, "used");
const wrongUsed = draw(swapped, plan.context, "used");
const parentBasis = draw(plan, parentFont, "used");
const elementBasis = draw(plan, elementFont, "used");
const elementOld = draw(oldPlan, elementFont, "used");
const lostElement = draw(plan, lostElementContext, "used");
const lostParent = draw(plan, lostParentContext, "used");
const sourceHtml = linkedPage("/lengths.css");
const parentSourceHtml = linkedPage("/control-parent.css");
const elementSourceHtml = linkedPage("/control-element.css");
const parentCss = replaceOnce(frozenCss, ".parent {\n  width: 200px;\n  font-size: 16px;\n", ".parent {\n  width: 200px;\n  font-size: 18px;\n");
const elementCss = replaceOnce(frozenCss, ".em-width {\n  font-size: 10px;\n", ".em-width {\n  font-size: 14px;\n");
if (sha(frozenCss) !== cssHash) throw Error("building controls rewrote the frozen stylesheet");
if (parentCss === frozenCss || elementCss === frozenCss) throw Error("control stylesheet is not distinct");

const em = row(plan.cases, "em-width").fields;
const font = row(plan.cases, "em-font").fields;
const pct = row(plan.cases, "pct").fields;
const rem = row(plan.cases, "rem").fields;
const oldEm = row(oldPlan.cases, "em-width").fields;
const oldFont = row(oldPlan.cases, "em-font").fields;
if (usedLength(em, plan.context, "width") !== 20) throw Error("basis em width");
if (usedLength(font, plan.context, "font-size") !== 32) throw Error("basis em font");
if (usedLength(pct, plan.context, "width") !== 100) throw Error("basis percent");
if (usedLength(rem, plan.context, "width") !== 40) throw Error("basis rem");
if (oldEm.reference !== "containing" || usedLength(oldEm, plan.context, "width") !== 4) throw Error("old used width");
if (usedLength(oldFont, plan.context, "font-size") !== null) throw Error("old containing font-size must stay unresolved");
if (usedLength(row(swapped.cases, "em-width").fields, plan.context, "width") !== 4) throw Error("swap em");
if (usedLength(row(swapped.cases, "pct").fields, plan.context, "width") !== 500) throw Error("swap pct");
if (row(swapped.cases, "em-width").fields.unit !== "em" || row(swapped.cases, "pct").fields.unit !== "%") throw Error("swap changed the unit");
if (usedLength(em, {}, "width") !== null || usedLength(font, {}, "font-size") !== null) throw Error("empty context resolved a length");
if (usedLength(em, lostElementContext, "width") !== null) throw Error("lost element font still resolved");
if (usedLength(font, lostElementContext, "font-size") !== 32) throw Error("lost element font moved the parent-font row");
if (usedLength(font, lostParentContext, "font-size") !== null) throw Error("lost parent font still resolved");
if (usedLength(em, lostParentContext, "width") !== 20) throw Error("lost parent font moved the element-font row");
if (usedLength(font, parentFont, "font-size") !== 36 || usedLength(em, parentFont, "width") !== 20) throw Error("parent font control");
if (usedLength(em, elementFont, "width") !== 28 || usedLength(font, elementFont, "font-size") !== 32) throw Error("element font control");
if (usedLength(oldEm, elementFont, "width") !== 4) throw Error("old used width followed the element font");
for (const page of [basisUsed, oldUsed, wrongUsed, parentBasis, elementBasis, elementOld, lostElement, lostParent]) {
  if (page.html.includes("href=") || page.html.includes(frozenCss)) throw Error("candidate page absorbed the oracle stylesheet");
}
if (sourceHtml.includes(frozenCss) || basisUsed.html.includes("<link")) throw Error("oracle and candidate are not distinct");
if (!wrongUsed.html.includes("width: 4px") || !wrongUsed.html.includes("width: 500px")) throw Error("wrong-basis page");
if (!basisUsed.html.includes("width: 20px") || !basisUsed.html.includes("font-size: 32px")) throw Error("basis page");
if (oldUsed.html.includes("font-size: 32px") || !oldUsed.html.includes("width: 4px")) throw Error("old page");
if (lostElement.html.includes("width: 20px") || !lostElement.html.includes("font-size: 32px")) throw Error("lost element page");
if (lostParent.html.includes("font-size: 32px") || !lostParent.html.includes("width: 20px")) throw Error("lost parent page");

const pages = {
  "/lengths.css": frozenCss,
  "/control-parent.css": parentCss,
  "/control-element.css": elementCss,
  "/source.html": sourceHtml,
  "/control-parent.html": parentSourceHtml,
  "/control-element.html": elementSourceHtml,
  "/arm/basis-used": basisUsed.html,
  "/arm/old-used": oldUsed.html,
  "/arm/wrong-used": wrongUsed.html,
  "/arm/parent-font-basis": parentBasis.html,
  "/arm/element-font-basis": elementBasis.html,
  "/arm/element-font-old": elementOld.html,
  "/arm/lost-element": lostElement.html,
  "/arm/lost-parent": lostParent.html,
  "/blank.html": "<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>",
};
const cssPaths = new Set(["/lengths.css", "/control-parent.css", "/control-element.css"]);

mkdirSync(raw, { recursive: true });
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const host = req.socket.remoteAddress || "";
  if (host !== "127.0.0.1" && host !== "::1" && host !== "::ffff:127.0.0.1") {
    res.writeHead(403);
    res.end("loopback only");
    return;
  }
  if (pages[url.pathname]) {
    res.setHeader("content-type", cssPaths.has(url.pathname) ? "text/css; charset=utf-8" : "text/html; charset=utf-8");
    res.end(pages[url.pathname]);
    return;
  }
  if (url.pathname.startsWith("/raw/")) {
    const name = url.pathname.slice("/raw/".length);
    if (!/^[0-9]+-[a-z0-9-]+\.png$/.test(name)) {
      res.writeHead(404);
      res.end("missing");
      return;
    }
    res.setHeader("content-type", "image/png");
    res.end(readFileSync(join(raw, name)));
    return;
  }
  res.writeHead(404);
  res.end("missing");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `wlb-native-ref-${process.pid}`);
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
  const path = join(raw, name);
  writeFileSync(path, bytes);
  hashes[name] = { sha256: sha(bytes), size: pngSize(bytes), bytes: bytes.length };
  return bytes;
}

const observations = {};
let chromeVersion = null;
try {
  const wsUrl = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("chrome debugging port did not open\n" + debugLog)), 20000);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
  });
  const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
  chromeVersion = version.Browser;
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(Error("devtools socket"));
  });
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
    await evaluate("new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
  }
  async function png(name) {
    const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true }, sessionId);
    writePng(name, data);
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }
  const measure = `(() => {
    const sheet = [...document.styleSheets].map((item) => item.href || "inline").filter(Boolean);
    const nodes = [...document.querySelectorAll("[data-case], [data-role=parent]")].map((el) => {
      const rect = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      return {
        id: el.dataset.case || el.dataset.role,
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        computed: { width: style.width, height: style.height, fontSize: style.fontSize },
      };
    });
    return { nodes, sheets: sheet, viewport: { innerWidth: window.innerWidth, innerHeight: window.innerHeight } };
  })()`;

  const shots = [];
  const referenceFrozen = {};
  const arms = [
    ["source", "/source.html"],
    ["source-repeat", "/source.html"],
    ["old-used", "/arm/old-used"],
    ["old-used-repeat", "/arm/old-used"],
    ["basis-used", "/arm/basis-used"],
    ["basis-used-repeat", "/arm/basis-used"],
    ["wrong-used", "/arm/wrong-used"],
    ["wrong-used-repeat", "/arm/wrong-used"],
    ["parent-font-source", "/control-parent.html"],
    ["parent-font-basis", "/arm/parent-font-basis"],
    ["element-font-source", "/control-element.html"],
    ["element-font-basis", "/arm/element-font-basis"],
    ["element-font-old", "/arm/element-font-old"],
    ["lost-element", "/arm/lost-element"],
    ["lost-parent", "/arm/lost-parent"],
  ];
  for (const [width, height] of widths) {
    await size(width, height);
    const slot = observations[String(width)] = {};
    for (const [arm, url] of arms) {
      await open(origin + url);
      const reading = await evaluate(measure);
      const file = `${width}-${arm}.png`;
      await png(file);
      slot[arm] = { file, reading };
      shots.push({ width, arm, file });
      if (arm === "source") referenceFrozen[width] = sha(readFileSync(join(raw, file)));
      console.log("captured", file, reading.viewport.innerWidth);
    }
  }

  const referenceReread = {};
  for (const width of [390, 1440]) referenceReread[width] = sha(readFileSync(join(raw, `${width}-source.png`)));
  const cssHashAfterCandidates = sha(readFileSync(join(frozenDir, "lengths.css")));

  const metrics = await evaluate(`(async () => {
    const shots = ${JSON.stringify(shots.map((shot) => shot.file))};
    const delta = ${channelDelta};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/raw/")} + name;
    });
    const pixels = (image) => {
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      return ctx.getImageData(0, 0, canvas.width, canvas.height);
    };
    const nonblankOf = (image) => {
      let n = 0;
      for (let i = 0; i < image.data.length; i += 4) {
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const compare = (a, b) => {
      const w = Math.min(a.width, b.width);
      const h = Math.min(a.height, b.height);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4;
        const j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h, sameSize: a.width === b.width && a.height === b.height };
    };
    const cache = new Map();
    async function image(name) {
      if (!cache.has(name)) cache.set(name, pixels(await load(name)));
      return cache.get(name);
    }
    const nonblank = {};
    for (const name of shots) nonblank[name] = nonblankOf(await image(name));
    const pairs = [
      ["source-repeat", "source"],
      ["old-used", "source"],
      ["old-used-repeat", "old-used"],
      ["basis-used", "source"],
      ["basis-used-repeat", "basis-used"],
      ["wrong-used", "source"],
      ["wrong-used-repeat", "wrong-used"],
      ["wrong-used", "basis-used"],
      ["parent-font-source", "source"],
      ["parent-font-basis", "parent-font-source"],
      ["element-font-source", "source"],
      ["element-font-basis", "element-font-source"],
      ["element-font-old", "element-font-source"],
      ["lost-element", "source"],
      ["lost-parent", "source"],
    ];
    const full = {};
    for (const width of [390, 1440]) {
      for (const [arm, base] of pairs) {
        const left = await image(width + "-" + base + ".png");
        const right = await image(width + "-" + arm + ".png");
        full[width + ":" + arm + ":vs:" + base] = compare(left, right);
      }
    }
    return { nonblank, full };
  })()`);

  const plates = {};
  for (const width of [390, 1440]) {
    await size(2200, 420);
    await open(`${origin}/blank.html`);
    const plate = await evaluate(`(async () => {
      const width = ${width};
      const crop = { w: 360, h: 220 };
      const names = ["source", "old-used", "basis-used", "wrong-used"];
      const canvas = document.createElement("canvas");
      canvas.width = 8 + names.length * (crop.w + 8);
      canvas.height = 36 + crop.h;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a";
      ctx.font = "16px sans-serif";
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/raw/")} + name;
      });
      for (let index = 0; index < names.length; index++) {
        const image = await load(width + "-" + names[index] + ".png");
        const x = 8 + index * (crop.w + 8);
        ctx.fillText(names[index], x, 22);
        ctx.drawImage(image, 0, 0, crop.w, crop.h, x, 36, crop.w, crop.h);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const name = `plate-${width}.png`;
    const bytes = Buffer.from(plate, "base64");
    writeFileSync(join(evidence, name), bytes);
    plates[name] = { sha256: sha(bytes), size: pngSize(bytes), bytes: bytes.length };
  }

  function nodeOf(reading, id) {
    return reading?.nodes?.find((item) => item.id === id) || null;
  }
  function near(actual, expected) {
    return typeof actual === "number" && Math.abs(actual - expected) <= 0.5;
  }
  function measured(reading) {
    const out = {};
    for (const id of ["parent", "em-width", "em-font", "pct", "rem"]) {
      const found = nodeOf(reading, id);
      out[id] = found ? { width: found.rect.width, height: found.rect.height, fontSize: found.computed.fontSize, computedWidth: found.computed.width } : null;
    }
    return out;
  }
  const neutral = {};
  const gates = [];
  function gate(name, ok, detail) {
    gates.push({ name, ok: Boolean(ok), detail });
  }
  const zeroPairs = ["source-repeat:vs:source", "basis-used:vs:source", "basis-used-repeat:vs:basis-used", "old-used-repeat:vs:old-used", "wrong-used-repeat:vs:wrong-used", "parent-font-basis:vs:parent-font-source", "element-font-basis:vs:element-font-source"];
  const lossPairs = ["old-used:vs:source", "wrong-used:vs:source", "wrong-used:vs:basis-used", "parent-font-source:vs:source", "element-font-source:vs:source", "element-font-old:vs:element-font-source", "lost-element:vs:source", "lost-parent:vs:source"];
  for (const [width] of widths) {
    const slot = observations[String(width)];
    const source = slot.source.reading;
    neutral[width] = measured(source);
    gate(`source ${width} innerWidth`, source.viewport.innerWidth === width, source.viewport.innerWidth);
    gate(`source ${width} css only`, source.sheets.length === 1 && source.sheets[0].endsWith("/lengths.css"), source.sheets);
    gate(`basis ${width} inline`, slot["basis-used"].reading.sheets.length === 1 && slot["basis-used"].reading.sheets[0] === "inline", slot["basis-used"].reading.sheets);
    const expect = {
      "em-width": { width: 20, fontSize: "10px" },
      "em-font": { width: 80, fontSize: "32px" },
      pct: { width: 100, fontSize: "16px" },
      rem: { width: 40, fontSize: "10px" },
    };
    for (const arm of ["source", "source-repeat", "basis-used", "basis-used-repeat"]) {
      for (const [id, wanted] of Object.entries(expect)) {
        const found = nodeOf(slot[arm].reading, id);
        gate(`${arm} ${width} ${id}`, found && near(found.rect.width, wanted.width) && found.computed.fontSize === wanted.fontSize, found && found.computed);
      }
    }
    const oldWidth = nodeOf(slot["old-used"].reading, "em-width");
    gate(`old used width ${width}`, oldWidth && near(oldWidth.rect.width, 4) && !near(oldWidth.rect.width, 20), oldWidth && oldWidth.computed);
    const wrongEm = nodeOf(slot["wrong-used"].reading, "em-width");
    const wrongPct = nodeOf(slot["wrong-used"].reading, "pct");
    gate(`wrong em ${width}`, wrongEm && near(wrongEm.rect.width, 4), wrongEm && wrongEm.computed);
    gate(`wrong pct ${width}`, wrongPct && near(wrongPct.rect.width, 500), wrongPct && wrongPct.computed);
    const parentSource = slot["parent-font-source"].reading;
    const elementSource = slot["element-font-source"].reading;
    gate(`parent font moves em-font ${width}`, nodeOf(parentSource, "em-font")?.computed.fontSize === "36px" && near(nodeOf(parentSource, "em-width").rect.width, 20) && near(nodeOf(parentSource, "pct").rect.width, 100) && near(nodeOf(parentSource, "rem").rect.width, 40), measured(parentSource));
    gate(`element font moves em-width ${width}`, near(nodeOf(elementSource, "em-width").rect.width, 28) && nodeOf(elementSource, "em-font")?.computed.fontSize === "32px" && near(nodeOf(elementSource, "pct").rect.width, 100) && near(nodeOf(elementSource, "rem").rect.width, 40), measured(elementSource));
    gate(`old width ignores element font ${width}`, near(nodeOf(slot["element-font-old"].reading, "em-width").rect.width, 4), nodeOf(slot["element-font-old"].reading, "em-width")?.computed);
    const lostEm = nodeOf(slot["lost-element"].reading, "em-width");
    gate(`lost element font ${width}`, lostEm && !near(lostEm.rect.width, 20) && near(nodeOf(slot["lost-element"].reading, "em-font").rect.width, 80) && nodeOf(slot["lost-element"].reading, "em-font").computed.fontSize === "32px", measured(slot["lost-element"].reading));
    const lostFont = nodeOf(slot["lost-parent"].reading, "em-font");
    gate(`lost parent font ${width}`, lostFont && lostFont.computed.fontSize !== "32px" && near(nodeOf(slot["lost-parent"].reading, "em-width").rect.width, 20), measured(slot["lost-parent"].reading));
    gate(`reference hash fixed ${width}`, referenceFrozen[width] === referenceReread[width] && referenceReread[width] === hashes[`${width}-source.png`].sha256, { frozen: referenceFrozen[width], reread: referenceReread[width] });
    gate(`candidate swap changes ${width}`, hashes[`${width}-wrong-used.png`].sha256 !== hashes[`${width}-source.png`].sha256 && hashes[`${width}-wrong-used.png`].sha256 !== hashes[`${width}-basis-used.png`].sha256, [hashes[`${width}-wrong-used.png`].sha256, hashes[`${width}-basis-used.png`].sha256]);
    for (const key of zeroPairs) {
      const rowMetric = metrics.full[`${width}:${key}`];
      gate(`full delta=0 ${width} ${key}`, rowMetric && rowMetric.mismatch === 0 && rowMetric.sameSize, rowMetric);
    }
    for (const key of lossPairs) {
      const rowMetric = metrics.full[`${width}:${key}`];
      gate(`full delta>20 ${width} ${key}`, rowMetric && rowMetric.mismatch > channelDelta && rowMetric.sameSize, rowMetric);
    }
    for (const [arm] of arms) {
      const file = `${width}-${arm}.png`;
      const count = metrics.nonblank[file];
      const size = hashes[file].size;
      gate(`independent nonblank ${file}`, count > nonblankMin && size && size.w === width && size.h === (width === 390 ? 844 : 920), { count, size });
    }
  }
  gate("frozen css hash fixed", cssHashAfterCandidates === cssHash, cssHashAfterCandidates);
  gate("frozen copy matches loadSource", frozenMatchesLoadSource, frozenMatchesLoadSource);
  gate("oracle html is a different document", oracleHtmlHash !== cssHash && !sourceHtml.includes("<style"), oracleHtmlHash);
  const narrow = neutral[390]?.pct?.width;
  const wide = neutral[1440]?.pct?.width;
  gate("percent width ignores the viewport", near(narrow, 100) && near(wide, 100), [narrow, wide]);

  const report = {
    vm: process.env.CAPTURE_VM || "bx_8n7e9nby",
    chrome: chromeVersion,
    uname,
    node: process.version,
    channelDelta,
    nonblankMin,
    scope: "Frozen CSS oracle, old-wrapper used width, basis-aware used widths, and a plan-only reference swap. Not a general CSS implementation.",
    imports: {
      fixture: ["loadSource", "readLengths", "swapWidthBases", "completedReplayLabels"],
      semantics: ["usedLength"],
    },
    frozen: {
      matchesLoadSource: frozenMatchesLoadSource,
      hashes: frozenHashes.files,
      cssSha256: cssHash,
      contextSha256: contextHash,
      oracleHtmlSha256: oracleHtmlHash,
      cssSha256AfterCandidates: cssHashAfterCandidates,
    },
    modules: {
      "read.mjs": sha(readFileSync(join(here, "../read.mjs"))),
      "fixture.mjs": sha(readFileSync(join(here, "../fixture.mjs"))),
      "fixture-page.mjs": sha(readFileSync(join(here, "../fixture-page.mjs"))),
      "draw.mjs": sha(readFileSync(join(here, "../draw.mjs"))),
    },
    references: {
      basis: { "em-width": em, "em-font": font, pct, rem },
      old: { "em-width": oldEm, "em-font": oldFont },
      swapped: {
        "em-width": row(swapped.cases, "em-width").fields,
        pct: row(swapped.cases, "pct").fields,
      },
    },
    neutralUsed: neutral,
    fontControls: {
      parentFont: { from: 16, to: 18, source: { 390: measured(observations["390"]["parent-font-source"].reading), 1440: measured(observations["1440"]["parent-font-source"].reading) } },
      elementFont: { from: 10, to: 14, source: { 390: measured(observations["390"]["element-font-source"].reading), 1440: measured(observations["1440"]["element-font-source"].reading) }, oldUsedWidth: { 390: measured(observations["390"]["element-font-old"].reading)["em-width"], 1440: measured(observations["1440"]["element-font-old"].reading)["em-width"] } },
    },
    lostContext: {
      empty: {
        "em-width": usedLength(em, {}, "width"),
        "em-font": usedLength(font, {}, "font-size"),
        pct: usedLength(pct, {}, "width"),
        rem: usedLength(rem, {}, "width"),
      },
      missingElementFont: {
        "em-width": usedLength(em, lostElementContext, "width"),
        "em-font": usedLength(font, lostElementContext, "font-size"),
      },
      missingParentFont: {
        "em-width": usedLength(em, lostParentContext, "width"),
        "em-font": usedLength(font, lostParentContext, "font-size"),
      },
    },
    referenceHashStable: {
      390: referenceFrozen[390] === referenceReread[390],
      1440: referenceFrozen[1440] === referenceReread[1440],
      frozen: referenceFrozen,
      reread: referenceReread,
    },
    candidateSwap: {
      390: { reference: hashes["390-source.png"].sha256, basis: hashes["390-basis-used.png"].sha256, wrong: hashes["390-wrong-used.png"].sha256 },
      1440: { reference: hashes["1440-source.png"].sha256, basis: hashes["1440-basis-used.png"].sha256, wrong: hashes["1440-wrong-used.png"].sha256 },
    },
    nonblank: metrics.nonblank,
    fullFrameDeltaGt20: metrics.full,
    plates,
    hashes,
    gates,
  };
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  writeFileSync(join(evidence, "host.txt"), `${uname}\n${chromeVersion}\n${process.version}\n${report.vm}\n`);
  const failed = gates.filter((item) => !item.ok);
  console.log(JSON.stringify({ gates: gates.length, failed: failed.length, chrome: chromeVersion, cssSha256: cssHash }, null, 2));
  if (failed.length) {
    console.error(JSON.stringify(failed.map((item) => ({ name: item.name, detail: item.detail })), null, 2).slice(0, 8000));
    process.exitCode = 1;
  }
} catch (error) {
  writeFileSync(join(evidence, "results.json"), JSON.stringify({
    error: String(error && error.stack || error),
    chrome: chromeVersion,
    uname,
    frozenCssSha256: cssHash,
  }, null, 2));
  console.error(error);
  process.exitCode = 1;
} finally {
  browser.kill();
  server.close();
}
