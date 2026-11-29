// Clock the three style lanes with the validated visibility observer.
// Pixel screenshots are timed after the clock and are not added to totalMs.
// Unresolved samples stay null. This file does not edit historical results.
import { spawn, execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const out = path.resolve(process.env.OUT ?? "/home/user/h3-paint-control/cohort");
const binary = process.env.BIN ?? "/home/user/h3-invalidation-paired/target/release/dui";
const project = path.resolve(process.env.PROJECT ?? "/home/user/h3-invalidation-paired/checkout/site");
const chromePath = process.env.CHROME ?? "/usr/bin/google-chrome";
const observerPath = path.resolve(process.env.OBSERVER ?? new URL("./observer.mjs", import.meta.url).pathname);
const probePath = path.resolve(process.env.PROBES ?? new URL("./probes.json", import.meta.url).pathname);
const deadline = 7000;
const lanes = ["full", "route", "neutral"];
const files = ["index.html", "style.css", "examples.html"];

function sha256(file) {
  return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}

function pageTools() {
  function browserColor(value) {
    const probe = document.createElement("span");
    probe.style.color = value;
    probe.style.position = "absolute";
    probe.style.left = "-9999px";
    document.documentElement.appendChild(probe);
    const normalized = getComputedStyle(probe).color;
    probe.remove();
    return normalized;
  }

  function rows() {
    return [...document.querySelectorAll(".approximate-model-content")]
      .map((host) => ({ host, card: host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card"), heading: host.shadowRoot?.querySelector("h1") }))
      .filter((row) => row.heading && row.card);
  }

  function home() {
    const wanted = "Make the code the single source of truth";
    const visible = (heading) => {
      const rect = heading.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 && rect.bottom > 0 && rect.right > 0 && rect.top < innerHeight && rect.left < innerWidth;
    };
    const selected = (card) =>
      card.classList.contains("selected") || card.dataset.selected === "true" || Boolean(card.closest(".selected, .selected-screen"));
    const all = rows();
    return all.find((row) => row.heading.textContent.includes(wanted) && visible(row.heading) && selected(row.card))
      ?? all.find((row) => row.heading.textContent.includes(wanted) && visible(row.heading))
      ?? null;
  }

  function legacy(heading, card) {
    const rect = heading.getBoundingClientRect();
    const x = rect.left + rect.width * 0.5;
    const y = rect.top + rect.height * 0.5;
    const inView = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight && rect.width > 0 && rect.height > 0;
    const top = document.elementFromPoint(x, y);
    const root = heading.getRootNode();
    const inner = root instanceof ShadowRoot ? root.elementFromPoint(x, y) : null;
    const inside = Boolean(inner && (inner === heading || heading.contains(inner)));
    return Boolean(inView && top && card.contains(top) && inside);
  }

  function observed(host, elementId, text) {
    host.id = elementId;
    return duiVisibility.observeVisibility({
      targets: [{ id: elementId, text, host: `#${elementId}`, selector: `#${elementId}`, surface: "open-shadow", presence: "shadow-textContent" }],
    }).targets[0];
  }

  function colorReady(wanted) {
    const row = home();
    if (!row) return { ok: false, reason: "home-missing" };
    const color = getComputedStyle(row.heading).color;
    const legacyPasses = legacy(row.heading, row.card);
    if (color !== wanted) return { ok: false, reason: "color-not-seen", color, legacyPasses };
    const target = observed(row.host, "paint-control-host", row.heading.textContent);
    return {
      ok: target.readableTarget === true,
      reason: target.readableTarget === true ? null : target.readability,
      color,
      legacyPasses,
      readableTarget: target.readableTarget,
      hitTestCandidate: target.hitTestCandidate,
      readability: target.readability,
    };
  }

  function unrelatedReady(sentinel, before) {
    const row = home();
    if (!row) return { ok: false, reason: "home-missing" };
    const color = getComputedStyle(row.heading).color;
    const text = row.heading.textContent;
    const homeStable = text === before.text && color === before.color;
    const legacyPasses = legacy(row.heading, row.card);
    if (!homeStable) return { ok: false, reason: "home-moved", homeStable, color, legacyPasses };
    const targetRow = rows().find((candidate) => candidate.host !== row.host && (candidate.host.shadowRoot?.textContent ?? "").includes(sentinel));
    if (!targetRow) return { ok: false, reason: "sentinel-absent", homeStable, color, legacyPasses };
    const target = observed(targetRow.host, "paint-control-target", sentinel);
    return {
      ok: target.readableTarget === true,
      reason: target.readableTarget === true ? null : target.readability,
      color,
      homeStable,
      legacyPasses,
      readableTarget: target.readableTarget,
      hitTestCandidate: target.hitTestCandidate,
      readability: target.readability,
      geometricFraction: target.geometricFraction,
      scrolledVisibility: target.scrolledVisibility,
    };
  }

  function watch(args) {
    window.__result = null;
    window.__armed = false;
    window.__duiRendered = [];
    let done = false;
    let last = null;
    const evaluate = () => (args.mode === "color" ? colorReady(args.wanted) : unrelatedReady(args.sentinel, args.before));
    const check = () => {
      if (!window.__armed || done) return;
      const state = evaluate();
      last = state;
      if (!state.ok) return;
      done = true;
      const dom = performance.timeOrigin + performance.now();
      requestAnimationFrame(() => requestAnimationFrame(() => {
        const still = evaluate();
        window.__result = {
          dom,
          paint: performance.timeOrigin + performance.now(),
          visible: still.ok === true,
          state: still,
          renders: [...(window.__duiRendered ?? [])],
          timeClass: still.ok ? "measured" : "unresolved",
        };
      }));
    };
    const tick = () => {
      if (!done) {
        check();
        requestAnimationFrame(tick);
      }
    };
    requestAnimationFrame(tick);
    setTimeout(() => {
      if (done) return;
      done = true;
      window.__result = { dom: null, paint: null, visible: false, state: last, renders: [...(window.__duiRendered ?? [])], timeClass: "unresolved" };
    }, args.timeout);
  }

  function readHome() {
    const row = home();
    if (!row) return null;
    return { text: row.heading.textContent, color: getComputedStyle(row.heading).color };
  }

  return { browserColor, watch, readHome, colorReady };
}

function nearestP95(values) {
  if (values.length === 0) return null;
  const ordered = [...values].sort((a, b) => a - b);
  return ordered[Math.ceil(0.95 * ordered.length) - 1];
}

function median(values) {
  if (values.length === 0) return null;
  const ordered = [...values].sort((a, b) => a - b);
  const mid = Math.floor(ordered.length / 2);
  if (ordered.length % 2) return ordered[mid];
  return (ordered[mid - 1] + ordered[mid]) / 2;
}

async function pixelOverhead(page, dir) {
  fs.mkdirSync(dir, { recursive: true });
  const clip = await page.evaluate(() => {
    const host = [...document.querySelectorAll(".approximate-model-content")].find((node) => node.shadowRoot?.querySelector("h1")?.textContent?.includes("single source of truth"));
    const heading = host?.shadowRoot?.querySelector("h1");
    if (!heading) return null;
    const rect = heading.getBoundingClientRect();
    const x = Math.max(0, Math.floor(rect.x));
    const y = Math.max(0, Math.floor(rect.y));
    const width = Math.min(innerWidth, Math.ceil(rect.right)) - x;
    const height = Math.min(innerHeight, Math.ceil(rect.bottom)) - y;
    if (width < 1 || height < 1) return null;
    return { x, y, width, height };
  });
  if (!clip) return { pixelAcquisitionMs: null, clip: null };
  const started = performance.now();
  await page.screenshot({ path: path.join(dir, `pixel-overhead-${clip.width}x${clip.height}.png`), clip, animations: "disabled" });
  return { pixelAcquisitionMs: performance.now() - started, clip };
}

async function runLane(chromium, lane, probes, observerSource, factorySource, originals) {
  const laneOut = path.join(out, lane);
  const home = path.join(laneOut, "home");
  fs.mkdirSync(home, { recursive: true });
  const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable", DUI_HOT_TIMING: "1", DUI_INVALIDATION_LANE: lane };
  const mapped = JSON.parse(execFileSync(binary, ["map", project], { env, encoding: "utf8", maxBuffer: 512 * 1024 * 1024 }));
  const server = spawn(binary, ["serve", mapped.output], { env, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  const traces = [];
  server.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  server.stderr.on("data", (chunk) => {
    stderr += chunk;
    let endl;
    while ((endl = stderr.indexOf("\n")) >= 0) {
      const line = stderr.slice(0, endl);
      stderr = stderr.slice(endl + 1);
      try {
        const event = JSON.parse(line);
        if (event.kind) traces.push(event);
      } catch {
        /* diagnostics are not all JSON */
      }
    }
  });
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  let browser;
  const widths = [];
  try {
    let url;
    for (let i = 0; i < 400 && !url; i += 1) {
      url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
      if (!url) await sleep(50);
    }
    if (!url) throw new Error(`serve URL missing for ${lane}`);
    browser = await chromium.launch({ executablePath: chromePath, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    for (const width of [1440, 390]) {
      const height = width === 390 ? 844 : 920;
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
      await page.emulateMedia({ reducedMotion: "reduce" });
      const target = new URL(url);
      target.searchParams.set("view", "overview");
      target.searchParams.set("screen", "route:/");
      target.searchParams.set("width", String(width));
      target.searchParams.set("height", String(height));
      await page.goto(String(target), { waitUntil: "domcontentloaded" });
      await page.waitForFunction(
        () => [...document.querySelectorAll(".approximate-model-content")].some((host) => host.shadowRoot?.querySelector("h1")),
        null,
        { timeout: 30000 },
      );
      await page.evaluate(() => document.fonts.ready);
      try {
        await page.addScriptTag({ content: observerSource });
      } catch {
        await page.evaluate((source) => { (0, eval)(source); }, observerSource);
      }
      const samples = [];
      for (let index = 0; index < probes.length; index += 1) {
        const probe = probes[index];
        const abs = path.join(project, probe.file);
        const source = fs.readFileSync(abs, "utf8");
        if (source.split(probe.needle).length - 1 !== 1) throw new Error(`needle count for ${probe.id} is not 1`);
        const mode = probe.expect === "mounted-home-unchanged" ? "unrelated" : "color";
        await page.evaluate((sourceText) => { window.__paintTools = (0, eval)(`(${sourceText})`)(); }, factorySource);
        const homeBefore = await page.evaluate(() => window.__paintTools.readHome());
        if (!homeBefore) throw new Error(`home heading missing at ${lane} ${width}`);
        const wanted = mode === "color" ? await page.evaluate((value) => window.__paintTools.browserColor(value), probe.sentinel) : null;
        const logStart = traces.length;
        await page.evaluate(
          ({ sourceText, args }) => { (0, eval)(`(${sourceText})`)().watch(args); },
          { sourceText: factorySource, args: { mode, wanted, sentinel: probe.sentinel, before: homeBefore, timeout: deadline } },
        );
        fs.writeFileSync(abs, source.replace(probe.needle, probe.replacement));
        const write = performance.timeOrigin + performance.now();
        await page.evaluate(() => { window.__armed = true; });
        const result = await page.waitForFunction(() => window.__result, null, { timeout: deadline + 3000, polling: 10 }).then((handle) => handle.jsonValue());
        const measured = result.visible === true && result.timeClass === "measured" && typeof result.paint === "number";
        const editTrace = traces.slice(logStart).find((event) => event.kind === "hot-edit") ?? null;
        samples.push({
          id: probe.id,
          index: index + 1,
          first: index === 0,
          width,
          lane,
          expect: probe.expect,
          timeClass: measured ? "measured" : "unresolved",
          totalMs: measured ? result.paint - write : null,
          saveToDomMs: measured ? result.dom - write : null,
          within66: measured ? result.paint - write <= 66 : false,
          visible: measured,
          reason: measured ? null : result.state?.reason ?? "no-observation",
          readableTarget: result.state?.readableTarget ?? null,
          hitTestCandidate: result.state?.hitTestCandidate ?? null,
          readability: result.state?.readability ?? null,
          legacyPasses: result.state?.legacyPasses ?? null,
          computedColor: result.state?.color ?? null,
          homeStable: result.state?.homeStable ?? null,
          geometricFraction: result.state?.geometricFraction ?? null,
          scrolledVisibility: result.state?.scrolledVisibility ?? null,
          renders: result.renders ?? [],
          uniqueRenders: [...new Set(result.renders ?? [])],
          extractMs: editTrace?.extractionMs ?? null,
          pixelAcquisitionMs: null,
        });
        fs.writeFileSync(abs, originals.get(probe.file));
        if (mode === "color") {
          await page.waitForFunction((color) => {
            const host = [...document.querySelectorAll(".approximate-model-content")].find((node) => node.shadowRoot?.querySelector("h1")?.textContent?.includes("single source of truth"));
            const heading = host?.shadowRoot?.querySelector("h1");
            return heading && getComputedStyle(heading).color === color;
          }, homeBefore.color, { timeout: 8000 }).catch(() => {});
        } else {
          await page.waitForFunction((needle) => ![...document.querySelectorAll(".approximate-model-content")].some((host) => (host.shadowRoot?.textContent ?? "").includes(needle)), probe.sentinel, { timeout: 8000 }).catch(() => {});
        }
        await sleep(150);
      }
      const overhead = await pixelOverhead(page, path.join(laneOut, String(width)));
      for (const sample of samples) sample.pixelAcquisitionMs = null;
      widths.push({ width, height, samples, pixelAcquisition: overhead });
      await page.close();
    }
  } finally {
    for (const [file, bytes] of originals) fs.writeFileSync(path.join(project, file), bytes);
    await browser?.close();
    server.kill();
  }
  return { lane, mapOutput: mapped.output, widths };
}

async function main() {
  const { chromium } = await import("playwright-core");
  const probes = JSON.parse(fs.readFileSync(probePath, "utf8")).probes;
  const observerSource = fs.readFileSync(observerPath, "utf8");
  const factorySource = pageTools.toString();
  const originals = new Map(files.map((file) => [file, fs.readFileSync(path.join(project, file))]));
  fs.mkdirSync(out, { recursive: true });
  const report = {
    role: "invalidation-paint-control-cohort",
    clock: {
      start: "Node performance.timeOrigin + performance.now() when writeFileSync returns",
      end: "the second requestAnimationFrame after the cheap edit condition and readableTarget === true are both true",
      colorCondition: "selected in-view home h1 computed color equals the browser-normalized sentinel",
      unrelatedCondition: "examples sentinel text has readableTarget true and the home heading text and color are unchanged",
      unresolved: "readableTarget null or false, offscreen geometry, a withheld paint stack, or a missed edit stays totalMs null",
      excludedFromClock: "screenshot encoding, fresh model extraction, and historical rows",
      observer: "experiments/app-native-benchmark/visibility/observer.mjs at 44e69f0067a142d111af61d7faa27ac08814e7cb",
      observerSha256: crypto.createHash("sha256").update(observerSource).digest("hex"),
    },
    binarySha256: sha256(binary),
    probeSha256: sha256(probePath),
    deadlineMs: deadline,
    lanes: [],
  };
  try {
    for (const lane of lanes) {
      report.lanes.push(await runLane(chromium, lane, probes, observerSource, factorySource, originals));
      fs.writeFileSync(path.join(out, "cohort.json"), `${JSON.stringify(report, null, 2)}\n`);
    }
  } finally {
    for (const [file, bytes] of originals) fs.writeFileSync(path.join(project, file), bytes);
  }
  report.restored = files.every((file) => fs.readFileSync(path.join(project, file)).equals(originals.get(file)));
  report.groups = report.lanes.map((lane) => ({
    lane: lane.lane,
    widths: lane.widths.map((row) => {
      const measured = row.samples.filter((sample) => sample.timeClass === "measured");
      const warm = measured.filter((sample) => !sample.first).map((sample) => sample.totalMs);
      const first = row.samples.find((sample) => sample.first);
      return {
        width: row.width,
        n: row.samples.length,
        measured: measured.length,
        unresolved: row.samples.filter((sample) => sample.timeClass === "unresolved").map((sample) => ({ id: sample.id, reason: sample.reason, readability: sample.readability })),
        within66: measured.filter((sample) => sample.within66).length,
        firstMs: first?.timeClass === "measured" ? first.totalMs : null,
        firstTimeClass: first?.timeClass ?? null,
        warmN: warm.length,
        warmMedianMs: median(warm),
        warmP95Ms: nearestP95(warm),
        pixelAcquisitionMs: row.pixelAcquisition?.pixelAcquisitionMs ?? null,
      };
    }),
  }));
  fs.writeFileSync(path.join(out, "cohort.json"), `${JSON.stringify(report, null, 2)}\n`);
  console.log(JSON.stringify({ restored: report.restored, groups: report.groups }));
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (invoked) {
  main().catch((error) => {
    console.error(error);
    process.exit(1);
  });
}
