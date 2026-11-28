// Frozen-viewport measurement for the neutral replay. Chrome is the oracle.
// Stock is the product card. Construction happens before any computed style is read.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { interpretButton, interpretClicks, interpretLink } from "./causes.mjs";
import { compareSuppliedPair } from "./provenance-probe.mjs";
import { MEASUREMENT_FRAME, readFacts, renderNeutral, shareCaptions } from "./replay.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, "../../run39-rule-fixtures");
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const shareCaption = "Same";
const pixelArms = ["chrome", "chrome-repeat", "stock", "neutral", "neutral-repeat", "negative"];
const cellArms = ["ua-disabled", "ua-enabled", "inherit-disabled", "inherit-enabled"];

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function discover() {
  const modelDir = join(fixtures, "evidence/models");
  const oracleDir = join(fixtures, "source/oracle");
  const groups = new Map();
  for (const name of readdirSync(modelDir)) {
    const match = name.match(/^(.+)-(390|1440)\.json$/);
    if (!match) continue;
    const slot = groups.get(match[1]) || { stem: match[1], models: {} };
    slot.models[match[2]] = join(modelDir, name);
    groups.set(match[1], slot);
  }
  const selected = [];
  for (const group of groups.values()) {
    if (!group.models["390"] || !group.models["1440"]) continue;
    const oracle = join(oracleDir, group.stem + ".html");
    const negative = join(oracleDir, group.stem + ".negative.html");
    if (!existsSync(oracle) || !existsSync(negative)) continue;
    const facts = readFacts(readJson(group.models["390"]));
    if (!facts.controls.length && !facts.links.length) continue;
    selected.push({ ...group, oracle, negative, facts, controls: facts.controls.length, links: facts.links.length });
  }
  selected.sort((a, b) => (b.controls - a.controls) || (b.links - a.links) || a.stem.localeCompare(b.stem));
  return selected;
}

const probeSource = `function probe(root) {
  const view = root.defaultView;
  const keys = ["fontFamily","fontSize","fontWeight","color","backgroundColor","marginRight","marginLeft","marginTop","textDecorationLine","paddingTop","paddingRight","paddingBottom","paddingLeft","borderTopWidth","borderTopStyle","display","opacity"];
  const describe = (el) => {
    const style = view.getComputedStyle(el);
    const rect = el.getBoundingClientRect();
    const computed = {};
    for (const key of keys) computed[key] = style[key];
    return {
      tag: el.tagName,
      text: (el.innerText || el.textContent || "").replace(/\\s+/g, " ").trim(),
      disabled: Object.prototype.hasOwnProperty.call(el, "disabled") || "disabled" in el ? !!el.disabled : null,
      attrDisabled: el.getAttribute("disabled"),
      href: el.getAttribute("href"),
      destination: el.dataset ? el.dataset.destination || null : null,
      rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
      style: computed,
    };
  };
  const supportsDisagreements = [];
  for (const el of root.querySelectorAll("[style]")) {
    for (const prop of el.style) {
      const value = el.style.getPropertyValue(prop);
      if (!view.CSS.supports(prop, value)) supportsDisagreements.push({ prop, value });
    }
  }
  const rules = [...root.querySelectorAll("style")].map((node) => node.textContent).join("\\n");
  const inheritRule = (rules.match(/button\\{[^}]*\\}/g) || []).find((rule) => rule.includes("font:")) || null;
  return {
    buttons: [...root.querySelectorAll("button")].map(describe),
    links: [...root.querySelectorAll("a")].map(describe),
    supportsDisagreements,
    inheritRule,
  };
}`;

function destinationRequests(urls, destinations) {
  const hits = [];
  for (const url of urls) {
    let got;
    try { got = new URL(url); } catch { continue; }
    for (const destination of destinations) {
      let target;
      try { target = new URL(destination, "http://local.invalid"); } catch { continue; }
      if (got.pathname + got.search === target.pathname + target.search) hits.push(url);
    }
  }
  return hits;
}

const bundlePath = process.env.DUI_ACTION_CARD_BUNDLE || join(fixtures, "bundle.js");
const selected = discover();
if (!selected.length) throw Error("no frozen model carried a button or a link");
if (!existsSync(bundlePath)) throw Error("bundle.js is missing");
mkdirSync(raw, { recursive: true });

