// Chrome oracle versus a drawer that sees only the lowered plan.
// Loopback only. Refuses macOS. Does not start a VM.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { draw, drawWithheld } from "./fixture-page.mjs";
import { completedReplayLabels, loadSource, readLengths, swapWidthBases, withReference } from "./fixture.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function pngSize(bytes) {
  if (bytes.length < 24 || bytes.toString("ascii", 1, 4) !== "PNG") return null;
  return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20) };
}

const uname = execFileSync("uname", ["-srm"], { encoding: "utf8" }).trim();
if (uname.startsWith("Darwin")) {
  console.error("refusing capture on Mac");
  process.exit(2);
}

const source = loadSource();
const oracleHash = sha(source.oracle);
const plan = readLengths(source.css, source.context);
if (plan.diagnostics.some((item) => item.code === "context-disagreement" || item.code === "ambiguous-basis")) {
  throw Error(JSON.stringify(plan.diagnostics));
}
if (plan.page.marginPx !== 0 || plan.page.background !== "#ffffff" || plan.page.fontFamily !== "sans-serif") {
  throw Error("page paint " + JSON.stringify(plan.page));
}
const defect = completedReplayLabels(source.css);
const swapped = swapWidthBases(plan);
const losing = withReference(plan, "em-width", "parent-font");
const pages = {
  "/oracle.html": source.oracle,
  "/mixed.html": source.mixed,
  "/unknown.html": source.unknown,
  "/arm/applied": draw(plan, plan.context, "applied").html,
  "/arm/used": draw(plan, plan.context, "used").html,
  "/arm/counterfactual": draw(losing, plan.context, "used").html,
  "/arm/swap-used": draw(swapped, plan.context, "used").html,
  "/arm/swap-applied": draw(swapped, plan.context, "applied").html,
  "/arm/withheld": drawWithheld(plan, plan.context).html,
  "/blank.html": "<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>",
};

mkdirSync(raw, { recursive: true });
writeFileSync(join(evidence, "plan.json"), JSON.stringify({
  context: plan.context,
  page: plan.page,
  parent: plan.parent,
  cases: plan.cases,
  diagnostics: plan.diagnostics,
  defect,
  oracleSha256: oracleHash,
}, null, 2));

