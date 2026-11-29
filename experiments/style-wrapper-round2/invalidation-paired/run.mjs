// Same-machine full / route / neutral invalidation. Disposable project copies only.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { chromium } from "playwright-core";

const cfg = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const project = path.resolve(cfg.project);
const binary = cfg.binary;
const lane = cfg.lane;
const deadline = cfg.deadline ?? 7000;
const out = path.resolve(cfg.out);
fs.mkdirSync(out, { recursive: true });
const home = path.join(out, "home");
fs.mkdirSync(home, { recursive: true });

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}

function modelHash(model) {
  return sha256(Buffer.from(JSON.stringify(canon(model))));
}

function mapProject(label) {
  const raw = execFileSync(binary, ["map", project, ...(cfg.mapArgs ?? [])], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable" },
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
  });
  const parsed = JSON.parse(raw);
  const modelPath = path.join(parsed.output, "source-model.json");
  const bytes = fs.readFileSync(modelPath);
  const saved = path.join(out, "maps", `${label}.json`);
  fs.mkdirSync(path.dirname(saved), { recursive: true });
  fs.writeFileSync(saved, bytes);
  return { output: parsed.output, hash: modelHash(JSON.parse(bytes.toString("utf8"))), bytes: bytes.length };
}

const originals = new Map();
function remember(file) {
  const abs = path.join(project, file);
  if (!originals.has(abs)) originals.set(abs, fs.readFileSync(abs));
  return abs;
}
function restoreAll() {
  for (const [abs, bytes] of originals) fs.writeFileSync(abs, bytes);
}

