// One lane, one workload, widths in order. Disposable fixture files are restored.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { performance } from "node:perf_hooks";
import { chromium } from "playwright-core";

const cfg = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const project = path.resolve(cfg.project);
const binary = cfg.binary;
const lane = cfg.lane;
const deadline = cfg.deadline ?? 7000;
const out = path.resolve(cfg.out);
const forbidden = ["/home/user/dui", "/home/user/astro-paper", "/home/user/h3-invalidation-paired/checkout"];
if (forbidden.some((root) => project === root || project.startsWith(root + "/"))) {
  throw new Error(`refusing to edit donor path ${project}`);
}
fs.mkdirSync(out, { recursive: true });
const home = path.join(out, "home");
fs.mkdirSync(home, { recursive: true });

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function strip(value) {
  if (Array.isArray(value)) return value.map(strip);
  if (value && typeof value === "object") {
    const out = {};
    for (const key of Object.keys(value)) {
      const next = strip(value[key]);
      const emptyObject = next && typeof next === "object" && !Array.isArray(next) && Object.keys(next).length === 0;
      if (next == null || (Array.isArray(next) && next.length === 0) || emptyObject) continue;
      out[key] = next;
    }
    return out;
  }
  return value;
}

function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}

function modelHash(model) {
  return sha256(Buffer.from(JSON.stringify(canon(strip(model)))));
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
  return {
    output: parsed.output,
    hash: modelHash(JSON.parse(bytes.toString("utf8"))),
    fileSha256: sha256(bytes),
    bytes: bytes.length,
  };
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

const binarySha256 = sha256(fs.readFileSync(binary));
const env = {
  ...process.env,
  HOME: home,
  DUI_CHROMIUM: "/unavailable",
  DUI_HOT_TIMING: "1",
  DUI_INVALIDATION_LANE: lane,
};
const mapped = mapProject("base");
const baselineState = path.join(mapped.output, "astro-source-state.json");
const savedState = path.join(out, "baseline-source-state.json");
if (fs.existsSync(baselineState)) fs.copyFileSync(baselineState, savedState);

function freshModel() {
  if (process.env.ASTRO_MODEL && fs.existsSync(savedState)) {
    const raw = execFileSync(process.execPath, [process.env.ASTRO_MODEL, project, savedState], {
      encoding: "utf8",
      maxBuffer: 512 * 1024 * 1024,
    });
    const model = JSON.parse(raw).model;
    return { hash: modelHash(model), kind: "astro-source-state", model };
  }
  const mappedEdit = mapProject("fresh");
  const model = JSON.parse(fs.readFileSync(path.join(mappedEdit.output, "source-model.json"), "utf8"));
  return { hash: mappedEdit.hash, kind: "dui-map", fileSha256: mappedEdit.fileSha256, model };
}

function modelDiff(left, right, prefix, found) {
  if (!left || !right || found.length >= 12) return;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
      const label = (item) =>
        item && typeof item === "object" ? String(item.message || item.code || item.id || "").slice(0, 120) : String(item).slice(0, 80);
      const freshLabels = Array.isArray(left) ? left.map(label) : [];
      const watcherLabels = Array.isArray(right) ? right.map(label) : [];
      found.push({
        path: prefix,
        left: freshLabels.length,
        right: watcherLabels.length,
        onlyFresh: freshLabels.filter((item) => !watcherLabels.includes(item)).slice(0, 8),
        onlyWatcher: watcherLabels.filter((item) => !freshLabels.includes(item)).slice(0, 8),
      });
      return;
    }
    left.forEach((item, index) => modelDiff(item, right[index], `${prefix}[${index}]`, found));
    return;
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    const keys = [...new Set([...Object.keys(left), ...Object.keys(right)])].sort();
    for (const key of keys) modelDiff(left[key], right[key], `${prefix}.${key}`, found);
    return;
  }
  if (left !== right) found.push({ path: prefix, left: String(left).slice(0, 80), right: String(right).slice(0, 80) });
}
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
    const heading = shadow?.querySelector("h1, h2");
    const text = shadow?.textContent ?? "";
    let hash = 2166136261;
    const markup = shadow?.innerHTML ?? "";
    for (let i = 0; i < markup.length; i += 1) {
      hash ^= markup.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    const identity =
      card?.closest("[data-id]")?.getAttribute("data-id") ??
      card?.getAttribute("data-id") ??
      card?.dataset.screenId ??
      card?.getAttribute("title") ??
      "";
    return {
      id: identity,
      selected: Boolean(
        card?.classList.contains("selected") ||
          card?.dataset.selected === "true" ||
          card?.closest(".selected, [data-selected=true]"),
      ),
      markupHash: (hash >>> 0).toString(16),
      headingText: heading?.textContent ?? "",
      headingColor: heading ? getComputedStyle(heading).color : "",
      textHead: text.slice(0, 500),
      textTail: text.slice(-240),
    };
  });
}

