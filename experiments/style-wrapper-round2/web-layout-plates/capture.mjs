// Losses capture loop, plus a second load of the unextended table and of the
// extended candidate. Full-frame mismatch uses the screenshot's own size.
// The 360×300 crop is a second comparison. Loopback only.
// Plates are painted from those full-frame bitmaps.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const frozen = JSON.parse(readFileSync(join(root, "frozen-input.json"), "utf8"));
const pagesDir = process.env.DUI_FIXTURE_PAGES || join(root, "../web-layout-losses/evidence/pages");
const modelsDir = process.env.DUI_FIXTURE_MODELS || join(root, "../../run39-rule-fixtures/evidence/models");
const out = process.env.DUI_CAPTURE_OUT || join(root, "out");
const raw = join(out, "raw");
const platesDir = join(out, "plates");
const widths = [[390, 844], [1440, 920]];
const crop = { x: 0, y: 0, width: 360, height: 300, pixels: 360 * 300 };
const icon = { x: 330, y: 0, width: 60, height: 48, showsX: 366 };
const chromePath = process.env.CHROME || ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"].find((path) => existsSync(path));
if (!chromePath) throw Error("chrome not found");

function sha(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function check(dir, table) {
  const seen = {};
  for (const [name, expect] of Object.entries(table)) {
    const bytes = readFileSync(join(dir, name));
    const got = sha(bytes);
    if (got !== expect) throw Error(`${name} checksum ${got} != frozen ${expect}`);
    seen[name] = { sha256: got, bytes: bytes.length };
  }
  return seen;
}
const checkedPages = check(pagesDir, frozen.pageHashes);
const checkedModels = check(modelsDir, frozen.modelHashes);

function pageName(role, file) {
  if (role === "reference-a" || role === "reference-b") return `reference-${file}.html`;
  if (role === "repeat") return `neutral-${file}.html`;
  if (role === "combined-repeat") return `combined-${file}.html`;
  return `${role}-${file}.html`;
}
function frameOf(role) {
  if (role === "reference-a") return "a";
  if (role === "reference-b") return "b";
  if (role === "repeat") return "repeat";
  if (role === "combined-repeat") return "combined-repeat";
  return "once";
}
function rolesOf(spec) {
  const roles = [...spec.roles, "repeat"];
  if (spec.group === "loss") roles.push("combined-repeat");
  return roles;
}

mkdirSync(raw, { recursive: true });
mkdirSync(platesDir, { recursive: true });
const types = { ".html": "text/html; charset=utf-8", ".png": "image/png", ".json": "application/json" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  let file = null;
  if (rel.startsWith("pages/")) file = join(pagesDir, rel.slice("pages/".length));
  else if (rel.startsWith("raw/")) file = join(raw, rel.slice("raw/".length));
  if (!file || file.includes("..") || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `layout-plates-${process.pid}`);
mkdirSync(profile, { recursive: true });
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const hashes = {};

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
        domProvenance: el.getAttribute("data-provenance"),
        domDeclared: el.getAttribute("data-declared"),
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
    icon,
    widths,
    channelDelta: 20,
    referenceFrames: ["reference-a", "reference-b"],
    fullCompare: "screenshot width and height",
    domAttributesAreNotProvenance: true,
    geometry: {},
    files: {},
  };
  for (const [width, height] of widths) {
    await size(width, height);
    for (const [meaning, spec] of Object.entries(frozen.meanings)) {
      for (const role of rolesOf(spec)) {
        await open(`${origin}/pages/${pageName(role, spec.file)}?frame=${frameOf(role)}`);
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
  for (const [meaning, spec] of Object.entries(frozen.meanings)) {
    for (const [width] of widths) {
      jobs.push({ meaning, file: spec.file, width, group: spec.group, colors: spec.colors, roles: rolesOf(spec) });
    }
  }
  const measured = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(jobs)};
    const crop = ${JSON.stringify(crop)};
    const icon = ${JSON.stringify(icon)};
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
    const stretch = (r, g, b) => {
      const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      if (y > 240) return [255, 255, 255];
      const max = Math.max(r, g, b, 1);
      return [Math.round(r / max * 255), Math.round(g / max * 255), Math.round(b / max * 255)];
    };
    const paintCell = (target, a, b, mode) => {
      for (let y = 0; y < target.height; y++) for (let x = 0; x < target.width; x++) {
        const o = (y * target.width + x) * 4;
        if (y >= a.height || x >= a.width) { target.data[o] = target.data[o + 1] = target.data[o + 2] = target.data[o + 3] = 255; continue; }
        const i = (y * a.width + x) * 4;
        if (mode !== "diff") {
          target.data[o] = a.data[i]; target.data[o + 1] = a.data[i + 1]; target.data[o + 2] = a.data[i + 2]; target.data[o + 3] = 255;
        } else {
          const j = (y * b.width + x) * 4;
          const d = channel(a, b, i, j);
          const color = d > 20 ? [226, 27, 36] : d > 0 ? [24, 96, 196] : [255, 255, 255];
          target.data[o] = color[0]; target.data[o + 1] = color[1]; target.data[o + 2] = color[2]; target.data[o + 3] = 255;
        }
      }
    };
    const plateFor = (job, images) => {
      const extended = images.combined || images.repeat;
      const extendedName = images.combined ? "extended candidate" : "candidate repeat";
      const cellW = 360, cellH = 300, gap = 8, header = 84;
      const labels = ["Chrome", "v1 table", extendedName, "diff v1 vs Chrome"];
      const sources = [images["reference-a"], images.neutral, extended, images.neutral];
      const modes = ["pixels", "pixels", "pixels", "diff"];
      const canvas = document.createElement("canvas");
      canvas.width = 12 + 4 * cellW + 3 * gap;
      canvas.height = header + cellH + 8;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#111";
      ctx.font = "15px sans-serif";
      ctx.fillText(job.meaning + "  " + job.width + "   Chrome, v1 table, " + extendedName + ", diff", 12, 22);
      ctx.font = "12px sans-serif";
      ctx.fillStyle = "#333";
      ctx.fillText("Cells are x=0..359, y=0..299 of the captured full frame. Red: channel delta > 20. Blue: delta 1..20.", 12, 42);
      sources.forEach((image, index) => {
        const x = 12 + index * (cellW + gap);
        ctx.fillStyle = "#111";
        ctx.font = "13px sans-serif";
        ctx.fillText(labels[index], x, header - 8);
        const cell = ctx.createImageData(cellW, cellH);
        paintCell(cell, image, images["reference-a"], modes[index]);
        ctx.putImageData(cell, x, header);
      });
      return canvas.toDataURL("image/png").split(",")[1];
    };
    const iconPlate = (images) => {
      const scale = 8;
      const panels = [
        ["Chrome", images["reference-a"], "pixels", null],
        ["v1 table", images.neutral, "pixels", null],
        ["extended candidate", images.combined, "pixels", null],
        ["diff v1 vs Chrome", images.neutral, "diff", images["reference-a"]],
      ];
      const rows = [
        ["captured pixels", "pixels"],
        ["high contrast", "stretch"],
      ];
      const pw = icon.width * scale, ph = icon.height * scale, gap = 10, gutter = 110, header = 92;
      const canvas = document.createElement("canvas");
      canvas.width = gutter + 4 * pw + 3 * gap + 8;
      canvas.height = header + rows.length * (18 + ph) + 8;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#111";
      ctx.font = "15px sans-serif";
      ctx.fillText("layout.axis 390   x=" + icon.x + ".." + (icon.x + icon.width - 1) + " includes x=" + icon.showsX + ". Black line is x=360, where the fixed crop ends.", 12, 24);
      ctx.font = "12px sans-serif";
      ctx.fillStyle = "#333";
      ctx.fillText("Nearest-neighbor x8 from the full-frame bitmap. Bottom row pushes non-paper ink away from white. Diff red is channel delta > 20.", 12, 46);
      panels.forEach((panel, index) => {
        ctx.fillStyle = "#111";
        ctx.font = "13px sans-serif";
        ctx.fillText(panel[0], gutter + index * (pw + gap), header - 6);
      });
      rows.forEach((row, rowIndex) => {
        const top = header + rowIndex * (18 + ph);
        ctx.fillStyle = "#111";
        ctx.font = "12px sans-serif";
        ctx.fillText(row[0], 8, top + 18);
        panels.forEach((panel, index) => {
          const mode = panel[2] === "diff" ? "diff" : row[1];
          const image = panel[1];
          const other = panel[3] || images["reference-a"];
          const block = ctx.createImageData(pw, ph);
          for (let y = 0; y < icon.height; y++) for (let x = 0; x < icon.width; x++) {
            const sx = icon.x + x, sy = icon.y + y;
            const i = (sy * image.width + sx) * 4;
            let color;
            if (mode === "diff") {
              const j = (sy * other.width + sx) * 4;
              const d = channel(image, other, i, j);
              color = d > 20 ? [226, 27, 36] : d > 0 ? [24, 96, 196] : [255, 255, 255];
            } else if (mode === "stretch") color = stretch(image.data[i], image.data[i + 1], image.data[i + 2]);
            else color = [image.data[i], image.data[i + 1], image.data[i + 2]];
            for (let py = 0; py < scale; py++) for (let px = 0; px < scale; px++) {
              const o = ((y * scale + py) * pw + (x * scale + px)) * 4;
              block.data[o] = color[0]; block.data[o + 1] = color[1]; block.data[o + 2] = color[2]; block.data[o + 3] = 255;
            }
          }
          const dx = gutter + index * (pw + gap);
          ctx.putImageData(block, dx, top + 22);
          ctx.fillStyle = "#111";
          ctx.fillRect(dx + (360 - icon.x) * scale, top + 22, 2, ph);
        });
      });
      return canvas.toDataURL("image/png").split(",")[1];
    };
    const out = {};
    const plates = {};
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
          vsCombined: role === "combined-repeat" ? { full: compare(images[role], images.combined), crop: compare(images[role], images.combined, crop) } : null,
        };
        entry.colors[role] = {
          full: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color)])),
          crop: Object.fromEntries(job.colors.map((color) => [color, bounds(images[role], color, crop)])),
        };
      }
      if (job.meaning === "layout.axis" && job.width === 390) {
        entry.iconWindow = {
          rect: icon,
          fixedCropEndsAtX: 360,
          neutralVsA: compare(images.neutral, images["reference-a"], icon),
          combinedVsA: compare(images.combined, images["reference-a"], icon),
          repeatVsNeutral: compare(images.repeat, images.neutral, icon),
          colors: Object.fromEntries(["reference-a", "neutral", "combined"].map((role) => [role, {
            full: bounds(images[role], "#921c36"),
            crop: bounds(images[role], "#921c36", crop),
            window: bounds(images[role], "#921c36", icon),
          }])),
        };
        plates["plate-layout.axis-390-x366.png"] = iconPlate(images);
      }
      plates["plate-" + job.file + "-" + job.width + ".png"] = plateFor(job, images);
      out[job.meaning + ":" + job.width] = entry;
    }
    return { metrics: out, plates };
  })()`);

  for (const [name, data] of Object.entries(measured.plates)) {
    const bytes = Buffer.from(data, "base64");
    writeFileSync(join(platesDir, name), bytes);
    hashes[name] = { sha256: sha(bytes), bytes: bytes.length };
    console.log("plate", name, bytes.length);
  }

  const metrics = measured.metrics;
  const regressions = [];
  const losses = [];
  const measuredControls = {};
  for (const [key, entry] of Object.entries(metrics)) {
    const [meaning, width] = key.split(":");
    const spec = frozen.meanings[meaning];
    const ref = entry.pairs.referenceBVsA;
    if (ref.full.mismatch !== 0 || ref.crop.mismatch !== 0) regressions.push({ meaning, width, kind: "reference-frames-differ", full: ref.full.mismatch, crop: ref.crop.mismatch });
    const repeat = entry.pairs.repeat?.vsNeutral;
    if (!repeat || repeat.full.mismatch !== 0 || repeat.crop.mismatch !== 0) {
      regressions.push({ meaning, width, kind: "table-repeat-moved", full: repeat?.full.mismatch ?? null, crop: repeat?.crop.mismatch ?? null });
    }
    const extendedRepeat = entry.pairs["combined-repeat"]?.vsCombined;
    if (spec.group === "loss" && (!extendedRepeat || extendedRepeat.full.mismatch !== 0 || extendedRepeat.crop.mismatch !== 0)) {
      regressions.push({ meaning, width, kind: "extended-repeat-moved", full: extendedRepeat?.full.mismatch ?? null, crop: extendedRepeat?.crop.mismatch ?? null });
    }
    for (const role of spec.roles) {
      if (role === "reference-a" || role === "reference-b") continue;
      const pair = entry.pairs[role];
      if (spec.group === "regression-control" && role === "neutral") {
        const held = pair.vsReferenceA.full.mismatch === 0 && pair.vsReferenceA.crop.mismatch === 0
          && pair.vsReferenceB.full.mismatch === 0 && pair.vsReferenceB.crop.mismatch === 0;
        measuredControls[`${meaning}:${width}`] = { held, full: pair.vsReferenceA.full.mismatch, crop: pair.vsReferenceA.crop.mismatch };
        if (!held) regressions.push({ meaning, width, role, kind: "control-left-zero", full: pair.vsReferenceA.full.mismatch, crop: pair.vsReferenceA.crop.mismatch });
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
      if (role === "neutral" && spec.group === "loss") {
        const loss = pair.vsReferenceA;
        if (loss.full.mismatch > 0 || loss.crop.mismatch > 0) {
          losses.push({
            meaning, width: Number(width), draw: "unextended-v1-table",
            full: loss.full.mismatch, crop: loss.crop.mismatch,
            pixelsFull: loss.full.pixels, pixelsCrop: loss.crop.pixels,
          });
        }
      }
    }
  }

  const summary = {};
  for (const [key, entry] of Object.entries(metrics)) {
    summary[key] = {
      imageSize: entry.imageSize["reference-a"],
      referenceBVsA: { full: entry.pairs.referenceBVsA.full.mismatch, crop: entry.pairs.referenceBVsA.crop.mismatch },
      iconWindow: entry.iconWindow || null,
      roles: Object.fromEntries(Object.entries(entry.pairs).filter(([name]) => name !== "referenceBVsA").map(([name, pair]) => [name, {
        fullA: pair.vsReferenceA.full.mismatch,
        cropA: pair.vsReferenceA.crop.mismatch,
        fullB: pair.vsReferenceB.full.mismatch,
        cropB: pair.vsReferenceB.crop.mismatch,
        fullNeutral: pair.vsNeutral?.full.mismatch ?? null,
        cropNeutral: pair.vsNeutral?.crop.mismatch ?? null,
        fullCombined: pair.vsCombined?.full.mismatch ?? null,
        cropCombined: pair.vsCombined?.crop.mismatch ?? null,
      }])),
    };
  }
  observations.metrics = metrics;
  observations.regressions = regressions;
  observations.losses = losses;
  observations.hashes = hashes;
  writeFileSync(join(out, "observations.json"), JSON.stringify(observations));
  writeFileSync(join(out, "summary.json"), JSON.stringify({ regressions, losses, summary }, null, 2));
  const results = {
    environment: {
      vm: "bx_32uctx97",
      chrome: version.product,
      userAgent: version.userAgent,
      node: process.version,
      deviceScaleFactor: 1,
      viewports: widths,
      crop,
      icon,
      channelDelta: 20,
      scheme: "light",
      motion: "reduce",
      network: "inbound boat-only",
      loopback: origin,
    },
    frozen: {
      models: checkedModels,
      pages: Object.keys(checkedPages).length,
      pageBytes: Object.values(checkedPages).reduce((sum, item) => sum + item.bytes, 0),
      frozenSha256: sha(readFileSync(join(root, "frozen-input.json"))),
    },
    table: frozen.table,
    registryDrop: frozen.registryDrop,
    provenance: frozen.provenance,
    provenanceSource: "model declaration location. DOM data-provenance attributes are not this record.",
    invalidControls: frozen.invalidControls,
    measuredControls,
    losses,
    regressions,
    summary,
    files: hashes,
  };
  writeFileSync(join(out, "results.json"), JSON.stringify(results, null, 2));
  const pngs = Object.keys(hashes).filter((name) => name.endsWith(".png"));
  console.log(JSON.stringify({
    regressions: regressions.length,
    losses: losses.length,
    pngs: pngs.length,
    plates: Object.keys(measured.plates).length,
    controls: measuredControls,
  }));
} finally {
  browser.kill();
  server.close();
}
