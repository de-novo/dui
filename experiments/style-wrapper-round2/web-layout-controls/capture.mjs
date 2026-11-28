// Screenshot the prepared pages in Chrome. Loopback only. DPR 1.
// Pixel direction is measured on the candidate, not copied from computed style.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const evidence = join(root, "evidence");
const pages = join(evidence, "pages");
const raw = join(evidence, "raw");
const expect = JSON.parse(readFileSync(join(evidence, "expect.json"), "utf8"));
const widths = [[390, 844], [1440, 920]];
const crop = { x: 0, y: 0, width: 360, height: 300 };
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
const profile = join(tmpdir(), `layout-controls-${process.pid}`);
mkdirSync(profile, { recursive: true });
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const hashes = {};
function sha(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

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
    hashes[name] = sha(bytes);
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }
  const rects = await evaluate("true");
  if (rects !== true) throw Error("runtime");
  const observations = { chrome: version, crop, widths, rects: {}, files: {} };
  for (const [width, height] of widths) {
    await size(width, height);
    for (const [meaning, spec] of Object.entries(expect)) {
      const roles = ["reference", "candidate", "repeat", "negative"];
      for (const role of roles) {
        const kind = role === "repeat" ? "candidate" : role;
        await open(`${origin}/pages/${kind}-${spec.file}.html`);
        const name = `${spec.file}-${width}-${role}.png`;
        await shot(name);
        await shot(`${spec.file}-${width}-${role}-crop.png`, { ...crop, scale: 1 });
        observations.files[`${meaning}:${width}:${role}`] = name;
        if (role === "candidate" || role === "negative") {
          observations.rects[`${meaning}:${width}:${role}`] = await evaluate(`(() => {
            const box = (el) => { const r = el.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; };
            const sample = document.querySelector("[data-sample]");
            return {
              draw: document.querySelector("[data-draw]")?.getAttribute("data-draw") || null,
              expect: sample?.getAttribute("data-expect") || null,
              sample: sample?.getAttribute("data-sample") || null,
              nodes: [...document.querySelectorAll("[data-role]")].map((el) => ({ role: el.getAttribute("data-role"), axis: el.getAttribute("data-axis"), box: box(el) })),
            };
          })()`);
        }
        console.log("shot", meaning, width, role);
      }
    }
  }
  await size(1600, 1200);
  await open(`${origin}/pages/reference-flow-block.html`);
  const metrics = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(Object.entries(expect).flatMap(([meaning, spec]) => widths.map(([width]) => ({ meaning, file: spec.file, width, colors: spec.colors, sample: spec.sample }))))};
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
      if (!value) return null;
      const n = parseInt(value.slice(1), 16);
      return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    };
    const compare = (a, b) => {
      const w = Math.min(a.width, b.width, crop.width), h = Math.min(a.height, b.height, crop.height);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4, j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > 20) n++;
      }
      return { mismatch: n, cropPixels: w * h, ratio: w * h ? n / (w * h) : 1 };
    };
    const at = (image, point) => {
      if (!point || point.y >= image.height || point.x >= image.width || point.y < 0 || point.x < 0) return null;
      const i = (point.y * image.width + point.x) * 4;
      return hex(image.data[i], image.data[i + 1], image.data[i + 2]);
    };
    const bounds = (image, color) => {
      const rgb = parse(color);
      let minX = image.width, minY = image.height, maxX = -1, maxY = -1, n = 0;
      const w = Math.min(image.width, crop.width), h = Math.min(image.height, crop.height);
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * image.width + x) * 4;
        if (image.data[i] === rgb[0] && image.data[i + 1] === rgb[1] && image.data[i + 2] === rgb[2]) {
          n++;
          if (x < minX) minX = x; if (y < minY) minY = y; if (x > maxX) maxX = x; if (y > maxY) maxY = y;
        }
      }
      if (!n) return { count: 0 };
      return { count: n, x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 };
    };
    const out = {};
    for (const job of jobs) {
      const images = {};
      for (const role of ["reference", "candidate", "repeat", "negative"]) images[role] = pixels(await load(job.file + "-" + job.width + "-" + role + ".png"));
      const entry = {
        candidateVsReference: compare(images.candidate, images.reference),
        repeatVsCandidate: compare(images.repeat, images.candidate),
        negativeVsCandidate: compare(images.negative, images.candidate),
        colors: {},
        samples: {},
      };
      for (const role of ["reference", "candidate", "negative"]) {
        entry.colors[role] = Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color)]));
      }
      const point = job.sample?.positive;
      if (point) {
        entry.samples = {
          reference: at(images.reference, point),
          candidate: at(images.candidate, point),
          negative: at(images.negative, job.sample.negative || point),
          predictedPositive: point.color,
          predictedNegative: job.sample.negative?.color || null,
        };
      }
      out[job.meaning + ":" + job.width] = entry;
    }
    return out;
  })()`);
  observations.metrics = metrics;
  observations.hashes = hashes;
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  console.log(JSON.stringify(metrics, null, 2));
} finally {
  browser.kill();
  server.close();
}
