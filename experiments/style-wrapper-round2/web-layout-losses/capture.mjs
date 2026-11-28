// Two independent loads of the unmodified reference, then each candidate.
// Full-frame mismatch uses the screenshot's own size. The crop is separate.
// Loopback only. Geometry is recorded after paint and is not fed back into HTML.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const evidence = join(root, "evidence");
const raw = join(evidence, "raw");
const expect = JSON.parse(readFileSync(join(evidence, "expect.json"), "utf8"));
const widths = [[390, 844], [1440, 920]];
const crop = { x: 0, y: 0, width: 360, height: 300, pixels: 360 * 300 };
const chromePath = process.env.CHROME || ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"].find((path) => existsSync(path));
if (!chromePath) throw Error("chrome not found");

mkdirSync(raw, { recursive: true });
const types = { ".html": "text/html; charset=utf-8", ".png": "image/png", ".json": "application/json" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  const file = join(evidence, rel);
  if (!file.startsWith(evidence) || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `layout-losses-${process.pid}`);
mkdirSync(profile, { recursive: true });
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const hashes = {};
function sha(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

function pageName(role, file) {
  if (role === "reference-a" || role === "reference-b") return `reference-${file}.html`;
  return `${role}-${file}.html`;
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
  const socket = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => { socket.addEventListener("open", resolve); socket.addEventListener("error", reject); });
  let next = 0;
  const pending = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      if (message.error) reject(Error(JSON.stringify(message.error)));
      else resolve(message.result || {});
    }
  });
  const send = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
    const id = ++next;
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
  const version = await send("Browser.getVersion");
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
  async function shot(name, clip) {
    const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true, ...(clip ? { clip } : {}) }, sessionId);
    const bytes = Buffer.from(data, "base64");
    writeFileSync(join(raw, name), bytes);
    hashes[name] = { sha256: sha(bytes), bytes: bytes.length };
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }
  const geometryExpression = `(() => {
    const crop = { x: 0, y: 0, width: 360, height: 300 };
    const hit = (box) => {
      const width = Math.max(0, Math.min(box.x + box.width, crop.x + crop.width) - Math.max(box.x, crop.x));
      const height = Math.max(0, Math.min(box.y + box.height, crop.y + crop.height) - Math.max(box.y, crop.y));
      return { intersection: width * height, outside: width * height === 0 && box.width > 0 && box.height > 0, extendsPast: box.x + box.width > crop.x + crop.width || box.y + box.height > crop.y + crop.height };
    };
    return [...document.body.querySelectorAll("*")].filter((el) => !["SCRIPT", "STYLE"].includes(el.tagName)).map((el) => {
      const rect = el.getBoundingClientRect();
      const box = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
      const style = getComputedStyle(el);
      return {
        tag: el.tagName,
        role: el.getAttribute("data-role"),
        id: el.getAttribute("data-box"),
        arm: el.closest("[data-arm]")?.getAttribute("data-arm") || null,
        provenance: el.getAttribute("data-provenance"),
        declared: el.getAttribute("data-declared"),
        textLength: [...el.childNodes].filter((node) => node.nodeType === 3).map((node) => node.textContent.length).reduce((sum, n) => sum + n, 0),
        box,
        crop: hit(box),
        background: style.backgroundColor,
        overflowX: style.overflowX,
        overflowY: style.overflowY,
        marginTop: style.marginTop,
        marginBottom: style.marginBottom,
        alignItems: style.alignItems,
        flexGrow: style.flexGrow,
        flexShrink: style.flexShrink,
        flexBasis: style.flexBasis,
      };
    });
  })()`;

  const observations = {
    chrome: version,
    node: process.version,
    crop,
    widths,
    channelDelta: 20,
    referenceFrames: ["reference-a", "reference-b"],
    fullCompare: "screenshot width and height",
    geometry: {},
    files: {},
  };
  for (const [width, height] of widths) {
    await size(width, height);
    for (const [meaning, spec] of Object.entries(expect)) {
      for (const role of spec.roles) {
        const frame = role === "reference-a" ? "a" : role === "reference-b" ? "b" : "once";
        await open(`${origin}/pages/${pageName(role, spec.file)}?frame=${frame}`);
        const stem = `${spec.file}-${width}-${role}`;
        await shot(`${stem}.png`);
        await shot(`${stem}-crop.png`, { ...crop, scale: 1 });
        observations.files[`${meaning}:${width}:${role}`] = `${stem}.png`;
        observations.geometry[`${meaning}:${width}:${role}`] = await evaluate(geometryExpression);
        console.log("shot", meaning, width, role);
      }
    }
  }

  await size(1600, 1400);
  const jobs = [];
  for (const [meaning, spec] of Object.entries(expect)) {
    for (const [width] of widths) jobs.push({ meaning, file: spec.file, width, roles: spec.roles, colors: spec.colors, probeIds: spec.probeIds });
  }
  const metrics = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(jobs)};
    const crop = ${JSON.stringify(crop)};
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
    const hex = (r, g, b) => "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("");
    const parse = (value) => {
      const n = parseInt(value.slice(1), 16);
      return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    };
    const channel = (a, b, i, j) => Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
    const compare = (a, b, window) => {
      if (a.width !== b.width || a.height !== b.height) return { mismatch: null, reason: "size", a: [a.width, a.height], b: [b.width, b.height] };
      const x0 = window ? window.x : 0;
      const y0 = window ? window.y : 0;
      const w = window ? Math.min(window.width, a.width - x0) : a.width;
      const h = window ? Math.min(window.height, a.height - y0) : a.height;
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((y + y0) * a.width + (x + x0)) * 4;
        if (channel(a, b, i, i) > 20) n++;
      }
      return { mismatch: n, pixels: w * h, width: w, height: h };
    };
    const bounds = (image, color, window) => {
      const rgb = parse(color);
      const x0 = window ? window.x : 0;
      const y0 = window ? window.y : 0;
      const w = window ? Math.min(window.width, image.width - x0) : image.width;
      const h = window ? Math.min(window.height, image.height - y0) : image.height;
      let minX = w, minY = h, maxX = -1, maxY = -1, n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = ((y + y0) * image.width + (x + x0)) * 4;
        if (image.data[i] === rgb[0] && image.data[i + 1] === rgb[1] && image.data[i + 2] === rgb[2]) {
          n++;
          if (x < minX) minX = x; if (y < minY) minY = y; if (x > maxX) maxX = x; if (y > maxY) maxY = y;
        }
      }
      if (!n) return { count: 0 };
      return { count: n, x: minX + x0, y: minY + y0, width: maxX - minX + 1, height: maxY - minY + 1 };
    };
    const out = {};
    for (const job of jobs) {
      const images = {};
      const sizes = {};
      for (const role of job.roles) {
        const image = pixels(await load(job.file + "-" + job.width + "-" + role + ".png"));
        images[role] = image;
        sizes[role] = [image.width, image.height];
      }
      const entry = { imageSize: sizes, pairs: {}, colors: {} };
      entry.pairs.referenceBVsA = { full: compare(images["reference-b"], images["reference-a"]), crop: compare(images["reference-b"], images["reference-a"], crop) };
      for (const role of job.roles) {
        if (role === "reference-a" || role === "reference-b") {
          entry.colors[role] = {
            full: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color)])),
            crop: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color, crop)])),
          };
          continue;
        }
        entry.pairs[role] = {
          vsReferenceA: { full: compare(images[role], images["reference-a"]), crop: compare(images[role], images["reference-a"], crop) },
          vsReferenceB: { full: compare(images[role], images["reference-b"]), crop: compare(images[role], images["reference-b"], crop) },
          vsNeutral: role === "neutral" ? null : { full: compare(images[role], images.neutral), crop: compare(images[role], images.neutral, crop) },
        };
        entry.colors[role] = {
          full: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color)])),
          crop: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color, crop)])),
        };
      }
      out[job.meaning + ":" + job.width] = entry;
    }
    return out;
  })()`);

  const regressions = [];
  for (const [key, entry] of Object.entries(metrics)) {
    const [meaning, width] = key.split(":");
    const spec = expect[meaning];
    const ref = entry.pairs.referenceBVsA;
    if (ref.full.mismatch !== 0 || ref.crop.mismatch !== 0) regressions.push({ meaning, width, kind: "reference-frames-differ", full: ref.full.mismatch, crop: ref.crop.mismatch });
    for (const role of spec.roles) {
      if (role === "reference-a" || role === "reference-b") continue;
      const pair = entry.pairs[role];
      if (spec.group === "regression-control" && role === "neutral") {
        for (const side of ["vsReferenceA", "vsReferenceB"]) {
          if (pair[side].full.mismatch !== 0 || pair[side].crop.mismatch !== 0) {
            regressions.push({ meaning, width, role, side, kind: "control-left-zero", full: pair[side].full.mismatch, crop: pair[side].crop.mismatch });
          }
        }
      }
      if (pair.vsNeutral && spec.group === "loss") {
        const noInput = (meaning === "flow.block" && (role === "flex" || role === "overflow"))
          || (meaning === "layout.axis" && (role === "margins" || role === "overflow"))
          || (meaning === "scroll.axis" && role === "flex");
        if (noInput && (pair.vsNeutral.full.mismatch !== 0 || pair.vsNeutral.crop.mismatch !== 0)) {
          regressions.push({ meaning, width, role, kind: "noop-arm-moved", full: pair.vsNeutral.full.mismatch, crop: pair.vsNeutral.crop.mismatch });
        }
      }
      if (role === "combined") {
        const neutralPair = entry.pairs.neutral.vsReferenceA;
        const combinedPair = pair.vsReferenceA;
        if (combinedPair.full.mismatch > neutralPair.full.mismatch || combinedPair.crop.mismatch > neutralPair.crop.mismatch) {
          regressions.push({
            meaning, width, kind: "combined-worse-than-neutral",
            full: [neutralPair.full.mismatch, combinedPair.full.mismatch],
            crop: [neutralPair.crop.mismatch, combinedPair.crop.mismatch],
          });
        }
      }
    }
  }

  observations.metrics = metrics;
  observations.regressions = regressions;
  observations.hashes = hashes;
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations));
  const summary = {};
  for (const [key, entry] of Object.entries(metrics)) {
    summary[key] = {
      imageSize: entry.imageSize["reference-a"],
      referenceBVsA: { full: entry.pairs.referenceBVsA.full.mismatch, crop: entry.pairs.referenceBVsA.crop.mismatch },
      roles: Object.fromEntries(Object.entries(entry.pairs).filter(([name]) => name !== "referenceBVsA").map(([name, pair]) => [name, {
        fullA: pair.vsReferenceA.full.mismatch,
        cropA: pair.vsReferenceA.crop.mismatch,
        fullB: pair.vsReferenceB.full.mismatch,
        cropB: pair.vsReferenceB.crop.mismatch,
        fullNeutral: pair.vsNeutral?.full.mismatch ?? null,
        cropNeutral: pair.vsNeutral?.crop.mismatch ?? null,
      }])),
    };
  }
  writeFileSync(join(evidence, "summary.json"), JSON.stringify({ regressions, summary }, null, 2));
  console.log(JSON.stringify({ regressions, summary }, null, 2));
} finally {
  browser.kill();
  server.close();
}