const env = {
  ...process.env,
  HOME: home,
  DUI_CHROMIUM: "/unavailable",
  DUI_HOT_TIMING: "1",
  DUI_INVALIDATION_LANE: lane,
};
const mapped = mapProject("base");
const server = spawn(binary, ["serve", mapped.output], {
  env,
  stdio: ["ignore", "pipe", "pipe"],
});
let logs = "";
let stdout = "";
const traces = [];
server.stderr.on("data", (chunk) => {
  logs += chunk;
  let endl;
  while ((endl = logs.indexOf("\n")) >= 0) {
    const line = logs.slice(0, endl);
    logs = logs.slice(endl + 1);
    try {
      const event = JSON.parse(line);
      if (event.kind) traces.push(event);
    } catch {
      /* server diagnostics are not all JSON */
    }
  }
});
server.stdout.on("data", (chunk) => {
  stdout += chunk;
});
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function readCards() {
  return [...document.querySelectorAll(".approximate-model-content")].map((host) => {
    const card = host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card");
    const shadow = host.shadowRoot;
    const heading = shadow?.querySelector("h1");
    const text = shadow?.textContent ?? "";
    let hash = 2166136261;
    const markup = shadow?.innerHTML ?? "";
    for (let i = 0; i < markup.length; i += 1) {
      hash ^= markup.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    return {
      id: card?.getAttribute("data-id") ?? card?.dataset.screenId ?? card?.getAttribute("title") ?? "",
      markupHash: (hash >>> 0).toString(16),
      headingText: heading?.textContent ?? "",
      headingColor: heading ? getComputedStyle(heading).color : "",
      textTail: text.slice(-180),
    };
  });
}

const rows = [];
let browser;
let chromeVersion = "unknown";
try {
  let url;
  for (let i = 0; i < 200 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error("serve URL missing");
  browser = await chromium.launch({
    executablePath: "/usr/bin/google-chrome",
    args: ["--no-sandbox", "--disable-dev-shm-usage"],
  });
  chromeVersion = await browser.version();
  const screen = cfg.screen ?? "route:/";
  for (const width of cfg.widths ?? [1440, 390]) {
    const height = width === 390 ? 844 : 920;
    const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    await page.addInitScript(() => {
      const native = Response.prototype.json;
      Response.prototype.json = async function json(...args) {
        if (!this.url.includes("/api/source-model")) return native.apply(this, args);
        window.__modelUrl = this.url;
        const text = await this.text();
        const start = performance.now();
        const doc = JSON.parse(text);
        const parsed = performance.now();
        if (doc.kind === "patch" || doc.watch?.status === "ready") {
          window.__wire.push({
            revision: doc.revision,
            kind: doc.kind,
            parseMs: parsed - start,
            parseEnd: performance.timeOrigin + parsed,
            ready: doc.watch?.status === "ready",
            lane: doc.patch?.invalidationLane ?? null,
            affectedScreens: doc.patch?.affectedScreens ?? [],
            affectedComponents: doc.patch?.affectedComponents ?? [],
          });
        }
        if (window.__wire.length > 80) window.__wire.shift();
        return doc;
      };
      window.__wire = [];
    });
    const target = new URL(url);
    target.searchParams.set("view", "overview");
    target.searchParams.set("screen", screen);
    target.searchParams.set("width", String(width));
    target.searchParams.set("height", String(height));
    await page.goto(String(target));
    await page.waitForFunction(() => window.__wire.some((event) => event.ready), null, { timeout: 30000 });
    await page.waitForFunction(
      () => [...document.querySelectorAll(".approximate-model-content")].some((host) => host.shadowRoot?.textContent),
      null,
      { timeout: 30000 },
    );
    await page.evaluate(readCards);
    const samples = [];
    const edits = cfg.edits ?? [];
    for (let index = 0; index < edits.length; index += 1) {
      const edit = edits[index];
      const markerText = edit.trace ? `Trace ${width} ${String(index + 1).padStart(2, "0")}` : (edit.marker ?? null);
      const needle = edit.needle;
      const replacement = edit.trace ? markerText : edit.replacement;
      const abs = remember(edit.file);
      const original = fs.readFileSync(abs);
      const source = original.toString("utf8");
      if (source.split(needle).length - 1 !== 1) {
        throw new Error(`needle count for ${edit.id} in ${edit.file} is not 1`);
      }
      const next = source.replace(needle, replacement);
      const logStart = traces.length;
      const before = await page.evaluate(readCards);
      await page.evaluate(
        ({ marker, timeout, color, screen }) => {
          window.__duiRendered = [];
          window.__result = null;
          const hosts = () =>
            [...document.querySelectorAll(".approximate-model-content")]
              .map((host) => [host, host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")])
              .filter(([host, card]) => host.shadowRoot && card);
          const selected = () =>
            hosts().filter(([, card]) => {
              const identity = card.closest("[data-id]")?.getAttribute("data-id") ?? card.dataset.screenId ?? "";
              return identity === screen || card.classList.contains("selected") || card.dataset.selected === "true";
            });
          const hit = () => {
            for (const [host, card] of selected()) {
              const root = host.shadowRoot;
              if (marker) {
                const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
                for (let node = walker.nextNode(); node; node = walker.nextNode()) {
                  const index = node.data.indexOf(marker);
                  if (index < 0 || node.parentElement?.tagName === "STYLE") continue;
                  const range = document.createRange();
                  range.setStart(node, index);
                  range.setEnd(node, index + marker.length);
                  const rect = range.getBoundingClientRect();
                  if (!(rect.width > 0 && rect.height > 0)) continue;
                  const x = rect.x + rect.width * 0.5;
                  const y = rect.y + rect.height * 0.5;
                  const top = document.elementFromPoint(x, y);
                  if (x >= 0 && y >= 0 && x < innerWidth && y < innerHeight && top && card.contains(top)) return true;
                }
              }
              if (color) {
                const heading = root.querySelector("h1");
                if (!heading) continue;
                const paint = getComputedStyle(heading).color;
                if (paint === color || root.innerHTML.includes(color)) {
                  const rect = heading.getBoundingClientRect();
                  if (rect.width > 0 && rect.height > 0) return true;
                }
              }
            }
            return false;
          };
          let done = false;
          const observers = [];
          const finish = () => observers.forEach((observer) => observer.disconnect());
          const check = () => {
            if (done || !hit()) return;
            done = true;
            finish();
            const dom = performance.timeOrigin + performance.now();
            requestAnimationFrame(() =>
              requestAnimationFrame(() => {
                window.__result = {
                  dom,
                  paint: performance.timeOrigin + performance.now(),
                  visible: hit(),
                  renders: [...(window.__duiRendered ?? [])],
                };
              }),
            );
          };
          for (const [host] of selected()) {
            const observer = new MutationObserver(check);
            observer.observe(host.shadowRoot, {
              subtree: true,
              childList: true,
              characterData: true,
              attributes: true,
            });
            observers.push(observer);
          }
          const tick = () => {
            if (!done) {
              check();
              requestAnimationFrame(tick);
            }
          };
          requestAnimationFrame(tick);
          setTimeout(() => {
            if (!done) {
              done = true;
              finish();
              window.__result = { visible: false, renders: [...(window.__duiRendered ?? [])] };
            }
          }, timeout);
        },
        { marker: markerText, timeout: deadline, color: edit.color ?? null, screen },
      );
      fs.writeFileSync(abs, next);
      const write = performance.timeOrigin + performance.now();
      const result = await page
        .waitForFunction(() => window.__result, null, { timeout: deadline + 3000, polling: 10 })
        .then((handle) => handle.jsonValue());
      const after = await page.evaluate(readCards);
      const wire = await page.evaluate(() => window.__wire.filter((event) => event.kind === "patch").at(-1) ?? null);
      const tail = traces.slice(logStart);
      const invalidation = [...tail].reverse().find((event) => event.kind === "invalidation-set") ?? null;
      const editTrace = tail.find((event) => event.kind === "hot-edit") ?? null;
      let fresh = null;
      let watcher = null;
      try {
        fresh = mapProject(`${width}-${edit.id}`);
        if (wire) {
          const snapshotUrl = new URL(await page.evaluate(() => window.__modelUrl));
          for (const key of [...snapshotUrl.searchParams.keys()]) {
            if (key !== "run") snapshotUrl.searchParams.delete(key);
          }
          const snapshot = await fetch(snapshotUrl).then((response) => response.json());
          if (snapshot.model) watcher = { hash: modelHash(snapshot.model), revision: snapshot.revision };
        }
      } catch (error) {
        fresh = { error: String(error) };
      }
      fs.writeFileSync(abs, original);
      const changedCards = before
        .map((card, cardIndex) => ({ before: card, after: after[cardIndex] }))
        .filter(({ before: left, after: right }) => {
          if (!right) return true;
          return (
            left.markupHash !== right.markupHash ||
            left.headingText !== right.headingText ||
            left.headingColor !== right.headingColor
          );
        })
        .map(({ before: left, after: right }) => ({
          id: left.id,
          headingText: right?.headingText ?? "",
          headingColor: right?.headingColor ?? "",
        }));
      samples.push({
        id: edit.id,
        index: index + 1,
        first: index === 0,
        file: edit.file,
        visible: Boolean(result.visible),
        totalMs: result.visible ? result.paint - write : null,
        saveToDomMs: result.visible ? result.dom - write : null,
        renders: result.renders ?? [],
        uniqueRenders: [...new Set(result.renders ?? [])],
        mountedBefore: before.map((card) => card.id),
        changedCards,
        wire,
        invalidation,
        parsedFiles: editTrace?.parsedFiles?.length ?? null,
        extractMs: editTrace?.extractionMs ?? null,
        freshHash: fresh?.hash ?? null,
        freshError: fresh?.error ?? null,
        watcherHash: watcher?.hash ?? null,
        modelAgrees: Boolean(fresh?.hash && watcher?.hash && fresh.hash === watcher.hash),
        within66: Boolean(result.visible) && result.paint - write <= 66,
      });
      await sleep(150);
    }
    await page.screenshot({ path: path.join(out, `visible-${width}.png`) });
    rows.push({ width, height, samples });
    await page.close();
    restoreAll();
    await sleep(300);
  }
} finally {
  restoreAll();
  await browser?.close();
  server.kill();
}

const summary = {
  role: "invalidation-paired-run",
  lane,
  project,
  screen: cfg.screen ?? "route:/",
  deadlineMs: deadline,
  population: cfg.population ?? "historical-80",
  baseModelHash: mapped.hash,
  baseModelBytes: mapped.bytes,
  chrome: chromeVersion,
  rows,
};
fs.writeFileSync(path.join(out, "result.json"), `${JSON.stringify(summary, null, 2)}\n`);
console.log(JSON.stringify({ lane, out, rows: rows.map((row) => ({ width: row.width, n: row.samples.length, visible: row.samples.filter((sample) => sample.visible).length })) }));