const rows = [];
let browser;
let chromeVersion = "unknown";
let failure = null;
try {
  let url;
  for (let i = 0; i < 400 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error(`serve URL missing: ${stdout.slice(-400)}`);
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
    await page.waitForFunction(() => window.__wire.some((event) => event.ready), null, { timeout: 180000 });
    await page.waitForFunction(
      () => [...document.querySelectorAll(".approximate-model-content")].some((host) => host.shadowRoot?.textContent),
      null,
      { timeout: 180000 },
    );
    await page.evaluate((screenId) => {
      const cards = [...document.querySelectorAll(".screen-card, [data-screen-id], .mobile-deck-card")];
      const card = cards.find((node) => {
        const identity =
          node.closest("[data-id]")?.getAttribute("data-id") ??
          node.getAttribute("data-screen-id") ??
          node.getAttribute("data-id") ??
          "";
        return identity === screenId || node.classList.contains("selected") || node.dataset.selected === "true";
      });
      card?.scrollIntoView({ block: "center", inline: "center" });
    }, screen);
    await sleep(200);
    const mounted = await page.evaluate(readCards);
    const display = cfg.display ?? "";
    const selected = mounted.filter((card) => card.selected || card.id === screen);
    const showsDisplay = (card) =>
      card.headingText.includes(display) || card.textHead.includes(display) || card.textTail.includes(display);
    const displayBefore = selected.some(showsDisplay);
    if (!displayBefore) {
      await page.screenshot({ path: path.join(out, `missing-display-${width}.png`) });
      throw new Error(
        `selected card does not show ${JSON.stringify(display)} at ${width}. selected=${selected.length} cards=${mounted.map((card) => `${card.id}:${card.selected}`).join(",")}`,
      );
    }
    const samples = [];
    const edits = cfg.edits ?? [];
    for (let index = 0; index < edits.length; index += 1) {
      const edit = edits[index];
      const markerText = edit.trace ? `Trace ${width} ${String(index + 1).padStart(2, "0")}` : (edit.marker ?? null);
      const needle = edit.needle;
      const replacement = edit.trace
        ? String(edit.replacement ?? "{marker}").replaceAll("{marker}", markerText)
        : edit.replacement;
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
        ({ marker, timeout, color, screen: screenId }) => {
          window.__duiRendered = [];
          window.__result = null;
          const hosts = () =>
            [...document.querySelectorAll(".approximate-model-content")]
              .map((host) => [host, host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")])
              .filter(([host, card]) => host.shadowRoot && card);
          const selectedHosts = () =>
            hosts().filter(([, card]) => {
              const identity =
                card.closest("[data-id]")?.getAttribute("data-id") ??
                card.getAttribute("data-id") ??
                card.dataset.screenId ??
                "";
              return identity === screenId || card.classList.contains("selected") || card.dataset.selected === "true";
            });
          const hit = () => {
            for (const [host, card] of selectedHosts()) {
              const root = host.shadowRoot;
              if (marker) {
                const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
                for (let node = walker.nextNode(); node; node = walker.nextNode()) {
                  const found = node.data.indexOf(marker);
                  if (found < 0 || node.parentElement?.tagName === "STYLE") continue;
                  const range = document.createRange();
                  range.setStart(node, found);
                  range.setEnd(node, found + marker.length);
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
                const painted = [...root.querySelectorAll("h1, h2, span, p, a")];
                for (const element of painted) {
                  const paint = getComputedStyle(element).color;
                  if (paint === color || (element.getAttribute("style") || "").includes(color)) {
                    const rect = element.getBoundingClientRect();
                    if (rect.width > 0 && rect.height > 0) return true;
                  }
                }
                if (heading && root.innerHTML.includes(color)) {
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
          for (const [host] of selectedHosts()) {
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
        .waitForFunction(() => window.__result, null, { timeout: deadline + 4000, polling: 10 })
        .then((handle) => handle.jsonValue());
      const after = await page.evaluate(readCards);
      const wire = await page.evaluate(() => window.__wire.filter((event) => event.kind === "patch").at(-1) ?? null);
      const tail = traces.slice(logStart);
      const invalidation = [...tail].reverse().find((event) => event.kind === "invalidation-set") ?? null;
      const editTrace = tail.find((event) => event.kind === "hot-edit") ?? null;
      let fresh = null;
      let watcher = null;
      try {
        fresh = freshModel();
        if (wire) {
          const snapshotUrl = new URL(await page.evaluate(() => window.__modelUrl));
          for (const key of [...snapshotUrl.searchParams.keys()]) {
            if (key !== "run") snapshotUrl.searchParams.delete(key);
          }
          const snapshot = await fetch(snapshotUrl).then((response) => response.json());
          if (snapshot.model) {
            watcher = { hash: modelHash(snapshot.model), revision: snapshot.revision, model: snapshot.model };
          }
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
      const showed = Boolean(result.visible);
      samples.push({
        id: edit.id,
        index: index + 1,
        first: index === 0,
        file: edit.file,
        marker: markerText,
        visible: showed,
        totalMs: showed ? result.paint - write : null,
        saveToDomMs: showed ? result.dom - write : null,
        renders: result.renders ?? [],
        uniqueRenders: [...new Set(result.renders ?? [])],
        mountedBefore: before.map((card) => card.id),
        changedCards,
        wire,
        invalidation,
        parsedFiles: editTrace?.parsedFiles?.length ?? null,
        extractMs: editTrace?.extractionMs ?? null,
        modelDiff:
          fresh?.hash && watcher?.hash && fresh.hash !== watcher.hash && fresh.model && watcher.model
            ? (modelDiff(strip(fresh.model), strip(watcher.model), "", (fresh.diff = [])), fresh.diff)
            : [],
        freshHash: fresh?.hash ?? null,
        freshKind: fresh?.kind ?? null,
        freshFileSha256: fresh?.fileSha256 ?? null,
        freshError: fresh?.error ?? null,
        watcherHash: watcher?.hash ?? null,
        modelAgrees: Boolean(fresh?.hash && watcher?.hash && fresh.hash === watcher.hash),
        within66: showed && result.paint - write <= 66,
      });
      await sleep(150);
    }
    await page.screenshot({ path: path.join(out, `visible-${width}.png`) });
    rows.push({ width, height, displayBefore, mounted: mounted.map((card) => ({ id: card.id, selected: card.selected })), samples });
    await page.close();
    restoreAll();
    await sleep(300);
  }
} catch (error) {
  failure = String(error && error.stack ? error.stack : error);
} finally {
  restoreAll();
  await browser?.close();
  server.kill();
}

const summary = {
  role: "invalidation-workloads-run",
  workload: cfg.workload,
  lane,
  project,
  revision: cfg.revision,
  screen: cfg.screen ?? "route:/",
  deadlineMs: deadline,
  population: cfg.population ?? "historical-text",
  binarySha256,
  expectedBinarySha256: cfg.expectedBinarySha256 ?? null,
  binaryAgrees: binarySha256 === cfg.expectedBinarySha256,
  baseModelHash: mapped.hash,
  baseFileSha256: mapped.fileSha256,
  baseModelBytes: mapped.bytes,
  archiveSha256: cfg.archiveSha256 ?? null,
  archiveShaAgrees: Boolean(cfg.archiveSha256) && mapped.fileSha256 === cfg.archiveSha256,
  chrome: chromeVersion,
  failure,
  rows,
};
fs.writeFileSync(path.join(out, "result.json"), `${JSON.stringify(summary, null, 2)}\n`);
const line = {
  lane,
  workload: cfg.workload,
  out,
  failure,
  rows: rows.map((row) => ({
    width: row.width,
    n: row.samples.length,
    visible: row.samples.filter((sample) => sample.visible).length,
    agrees: row.samples.filter((sample) => sample.modelAgrees).length,
  })),
};
console.log(JSON.stringify(line));
if (failure) process.exit(1);