const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (pages[url.pathname]) {
    res.setHeader("content-type", "text/html; charset=utf-8");
    res.end(pages[url.pathname]);
    return;
  }
  if (url.pathname.startsWith("/raw/")) {
    const name = url.pathname.slice("/raw/".length);
    if (name.includes("..") || name.includes("/")) {
      res.writeHead(404);
      res.end("missing");
      return;
    }
    const bytes = readFileSync(join(raw, name));
    res.setHeader("content-type", "image/png");
    res.end(bytes);
    return;
  }
  res.writeHead(404);
  res.end("missing");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-length-bases-${process.pid}`);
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
  hashes[name] = { sha256: sha(bytes), size: pngSize(bytes), bytes: bytes.length };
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
    const nodes = [...document.querySelectorAll("[data-case], [data-role=parent]")].map((el) => {
      const rect = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      return {
        id: el.dataset.case || el.dataset.role,
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        computed: { width: style.width, height: style.height, fontSize: style.fontSize },
      };
    });
    return { nodes, viewport: { innerWidth: window.innerWidth, innerHeight: window.innerHeight } };
  })()`;

  const shots = [];
  for (const [width, height] of widths) {
    await size(width, height);
    const slot = observations[String(width)] = {};
    async function shoot(page, arm, url) {
      await open(origin + url);
      const reading = await evaluate(measure);
      const file = `${page}-${width}-${arm}.png`;
      await png(file);
      slot[`${page}:${arm}`] = { file, reading };
      shots.push({ page, width, arm, file });
      console.log("captured", file, reading.viewport.innerWidth);
    }
    await shoot("main", "reference", "/oracle.html");
    await shoot("main", "reference-repeat", "/oracle.html");
    await shoot("main", "applied", "/arm/applied");
    await shoot("main", "applied-repeat", "/arm/applied");
    await shoot("main", "used", "/arm/used");
    await shoot("main", "used-repeat", "/arm/used");
    await shoot("main", "counterfactual", "/arm/counterfactual");
    await shoot("main", "swap-used", "/arm/swap-used");
    await shoot("main", "swap-applied", "/arm/swap-applied");
    await shoot("mixed", "reference", "/mixed.html");
    await shoot("mixed", "reference-repeat", "/mixed.html");
    await shoot("mixed", "withheld", "/arm/withheld");
    await shoot("unknown", "reference", "/unknown.html");
    await shoot("unknown", "reference-repeat", "/unknown.html");
    await shoot("unknown", "withheld", "/arm/withheld");
  }

  const metrics = await evaluate(`(async () => {
    const shots = ${JSON.stringify(shots)};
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
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      return ctx.getImageData(0, 0, canvas.width, canvas.height);
    };
    const nonblank = (image) => {
      let n = 0;
      for (let i = 0; i < image.data.length; i += 4) {
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const compare = (a, b, limit) => {
      const w = Math.min(a.width, b.width, limit ? limit.w : Infinity);
      const h = Math.min(a.height, b.height, limit ? limit.h : Infinity);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4;
        const j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h };
    };
    const cache = new Map();
    async function image(name) {
      if (!cache.has(name)) cache.set(name, pixels(await load(name)));
      return cache.get(name);
    }
    const out = {};
    for (const shot of shots) {
      if (shot.arm === "reference") continue;
      const left = await image(shot.page + "-" + shot.width + "-reference.png");
      const right = await image(shot.file);
      const key = shot.page + ":" + shot.width + ":" + shot.arm;
      out[key] = {
        full: compare(left, right, null),
        crop: compare(left, right, crop),
        nonblank: { reference: nonblank(left), arm: nonblank(right) },
        size: [left.width, left.height],
      };
    }
    return out;
  })()`);

  const plates = {};
  for (const [width] of widths) {
    await size(2200, 420);
    await open(`${origin}/blank.html`);
    const plate = await evaluate(`(async () => {
      const width = ${width};
      const crop = ${JSON.stringify(crop)};
      const names = ["reference", "applied", "used", "counterfactual", "swap-used", "swap-applied"];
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
        const image = await load("main-" + width + "-" + names[index] + ".png");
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
  await size(800, 380);
  await open(`${origin}/blank.html`);
  const unknownPlate = await evaluate(`(async () => {
    const crop = ${JSON.stringify(crop)};
    const names = [["unknown-390-reference.png", "vw 390"], ["unknown-1440-reference.png", "vw 1440"], ["unknown-390-withheld.png", "withheld"]];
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
      const image = await load(names[index][0]);
      const x = 8 + index * (crop.w + 8);
      ctx.fillText(names[index][1], x, 22);
      ctx.drawImage(image, 0, 0, crop.w, crop.h, x, 36, crop.w, crop.h);
    }
    return canvas.toDataURL("image/png").split(",")[1];
  })()`);
  const unknownName = "plate-unknown.png";
  const unknownBytes = Buffer.from(unknownPlate, "base64");
  writeFileSync(join(evidence, unknownName), unknownBytes);
  plates[unknownName] = { sha256: sha(unknownBytes), size: pngSize(unknownBytes), bytes: unknownBytes.length };

  function node(reading, id) {
    return reading.nodes.find((item) => item.id === id) || null;
  }
  function near(actual, expected) {
    return typeof actual === "number" && Math.abs(actual - expected) <= 0.5;
  }
  function sameRect(a, b) {
    return a && b && ["x", "y", "width", "height"].every((key) => Math.abs(a.rect[key] - b.rect[key]) <= 0.5);
  }

  const rects = {};
  const gates = [];
  function gate(name, ok, detail) {
    gates.push({ name, ok: Boolean(ok), detail });
  }
  for (const [width] of widths) {
    const slot = observations[String(width)];
    const reference = slot["main:reference"].reading;
    const repeat = slot["main:reference-repeat"].reading;
    rects[width] = {
      reference: reference.nodes,
      applied: slot["main:applied"].reading.nodes,
      used: slot["main:used"].reading.nodes,
      counterfactual: slot["main:counterfactual"].reading.nodes,
      swapUsed: slot["main:swap-used"].reading.nodes,
      swapApplied: slot["main:swap-applied"].reading.nodes,
      mixed: slot["mixed:reference"].reading.nodes,
      unknown: slot["unknown:reference"].reading.nodes,
      viewport: reference.viewport,
    };
    gate(`main ${width} innerWidth`, reference.viewport.innerWidth === width, reference.viewport.innerWidth);
    const expect = {
      parent: { width: 200, fontSize: "16px" },
      "em-width": { width: 20, height: 24, fontSize: "10px" },
      "em-font": { width: 80, height: 32, fontSize: "32px" },
      pct: { width: 100, height: 24, fontSize: "16px" },
      rem: { width: 40, height: 24, fontSize: "10px" },
    };
    for (const arm of ["reference", "reference-repeat", "applied", "applied-repeat", "used", "used-repeat", "swap-applied"]) {
      const reading = slot[`main:${arm}`].reading;
      for (const [id, wanted] of Object.entries(expect)) {
        const found = node(reading, id);
        const ok = found && near(found.rect.width, wanted.width) && found.computed.fontSize === wanted.fontSize && (wanted.height == null || near(found.rect.height, wanted.height));
        gate(`main ${width} ${arm} ${id}`, ok, found);
      }
      gate(`main ${width} ${arm} matches reference rects`, reference.nodes.every((item) => sameRect(item, node(reading, item.id))), arm);
    }
    const counter = node(slot["main:counterfactual"].reading, "em-width");
    gate(`main ${width} counterfactual em width`, counter && near(counter.rect.width, 32) && counter.computed.fontSize === "10px" && counter.computed.width === "32px", counter);
    const swappedEm = node(slot["main:swap-used"].reading, "em-width");
    const swappedPct = node(slot["main:swap-used"].reading, "pct");
    gate(`main ${width} swap em`, swappedEm && swappedEm.computed.width === "4px", swappedEm);
    gate(`main ${width} swap pct`, swappedPct && swappedPct.computed.width === "500px", swappedPct);
    const mixedNode = node(slot["mixed:reference"].reading, "mixed");
    gate(`mixed ${width} used width`, mixedNode && mixedNode.computed.width === "110px" && mixedNode.computed.fontSize === "10px", mixedNode);
    gate(`mixed ${width} withheld has no case`, slot["mixed:withheld"].reading.nodes.every((item) => item.id === "parent"), slot["mixed:withheld"].reading.nodes);
    const vw = node(slot["unknown:reference"].reading, "vw");
    const vwWidth = width / 10;
    gate(`unknown ${width} vw`, vw && Math.abs(vw.rect.width - vwWidth) <= 0.5 && Math.abs(vw.rect.width - 20) > 1, vw);
    gate(`unknown ${width} withheld has no case`, slot["unknown:withheld"].reading.nodes.every((item) => item.id === "parent"), slot["unknown:withheld"].reading.nodes);
    const metric = (page, arm) => metrics[`${page}:${width}:${arm}`];
    for (const arm of ["reference-repeat", "applied", "applied-repeat", "used", "used-repeat", "swap-applied"]) {
      const row = metric("main", arm);
      gate(`main ${width} ${arm} full`, row.full.mismatch === 0, row.full);
      gate(`main ${width} ${arm} crop`, row.crop.mismatch === 0, row.crop);
    }
    for (const arm of ["counterfactual", "swap-used"]) {
      const row = metric("main", arm);
      gate(`main ${width} ${arm} full loses`, row.full.mismatch > negativeMin, row.full);
      gate(`main ${width} ${arm} crop loses`, row.crop.mismatch > negativeMin, row.crop);
    }
    for (const page of ["mixed", "unknown"]) {
      const repeat = metric(page, "reference-repeat");
      const held = metric(page, "withheld");
      gate(`${page} ${width} repeat full`, repeat.full.mismatch === 0, repeat.full);
      gate(`${page} ${width} withheld loses`, held.crop.mismatch > negativeMin, held.crop);
    }
    const refBlank = metric("main", "applied").nonblank.reference;
    const usedBlank = metric("main", "used").nonblank.arm;
    gate(`main ${width} nonblank`, refBlank > nonblankMin && usedBlank > nonblankMin && metric("main", "reference-repeat").nonblank.arm > nonblankMin, { refBlank, usedBlank });
    gate(`main ${width} repeat reading`, sameRect(node(reference, "em-width"), node(repeat, "em-width")), true);
  }
  const narrowVw = node(observations["390"]["unknown:reference"].reading, "vw");
  const wideVw = node(observations["1440"]["unknown:reference"].reading, "vw");
  gate("vw changes with the viewport", narrowVw && wideVw && Math.abs(narrowVw.rect.width - wideVw.rect.width) > 1, [narrowVw, wideVw]);
  const narrowPct = node(observations["390"]["main:reference"].reading, "pct");
  const widePct = node(observations["1440"]["main:reference"].reading, "pct");
  gate("percent width ignores the viewport", narrowPct && widePct && near(narrowPct.rect.width, 100) && near(widePct.rect.width, 100), [narrowPct?.rect?.width, widePct?.rect?.width]);
  gate("oracle bytes unchanged", sha(readFileSync(join(here, "source/oracle.html"))) === oracleHash, oracleHash);

  const report = {
    chrome: chromeVersion,
    uname,
    node: process.version,
    channelDelta,
    crop,
    nonblankMin,
    negativeMin,
    scope: "width em, font-size em, width percent, rem, and mixed or unknown basis. Not a general CSS implementation.",
    context: plan.context,
    cases: plan.cases.map((item) => ({ id: item.id, property: item.property, fields: item.fields, operation: item.operation })),
    diagnostics: plan.diagnostics,
    defect,
    oracleSha256: oracleHash,
    plates,
    hashes,
    rects,
    metrics,
    gates,
  };
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  const failed = gates.filter((item) => !item.ok);
  console.log(JSON.stringify({ gates: gates.length, failed: failed.length, chrome: chromeVersion }, null, 2));
  if (failed.length) {
    console.error(JSON.stringify(failed, null, 2));
    process.exitCode = 1;
  }
} finally {
  browser.kill();
  server.close();
}