const rendered = {};
for (const row of selected) {
  rendered[row.stem] = {};
  for (const [width] of widths) {
    const model = readJson(row.models[String(width)]);
    const drawn = renderNeutral(model);
    rendered[row.stem][width] = {
      model,
      drawn,
      shared: row.links ? renderNeutral(shareCaptions(model, shareCaption)) : null,
    };
    writeFileSync(join(evidence, `neutral-${row.stem}-${width}.html`), drawn.html);
  }
}

const provenance = await compareSuppliedPair();
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(raw, name), bytes);
  hashes[name] = sha256(bytes);
  return bytes.length;
}

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".png": "image/png" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const send = (body, type = "text/html; charset=utf-8") => {
    res.setHeader("content-type", type);
    res.setHeader("cache-control", "no-store");
    res.end(body);
  };
  if (url.pathname === "/harness.html") {
    return send("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff;width:100%;height:100%;overflow:hidden}iframe{border:0;display:block}</style><iframe id=card></iframe><script src=/bundle.js></script>");
  }
  if (url.pathname === "/history.html") return send("<!doctype html><meta charset=utf-8><title>history</title><p>history host</p>");
  if (url.pathname === "/blank.html") return send("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  if (url.pathname === "/bundle.js") return send(readFileSync(bundlePath), "text/javascript");
  if (url.pathname.startsWith("/oracle/") || url.pathname.startsWith("/negative/")) {
    const negative = url.pathname.startsWith("/negative/");
    const stem = decodeURIComponent(url.pathname.split("/").at(-1) || "");
    const row = selected.find((item) => item.stem === stem);
    if (!row) { res.writeHead(404); return res.end("missing"); }
    return send(readFileSync(negative ? row.negative : row.oracle));
  }
  if (url.pathname.startsWith("/models/")) {
    const [, , stem, width] = url.pathname.split("/");
    const row = selected.find((item) => item.stem === stem);
    const path = row?.models?.[width];
    if (!path) { res.writeHead(404); return res.end("missing"); }
    return send(readFileSync(path), "application/json");
  }
  if (url.pathname.startsWith("/raw/")) {
    const name = decodeURIComponent(url.pathname.slice("/raw/".length));
    if (name !== name.replace(/[/\\]/g, "") || !existsSync(join(raw, name))) { res.writeHead(404); return res.end("missing"); }
    return send(readFileSync(join(raw, name)), types[extname(name)] || "application/octet-stream");
  }
  res.writeHead(404);
  res.end("missing");
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-action-link-${process.pid}`);
rmSync(profile, { recursive: true, force: true });
mkdirSync(profile, { recursive: true });
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });

const observations = { rows: {}, behavior: {}, requests: [] };
const errors = [];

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
  const requests = [];
  let recordRequests = false;
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (recordRequests && message.method === "Network.requestWillBeSent") requests.push(message.params?.request?.url || "");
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
  async function showIn(sessionId, html, width, height) {
    return evaluate(sessionId, `(async () => {
      ${probeSource}
      const frame = document.querySelector("#card");
      frame.style.width = ${JSON.stringify(width + "px")};
      frame.style.height = ${JSON.stringify(height + "px")};
      const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
      frame.srcdoc = ${JSON.stringify(html)};
      await ready;
      const view = frame.contentDocument;
      if (view.fonts) await view.fonts.ready;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      return probe(view);
    })()`);
  }
  async function clickIn(sessionId, rootExpr) {
    return evaluate(sessionId, `(() => {
      const root = ${rootExpr};
      const button = root.querySelector("button");
      if (!button) return { clicks: null, disabled: null };
      let clicks = 0;
      button.addEventListener("click", () => { clicks += 1; });
      button.click();
      return { clicks, disabled: !!button.disabled, attr: button.getAttribute("disabled") };
    })()`);
  }
  async function captureUrl(sessionId, url, name) {
    await open(sessionId, url);
    const reading = await evaluate(sessionId, `(() => { ${probeSource}; return probe(document); })()`);
    await shot(sessionId, name);
    const activation = await clickIn(sessionId, "document");
    return { reading, activation };
  }
  async function captureSrcdoc(sessionId, html, name, width, height) {
    await open(sessionId, `${origin}/harness.html`);
    const reading = await showIn(sessionId, html, width, height);
    await shot(sessionId, name);
    const activation = await clickIn(sessionId, "document.querySelector('#card').contentDocument");
    return { reading, activation };
  }
  async function captureVaried(sessionId, html, name, width, height, { inheritRule, disabled }) {
    await open(sessionId, `${origin}/harness.html`);
    const reading = await evaluate(sessionId, `(async () => {
      ${probeSource}
      const doc = new DOMParser().parseFromString(${JSON.stringify(html)}, "text/html");
      const rule = ${JSON.stringify(inheritRule)};
      if (rule) {
        const style = doc.createElement("style");
        style.setAttribute("data-inspection", "font");
        style.textContent = rule;
        doc.head.append(style);
      }
      for (const button of doc.querySelectorAll("button")) {
        if (${disabled ? "true" : "false"}) button.setAttribute("disabled", "");
        else button.removeAttribute("disabled");
      }
      const frame = document.querySelector("#card");
      frame.style.width = ${JSON.stringify(width + "px")};
      frame.style.height = ${JSON.stringify(height + "px")};
      const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
      frame.srcdoc = "<!doctype html>" + doc.documentElement.outerHTML;
      await ready;
      const view = frame.contentDocument;
      if (view.fonts) await view.fonts.ready;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      return probe(view);
    })()`);
    await shot(sessionId, name);
    const activation = await clickIn(sessionId, "document.querySelector('#card').contentDocument");
    return { reading, activation };
  }

  const inheritRules = {};
  for (const [width, height] of widths) {
    for (const row of selected) {
      const slot = observations.rows[row.stem] ?? (observations.rows[row.stem] = {});
      const record = slot[String(width)] ?? (slot[String(width)] = { arms: {} });
      const neutralHtml = rendered[row.stem][width].drawn.html;
      try {
        record.arms.chrome = await session(width, height, (sessionId) => captureUrl(sessionId, `${origin}/oracle/${encodeURIComponent(row.stem)}`, `${row.stem}-${width}-chrome.png`));
        record.arms["chrome-repeat"] = await session(width, height, (sessionId) => captureUrl(sessionId, `${origin}/oracle/${encodeURIComponent(row.stem)}`, `${row.stem}-${width}-chrome-repeat.png`));
        record.arms.negative = await session(width, height, (sessionId) => captureUrl(sessionId, `${origin}/negative/${encodeURIComponent(row.stem)}`, `${row.stem}-${width}-negative.png`));
        record.arms.stock = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/harness.html`);
          const prepared = await evaluate(sessionId, `(async () => {
            const text = await fetch(${JSON.stringify(`${origin}/models/${row.stem}/${width}`)}).then((response) => {
              if (!response.ok) throw Error("model HTTP " + response.status);
              return response.text();
            });
            const model = dui.readModel(text);
            const drawn = dui.drawModel(model, model.screens[0].component);
            return { html: drawn.html, unresolved: drawn.unresolved };
          })()`);
          const reading = await showIn(sessionId, prepared.html, width, height);
          await shot(sessionId, `${row.stem}-${width}-stock.png`);
          const activation = await clickIn(sessionId, "document.querySelector('#card').contentDocument");
          inheritRules[row.stem] = reading.inheritRule || inheritRules[row.stem] || null;
          return { reading, activation, unresolved: prepared.unresolved, inheritRule: reading.inheritRule };
        });
        // Stock's product stylesheet is inside the srcdoc document. showIn probes that document.
        record.arms.neutral = await session(width, height, (sessionId) => captureSrcdoc(sessionId, neutralHtml, `${row.stem}-${width}-neutral.png`, width, height));
        record.arms["neutral-repeat"] = await session(width, height, (sessionId) => captureSrcdoc(sessionId, neutralHtml, `${row.stem}-${width}-neutral-repeat.png`, width, height));
        if (row.controls) {
          const rule = inheritRules[row.stem];
          if (!rule) errors.push(row.stem + " " + width + " product button font rule missing");
          else {
            for (const [name, disabled, inherit] of [
              ["ua-disabled", true, false],
              ["ua-enabled", false, false],
              ["inherit-disabled", true, true],
              ["inherit-enabled", false, true],
            ]) {
              record.arms[name] = await session(width, height, (sessionId) => captureVaried(
                sessionId, neutralHtml, `${row.stem}-${width}-${name}.png`, width, height,
                { inheritRule: inherit ? rule : null, disabled },
              ));
            }
          }
        }
        console.log("captured", row.stem, width);
      } catch (error) {
        errors.push(row.stem + " " + width + " " + error.message);
        console.log("error", row.stem, width, error.message);
      }
    }
  }

  const jobs = [];
  for (const row of selected) for (const [width] of widths) jobs.push({ stem: row.stem, width, cells: row.controls ? cellArms : [] });
  const metrics = await session(1600, 1200, async (sessionId) => {
    await open(sessionId, `${origin}/blank.html`);
    return evaluate(sessionId, `(async () => {
      const jobs = ${JSON.stringify(jobs)};
      const baseArms = ${JSON.stringify(pixelArms)};
      const crop = ${JSON.stringify(crop)};
      const delta = ${channelDelta};
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/raw/")} + encodeURIComponent(name);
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
      const compare = (a, b) => {
        const w = Math.min(a.width, b.width), h = Math.min(a.height, b.height);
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
        const names = [...baseArms, ...job.cells];
        const loaded = {};
        for (const arm of names) {
          try { loaded[arm] = pixels(await load(job.stem + "-" + job.width + "-" + arm + ".png")); }
          catch (error) { loaded[arm] = { error: String(error) }; }
        }
        const pair = (left, right) => loaded[left]?.data && loaded[right]?.data ? compare(loaded[left], loaded[right]) : null;
        out[job.stem + ":" + job.width] = {
          size: Object.fromEntries(names.map((arm) => [arm, loaded[arm]?.width ? [loaded[arm].width, loaded[arm].height] : null])),
          nonblank: Object.fromEntries(names.map((arm) => [arm, loaded[arm]?.data ? nonblank(loaded[arm]) : null])),
          whole: {
            repeat: pair("chrome", "chrome-repeat"),
            neutralRepeat: pair("neutral", "neutral-repeat"),
            stock: pair("stock", "chrome"),
            neutral: pair("neutral", "chrome"),
            negative: pair("negative", "chrome"),
            uaDisabled: pair("ua-disabled", "chrome"),
            uaEnabled: pair("ua-enabled", "chrome"),
            inheritDisabled: pair("inherit-disabled", "chrome"),
            inheritEnabled: pair("inherit-enabled", "chrome"),
            uaEnabledVsNegative: pair("ua-enabled", "negative"),
            inheritEnabledVsStock: pair("inherit-enabled", "stock"),
            neutralVsUaDisabled: pair("neutral", "ua-disabled"),
          },
        };
      }
      return out;
    })()`);
  });

  for (const [width] of widths) {
    const plate = await session(2600, 1400, async (sessionId) => {
      await open(sessionId, `${origin}/blank.html`);
      return evaluate(sessionId, `(async () => {
        const rows = ${JSON.stringify(selected.map((row) => row.stem))};
        const width = ${width};
        const crop = ${JSON.stringify(crop)};
        const columns = ["chrome", "stock", "neutral", "chrome-repeat", "negative"];
        const labels = ["Chrome", "Stock", "Neutral", "Repeat", "Negative"];
        const canvas = document.createElement("canvas");
        canvas.width = 220 + (columns.length + 1) * (crop.w + 8);
        canvas.height = 48 + rows.length * (crop.h + 36);
        const ctx = canvas.getContext("2d");
        ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
        ctx.fillText("width " + width + "  " + labels.join("  ") + "  neutral-chrome", 8, 24);
        const load = (name) => new Promise((resolve) => {
          const image = new Image();
          image.onload = () => resolve(image);
          image.onerror = () => resolve(null);
          image.src = ${JSON.stringify(origin + "/raw/")} + encodeURIComponent(name);
        });
        const counts = ${JSON.stringify(Object.fromEntries(selected.map((row) => [row.stem, metrics[row.stem + ":" + width]?.whole?.neutral?.mismatch ?? null])))};
        for (let index = 0; index < rows.length; index++) {
          const y = 40 + index * (crop.h + 36);
          ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
          ctx.fillText(rows[index] + "  neutral " + counts[rows[index]], 8, y + 16);
          const images = [];
          for (let col = 0; col < columns.length; col++) {
            const image = await load(rows[index] + "-" + width + "-" + columns[col] + ".png");
            images.push(image);
            if (image) ctx.drawImage(image, 0, 0, crop.w, crop.h, 200 + col * (crop.w + 8), y, crop.w, crop.h);
          }
          const chrome = images[0], neutral = images[2];
          if (!chrome || !neutral) continue;
          const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
          const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
          a.getContext("2d").drawImage(chrome, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
          b.getContext("2d").drawImage(neutral, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
          const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
          const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
          const diff = a.getContext("2d").createImageData(crop.w, crop.h);
          for (let i = 0; i < pa.data.length; i += 4) {
            const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
            diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
          }
          a.getContext("2d").putImageData(diff, 0, 0);
          ctx.drawImage(a, 200 + columns.length * (crop.w + 8), y);
        }
        return canvas.toDataURL("image/png").split(",")[1];
      })()`);
    });
    const plateName = `plate-${width}.png`;
    writeFileSync(join(evidence, plateName), Buffer.from(plate, "base64"));
    hashes[plateName] = sha256(readFileSync(join(evidence, plateName)));
    const control = selected.find((row) => row.controls);
    if (!control) continue;
    const factorial = await session(1800, 900, async (sessionId) => {
      await open(sessionId, `${origin}/blank.html`);
      return evaluate(sessionId, `(async () => {
        const stem = ${JSON.stringify(control.stem)};
        const width = ${width};
        const crop = ${JSON.stringify(crop)};
        const grid = [["ua-disabled", "inherit-disabled"], ["ua-enabled", "inherit-enabled"]];
        const counts = ${JSON.stringify(metrics[control.stem + ":" + width]?.whole || {})};
        const canvas = document.createElement("canvas");
        canvas.width = 160 + 2 * (crop.w + 12);
        canvas.height = 70 + 2 * (crop.h + 28);
        const ctx = canvas.getContext("2d");
        ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
        ctx.fillText("button font x disabled  width " + width + "  mismatch vs chrome", 8, 22);
        ctx.fillText("UA font", 180, 48);
        ctx.fillText("inherit", 180 + crop.w + 12, 48);
        const load = (name) => new Promise((resolve) => {
          const image = new Image();
          image.onload = () => resolve(image);
          image.onerror = () => resolve(null);
          image.src = ${JSON.stringify(origin + "/raw/")} + encodeURIComponent(name);
        });
        const rowLabel = ["disabled", "enabled"];
        const keys = [["uaDisabled", "inheritDisabled"], ["uaEnabled", "inheritEnabled"]];
        for (let row = 0; row < 2; row++) {
          ctx.fillText(rowLabel[row], 8, 80 + row * (crop.h + 28) + 20);
          for (let col = 0; col < 2; col++) {
            const image = await load(stem + "-" + width + "-" + grid[row][col] + ".png");
            const x = 150 + col * (crop.w + 12);
            const y = 60 + row * (crop.h + 28);
            if (image) ctx.drawImage(image, 0, 0, crop.w, crop.h, x, y, crop.w, crop.h);
            ctx.fillText(String(counts[keys[row][col]]?.mismatch ?? "missing"), x, y + crop.h + 18);
          }
        }
        return canvas.toDataURL("image/png").split(",")[1];
      })()`);
    });
    const gridName = `plate-button-${width}.png`;
    writeFileSync(join(evidence, gridName), Buffer.from(factorial, "base64"));
    hashes[gridName] = sha256(readFileSync(join(evidence, gridName)));
    console.log("plate", width);
  }

  for (const [width, height] of widths) {
    for (const row of selected) {
      if (!row.links) continue;
      const pack = rendered[row.stem][width];
      const declared = pack.drawn.facts.links.map((link) => link.destination);
      for (const [mode, html] of [["authored-captions", pack.drawn.html], ["equal-captions", pack.shared.html]]) {
        const key = row.stem + ":" + width + ":" + mode;
        try {
          requests.length = 0;
          recordRequests = true;
          const local = await session(width, height, async (sessionId) => {
            await open(sessionId, `${origin}/harness.html`);
            return evaluate(sessionId, `(async () => {
              const beforeTop = history.length;
              const frame = document.querySelector("#card");
              frame.style.width = ${JSON.stringify(width + "px")};
              frame.style.height = ${JSON.stringify(height + "px")};
              const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
              frame.srcdoc = ${JSON.stringify(html)};
              await ready;
              const view = frame.contentDocument;
              const frameHistory = frame.contentWindow.history;
              const beforeFrame = frameHistory.length;
              const stack = [{ destination: null, arguments: null }];
              const steps = [];
              for (const link of view.querySelectorAll("a")) {
                link.addEventListener("click", (event) => {
                  event.preventDefault();
                  const destination = link.getAttribute("data-destination");
                  const raw = link.getAttribute("data-arguments");
                  const args = raw ? JSON.parse(raw) : null;
                  stack.push({ destination, arguments: args });
                  steps.push({ op: "dispatch", text: (link.textContent || "").trim(), destination, arguments: args, depth: stack.length, href: link.getAttribute("href") });
                });
                link.click();
              }
              stack.pop();
              steps.push({ op: "back", destination: stack.at(-1).destination, arguments: stack.at(-1).arguments, depth: stack.length });
              return {
                steps,
                stack,
                historyBefore: { top: beforeTop, frame: beforeFrame },
                historyAfter: { top: history.length, frame: frameHistory.length },
                resources: performance.getEntriesByType("resource").map((entry) => entry.name),
              };
            })()`);
          });
          const historyHost = await session(width, height, async (sessionId) => {
            await open(sessionId, `${origin}/history.html`);
            return evaluate(sessionId, `(async () => {
              const declared = ${JSON.stringify(pack.drawn.facts.links.map((link) => ({ destination: link.destination, arguments: link.arguments })))};
              const before = { length: history.length, state: history.state, href: location.href };
              const steps = [];
              for (const item of declared) {
                history.pushState({ destination: item.destination, arguments: item.arguments, via: "history" }, "", location.href);
                steps.push({ op: "push", length: history.length, state: history.state, href: location.href });
              }
              const waited = new Promise((resolve) => addEventListener("popstate", () => resolve("pop"), { once: true }));
              history.back();
              const signal = await Promise.race([
                waited,
                new Promise((resolve) => setTimeout(() => resolve("timeout"), 1000)),
              ]);
              steps.push({ op: "back", signal, length: history.length, state: history.state, href: location.href });
              return { before, steps, resources: performance.getEntriesByType("resource").map((entry) => entry.name) };
            })()`);
          });
          recordRequests = false;
          const urls = [...requests, ...(local.resources || []), ...(historyHost.resources || [])];
          observations.requests.push(...urls);
          const dispatched = local.steps.filter((step) => step.op === "dispatch").map((step) => step.destination);
          const texts = local.steps.filter((step) => step.op === "dispatch").map((step) => step.text);
          const historyStates = (historyHost.steps || []).map((step) => step.state?.destination ?? null);
          observations.behavior[key] = {
            declared,
            localSimulation: local,
            browserHistory: historyHost,
            localDispatched: dispatched,
            historyStates,
            localHistoryUnchanged: local.historyBefore.top === local.historyAfter.top && local.historyBefore.frame === local.historyAfter.frame,
            captionsEqual: new Set(texts).size === 1,
            destinationsDiffer: new Set(declared).size > 1,
            captionsEqualDestinationsDiffer: new Set(texts).size === 1 && new Set(dispatched).size > 1,
            declaredMatched: JSON.stringify(dispatched) === JSON.stringify(declared),
            hrefsAbsent: local.steps.filter((step) => step.op === "dispatch").every((step) => step.href === null),
            destinationRequests: destinationRequests(urls, declared),
          };
          console.log("behavior", key, observations.behavior[key].declaredMatched, observations.behavior[key].destinationRequests.length);
        } catch (error) {
          recordRequests = false;
          errors.push("behavior " + key + " " + error.message);
          console.log("error", key, error.message);
        }
      }
    }
  }

  function brief(reading) {
    if (!reading) return null;
    const pick = (item) => ({
      text: item.text, disabled: item.disabled, attrDisabled: item.attrDisabled, href: item.href,
      destination: item.destination, rect: item.rect,
      fontSize: item.style?.fontSize, fontFamily: item.style?.fontFamily,
      marginRight: item.style?.marginRight, marginLeft: item.style?.marginLeft,
      color: item.style?.color, backgroundColor: item.style?.backgroundColor,
      textDecorationLine: item.style?.textDecorationLine,
      borderTopWidth: item.style?.borderTopWidth, paddingTop: item.style?.paddingTop, paddingLeft: item.style?.paddingLeft,
      display: item.style?.display, opacity: item.style?.opacity,
    });
    return { buttons: (reading.buttons || []).map(pick), links: (reading.links || []).map(pick), supportsDisagreements: reading.supportsDisagreements || [] };
  }
  function mismatch(metric, name) {
    return metric?.whole?.[name]?.mismatch ?? null;
  }

  const rows = selected.map((row) => {
    const item = {
      stem: row.stem,
      controls: row.facts.controls,
      links: row.facts.links,
      losses: rendered[row.stem][390].drawn.losses,
      recovered: rendered[row.stem][390].drawn.recovered,
      widths: {},
    };
    for (const [width] of widths) {
      const seen = observations.rows[row.stem]?.[String(width)] || { arms: {} };
      const metric = metrics[row.stem + ":" + width] || {};
      const clicks = Object.fromEntries(Object.entries(seen.arms).map(([name, arm]) => [name, arm?.activation?.clicks ?? null]));
      const counts = {
        repeat: mismatch(metric, "repeat"),
        neutralRepeat: mismatch(metric, "neutralRepeat"),
        stock: mismatch(metric, "stock"),
        neutral: mismatch(metric, "neutral"),
        negative: mismatch(metric, "negative"),
        uaDisabled: mismatch(metric, "uaDisabled"),
        uaEnabled: mismatch(metric, "uaEnabled"),
        inheritDisabled: mismatch(metric, "inheritDisabled"),
        inheritEnabled: mismatch(metric, "inheritEnabled"),
        uaEnabledVsNegative: mismatch(metric, "uaEnabledVsNegative"),
        inheritEnabledVsStock: mismatch(metric, "inheritEnabledVsStock"),
        neutralVsUaDisabled: mismatch(metric, "neutralVsUaDisabled"),
      };
      const behavior = Object.fromEntries(Object.entries(observations.behavior).filter(([key]) => key.startsWith(row.stem + ":" + width + ":")));
      const equal = behavior[row.stem + ":" + width + ":equal-captions"] || null;
      item.widths[width] = {
        geometry: Object.fromEntries(Object.entries(seen.arms).map(([name, arm]) => [name, brief(arm?.reading)])),
        clicks,
        unresolved: seen.arms.stock?.unresolved || null,
        inheritRule: seen.arms.stock?.inheritRule || null,
        counts,
        nonblank: metric.nonblank || null,
        size: metric.size || null,
        behavior,
        causes: row.controls
          ? [...interpretButton({ ...counts, neutralRepeat: counts.neutralRepeat }), interpretClicks({
            chrome: clicks.chrome, neutral: clicks.neutral, uaDisabled: clicks["ua-disabled"], inheritDisabled: clicks["inherit-disabled"],
            negative: clicks.negative, uaEnabled: clicks["ua-enabled"], inheritEnabled: clicks["inherit-enabled"], stock: clicks.stock,
          })]
          : interpretLink(counts, equal && {
            localDispatched: equal.localDispatched,
            historyStates: equal.historyStates,
            localHistoryUnchanged: equal.localHistoryUnchanged,
            destinationRequests: equal.destinationRequests,
            captionsEqualDestinationsDiffer: equal.captionsEqualDestinationsDiffer,
          }),
      };
    }
    return item;
  });

  const report = {
    method: {
      vm: process.env.WAL_VM || null,
      chrome: version.Browser,
      node: process.version,
      widths,
      crop,
      channelDelta,
      measurementFrame: MEASUREMENT_FRAME,
      product: "apps/canvas/src/features/model/modelDocument.ts drawModel via bundle.js",
      reference: "frozen oracle html, two fresh targets",
      construction: "typed label/enabled and destination/argument facts, measurement frame, physical margin text, UA hyperlink underline. No computed style was read while building HTML.",
      bundleSha256: sha256(readFileSync(bundlePath)),
    },
    provenance,
    rows,
    errors,
    hashes,
  };
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  console.log("wrote", join(evidence, "results.json"), "errors", errors.length);
  socket.close();
} catch (error) {
  errors.push(String(error && error.stack || error));
  writeFileSync(join(evidence, "fatal.json"), JSON.stringify({ errors, message: String(error && error.stack || error) }, null, 2));
  console.log("fatal", error);
} finally {
  try { browser.kill("SIGKILL"); } catch {}
  server.close();
  try { rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 }); }
  catch (error) { console.log("profile cleanup", error.message); }
}

if (errors.length) process.exitCode = 1;
