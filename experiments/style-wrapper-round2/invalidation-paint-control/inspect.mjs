// Opt-in mounted-state inspection for one visible home heading at 1440 and 390.
// Pixel crops are independent of the hit-test clock. This file does not edit product source.
import { spawn, execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const out = path.resolve(process.env.OUT ?? "/home/user/h3-paint-control/evidence");
const binary = process.env.BIN ?? "/home/user/h3-invalidation-paired/target/release/dui";
const project = path.resolve(process.env.PROJECT ?? "/home/user/h3-invalidation-paired/checkout/site");
const chromePath = process.env.CHROME ?? "/usr/bin/google-chrome";
const observerPath = path.resolve(process.env.OBSERVER ?? new URL("./observer.mjs", import.meta.url).pathname);
const home = path.join(out, "home");
const needle = '<h1 data-i18n="heroTitle">Make the code the single source of truth for development and UI.</h1>';
const replacement = '<h1 data-i18n="heroTitle" style="color:#b42318">Make the code the single source of truth for development and UI.</h1>';
const sentinel = "rgb(180, 35, 24)";

function sha256(file) {
  return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}

function inspectPage() {
  function short(element) {
    if (!element || element.nodeType !== 1) return null;
    const style = getComputedStyle(element);
    return {
      tag: element.tagName,
      id: element.id || null,
      className: String(element.className || "").slice(0, 180),
      pointerEvents: style.pointerEvents,
      opacity: style.opacity,
      visibility: style.visibility,
      display: style.display,
      position: style.position,
      zIndex: style.zIndex,
      overflow: style.overflow,
      backgroundColor: style.backgroundColor,
      backgroundImage: style.backgroundImage === "none" ? "none" : "set",
      color: style.color,
      mixBlendMode: style.mixBlendMode,
      filter: style.filter === "none" ? "none" : style.filter.slice(0, 120),
      boxShadow: style.boxShadow === "none" ? "none" : "set",
      transform: style.transform === "none" ? "none" : "set",
      inert: Boolean(element.inert || element.hasAttribute("inert")),
      ariaHidden: element.getAttribute("aria-hidden"),
    };
  }

  function chain(element) {
    const rows = [];
    let current = element;
    const seen = new Set();
    while (current && current.nodeType === 1 && !seen.has(current) && rows.length < 16) {
      seen.add(current);
      const style = getComputedStyle(current);
      const rect = current.getBoundingClientRect();
      rows.push({
        ...short(current),
        x: rect.x,
        y: rect.y,
        w: rect.width,
        h: rect.height,
        scrollTop: current.scrollTop,
        scrollLeft: current.scrollLeft,
        scrollHeight: current.scrollHeight,
        scrollWidth: current.scrollWidth,
        clientHeight: current.clientHeight,
        clientWidth: current.clientWidth,
        clipPath: style.clipPath === "none" ? "none" : style.clipPath.slice(0, 80),
      });
      const parent = current.parentNode;
      current = parent instanceof ShadowRoot ? parent.host : parent;
    }
    return rows;
  }

  function stack(root, x, y, heading) {
    if (!root || typeof root.elementsFromPoint !== "function") return [];
    return root.elementsFromPoint(x, y).slice(0, 10).map((element) => ({
      ...short(element),
      containsHeading: element === heading || element.contains(heading),
      headingContains: heading.contains(element),
    }));
  }

  function relation(element, heading) {
    if (!element) return "missing";
    if (element === heading) return "heading";
    if (heading.contains(element)) return "inside-heading";
    if (element.contains(heading)) return "ancestor";
    return "other";
  }

  function findHome() {
    const rows = [...document.querySelectorAll(".approximate-model-content")].map((host) => {
      const card = host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card");
      const heading = host.shadowRoot?.querySelector("h1");
      return { host, card, heading };
    });
    const wanted = "Make the code the single source of truth";
    const visible = (heading) => {
      if (!heading) return false;
      const rect = heading.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 && rect.bottom > 0 && rect.right > 0 && rect.top < innerHeight && rect.left < innerWidth;
    };
    const selected = (card) =>
      Boolean(
        card &&
          (card.classList.contains("selected") ||
            card.dataset.selected === "true" ||
            card.closest(".selected, .selected-screen, .react-flow__node.selected")),
      );
    return (
      rows.find((row) => row.heading?.textContent?.includes(wanted) && visible(row.heading) && selected(row.card)) ??
      rows.find((row) => row.heading?.textContent?.includes(wanted) && visible(row.heading)) ??
      null
    );
  }

  function legacy(heading, card) {
    const rect = heading.getBoundingClientRect();
    const x = rect.left + rect.width * 0.5;
    const y = rect.top + rect.height * 0.5;
    const inView = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight && rect.width > 0 && rect.height > 0;
    const top = document.elementFromPoint(x, y);
    const root = heading.getRootNode();
    const inner = root instanceof ShadowRoot ? root.elementFromPoint(x, y) : null;
    return {
      x,
      y,
      inView,
      top: short(top),
      topRelation: relation(top, heading),
      cardContainsTop: Boolean(top && card && card.contains(top)),
      inner: short(inner),
      innerRelation: relation(inner, heading),
      passes:
        Boolean(inView && top && card?.contains(top) && inner && (inner === heading || heading.contains(inner))),
    };
  }

  function ink(heading) {
    const rects = [];
    const walker = document.createTreeWalker(heading, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.data.trim()) continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      for (const rect of range.getClientRects()) {
        if (rect.width > 0 && rect.height > 0) {
          rects.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height });
        }
      }
      range.detach?.();
    }
    return rects;
  }

  function a11y(heading) {
    const hidden = [];
    let current = heading;
    const seen = new Set();
    while (current && current.nodeType === 1 && !seen.has(current)) {
      seen.add(current);
      if (current.getAttribute("aria-hidden") === "true" || current.inert || current.hasAttribute("inert") || current.hasAttribute("hidden")) {
        hidden.push(short(current));
      }
      const parent = current.parentNode;
      current = parent instanceof ShadowRoot ? parent.host : parent;
    }
    const before = getComputedStyle(heading, "::before");
    const after = getComputedStyle(heading, "::after");
    return {
      role: heading.getAttribute("role"),
      ariaHidden: heading.getAttribute("aria-hidden"),
      hiddenAncestors: hidden,
      beforeContent: before.content,
      afterContent: after.content,
      text: heading.textContent,
    };
  }

  const found = findHome();
  if (!found) {
    return {
      found: false,
      hosts: document.querySelectorAll(".approximate-model-content").length,
    };
  }
  const { host, card, heading } = found;
  host.id = "paint-control-host";
  const style = getComputedStyle(heading);
  const box = heading.getBoundingClientRect();
  const rects = ink(heading);
  const sample = rects[0] ?? box;
  const point = { x: sample.x + sample.width / 2, y: sample.y + sample.height / 2 };
  const root = heading.getRootNode();
  return {
    found: true,
    viewport: { innerWidth, innerHeight, devicePixelRatio },
    identity: card?.getAttribute("data-id") ?? card?.dataset.screenId ?? card?.getAttribute("title") ?? "",
    cardClass: String(card?.className || "").slice(0, 180),
    selected: Boolean(card?.classList.contains("selected") || card?.dataset.selected === "true"),
    text: heading.textContent,
    computedColor: style.color,
    textFill: style.webkitTextFillColor,
    backgroundClip: style.backgroundClip || style.webkitBackgroundClip,
    font: style.font,
    pointerEvents: style.pointerEvents,
    box: { x: box.x, y: box.y, width: box.width, height: box.height },
    ink: rects,
    inkPoint: point,
    legacy: legacy(heading, card),
    documentStack: stack(document, point.x, point.y, heading),
    shadowStack: stack(root, point.x, point.y, heading),
    ancestors: chain(heading),
    a11y: a11y(heading),
    headingHtml: heading.outerHTML.slice(0, 400),
  };
}

function unionClip(rects, viewport) {
  const usable = rects.filter((rect) => rect.width > 0 && rect.height > 0);
  if (usable.length === 0) return null;
  const left = Math.min(...usable.map((rect) => rect.x));
  const top = Math.min(...usable.map((rect) => rect.y));
  const right = Math.max(...usable.map((rect) => rect.x + rect.width));
  const bottom = Math.max(...usable.map((rect) => rect.y + rect.height));
  const x = Math.max(0, Math.floor(left));
  const y = Math.max(0, Math.floor(top));
  const width = Math.min(viewport.width, Math.ceil(right)) - x;
  const height = Math.min(viewport.height, Math.ceil(bottom)) - y;
  if (width < 1 || height < 1) return null;
  return { x, y, width, height };
}

function negativeClip(headingClip, viewport) {
  const candidates = [
    { x: 8, y: 8, width: 28, height: 28 },
    { x: Math.max(0, viewport.width - 36), y: Math.max(0, viewport.height - 36), width: 28, height: 28 },
  ];
  const hits = (a, b) => a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
  return candidates.find((clip) => !headingClip || !hits(clip, headingClip)) ?? candidates[1];
}

async function shot(page, clip, file) {
  await page.screenshot({ path: file, clip, animations: "disabled" });
}

async function observe(page, text) {
  return page.evaluate((needleText) => {
    const host = document.getElementById("paint-control-host");
    if (!host || !globalThis.duiVisibility) return { error: "observer-unavailable" };
    return duiVisibility.observeVisibility({
      targets: [
        {
          id: "home-heading",
          text: needleText,
          host: "#paint-control-host",
          selector: "#paint-control-host",
          surface: "open-shadow",
          presence: "shadow-textContent",
        },
      ],
    });
  }, text);
}

async function main() {
  const { chromium } = await import("playwright-core");
  fs.mkdirSync(home, { recursive: true });
  const observerSource = fs.readFileSync(observerPath, "utf8");
  const indexPath = path.join(project, "index.html");
  const original = fs.readFileSync(indexPath);
  const source = original.toString("utf8");
  if (source.split(needle).length - 1 !== 1) throw new Error("hero heading needle count is not 1");
  const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable", DUI_HOT_TIMING: "1", DUI_INVALIDATION_LANE: "full" };
  const mappedRaw = execFileSync(binary, ["map", project], { env, encoding: "utf8", maxBuffer: 512 * 1024 * 1024 });
  const mapped = JSON.parse(mappedRaw);
  const server = spawn(binary, ["serve", mapped.output], { env, stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  server.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  server.stderr.on("data", (chunk) => {
    stderr += chunk;
  });
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  let browser;
  const report = {
    role: "invalidation-paint-control-inspection",
    lane: "full",
    project,
    binarySha256: sha256(binary),
    observerSha256: crypto.createHash("sha256").update(observerSource).digest("hex"),
    indexSha256: sha256(indexPath),
    mapOutput: mapped.output,
    widths: [],
  };
  try {
    let url;
    for (let i = 0; i < 400 && !url; i += 1) {
      url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
      if (!url) await sleep(50);
    }
    if (!url) throw new Error(`serve URL missing: ${stderr.slice(-500)}`);
    browser = await chromium.launch({ executablePath: chromePath, args: ["--no-sandbox", "--disable-dev-shm-usage"] });
    report.chrome = await browser.version();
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
      await sleep(500);
      try {
        await page.addScriptTag({ content: observerSource });
      } catch (error) {
        report.observerInject = `eval:${error.name}`;
        await page.evaluate((source) => {
          (0, eval)(source);
        }, observerSource);
      }
      const before = await page.evaluate(inspectPage);
      if (!before.found) throw new Error(`visible home heading missing at ${width}: ${JSON.stringify(before)}`);
      const viewport = { width, height };
      const headingClip = unionClip(before.ink.length ? before.ink : [before.box], viewport);
      if (!headingClip) throw new Error(`heading clip missing at ${width}`);
      const controlClip = negativeClip(headingClip, viewport);
      const dir = path.join(out, String(width));
      fs.mkdirSync(dir, { recursive: true });
      await shot(page, headingClip, path.join(dir, "heading-before.png"));
      await shot(page, controlClip, path.join(dir, "negative-before.png"));
      const context = unionClip(
        [{ x: headingClip.x - 16, y: headingClip.y - 16, width: headingClip.width + 32, height: headingClip.height + 32 }],
        viewport,
      );
      if (context) await shot(page, context, path.join(dir, "context-before.png"));
      const observerBefore = await observe(page, before.text);
      fs.writeFileSync(indexPath, source.replace(needle, replacement));
      const write = performance.timeOrigin + performance.now();
      let colorReached = false;
      try {
        await page.waitForFunction(
          (wanted) => {
            const host = document.getElementById("paint-control-host");
            const heading = host?.shadowRoot?.querySelector("h1");
            return heading && getComputedStyle(heading).color === wanted;
          },
          sentinel,
          { timeout: 8000 },
        );
        colorReached = true;
      } catch {
        colorReached = false;
      }
      const colorSeen = performance.timeOrigin + performance.now();
      await sleep(100);
      const after = await page.evaluate(inspectPage);
      await shot(page, headingClip, path.join(dir, "heading-after.png"));
      await shot(page, controlClip, path.join(dir, "negative-after.png"));
      if (context) await shot(page, context, path.join(dir, "context-after.png"));
      const observerAfter = await observe(page, before.text);
      await page.evaluate((clip) => {
        const cover = document.createElement("div");
        cover.id = "paint-control-cover";
        cover.style.position = "fixed";
        cover.style.left = `${clip.x}px`;
        cover.style.top = `${clip.y}px`;
        cover.style.width = `${clip.width}px`;
        cover.style.height = `${clip.height}px`;
        cover.style.background = "rgb(0, 128, 0)";
        cover.style.zIndex = "2147483647";
        cover.style.pointerEvents = "auto";
        document.documentElement.appendChild(cover);
      }, headingClip);
      await shot(page, headingClip, path.join(dir, "heading-occluded.png"));
      await page.evaluate(() => document.getElementById("paint-control-cover")?.remove());
      fs.writeFileSync(indexPath, original);
      report.widths.push({
        width,
        height,
        clip: headingClip,
        negativeClip: controlClip,
        colorReached,
        colorWaitMs: colorReached ? colorSeen - write : null,
        before,
        after,
        observerBefore,
        observerAfter,
      });
      await page.close();
    }
    const swatchPage = await browser.newPage({ viewport: { width: 1440, height: 920 }, deviceScaleFactor: 1 });
    await swatchPage.goto("about:blank");
    await swatchPage.setContent(
      '<!doctype html><style>html,body{margin:0;background:#111}</style><div id="ink" style="position:absolute;left:20px;top:20px;width:48px;height:24px;background:rgb(180,35,24)"></div>',
    );
    const swatch = { x: 20, y: 20, width: 48, height: 24 };
    await shot(swatchPage, swatch, path.join(out, "swatch-sentinel.png"));
    await swatchPage.evaluate(() => {
      const cover = document.createElement("div");
      cover.style.position = "absolute";
      cover.style.left = "20px";
      cover.style.top = "20px";
      cover.style.width = "48px";
      cover.style.height = "24px";
      cover.style.background = "rgb(0, 128, 0)";
      document.body.appendChild(cover);
    });
    await shot(swatchPage, swatch, path.join(out, "swatch-occluded.png"));
    await swatchPage.close();
  } catch (error) {
    report.error = error?.stack ?? String(error);
    fs.mkdirSync(out, { recursive: true });
    fs.writeFileSync(path.join(out, "inspection.json"), `${JSON.stringify(report, null, 2)}\n`);
    throw error;
  } finally {
    fs.writeFileSync(indexPath, original);
    await browser?.close();
    server.kill();
    fs.mkdirSync(out, { recursive: true });
    fs.writeFileSync(path.join(out, "stderr.txt"), stderr.slice(-8000));
  }
  report.indexRestored = fs.readFileSync(indexPath).equals(original);
  const pixel = (args) => JSON.parse(execFileSync("python3", [new URL("./pixel.py", import.meta.url).pathname, ...args], { encoding: "utf8" }));
  for (const row of report.widths) {
    const dir = path.join(out, String(row.width));
    row.pixels = {
      heading: pixel([path.join(dir, "heading-before.png"), path.join(dir, "heading-after.png")]),
      negative: pixel([path.join(dir, "negative-before.png"), path.join(dir, "negative-after.png")]),
      occluded: pixel([path.join(dir, "heading-before.png"), path.join(dir, "heading-occluded.png")]),
    };
  }
  report.swatch = pixel([path.join(out, "swatch-sentinel.png"), path.join(out, "swatch-occluded.png")]);
  fs.writeFileSync(path.join(out, "inspection.json"), `${JSON.stringify(report, null, 2)}\n`);
  const brief = report.widths.map((row) => ({
    width: row.width,
    colorReached: row.colorReached,
    color: row.after?.computedColor ?? row.before.computedColor,
    legacy: row.after?.legacy?.passes ?? row.before.legacy.passes,
    innerRelation: row.before.legacy.innerRelation,
    readableBefore: row.observerBefore?.targets?.[0]?.readableTarget ?? null,
    readableAfter: row.observerAfter?.targets?.[0]?.readableTarget ?? null,
    readability: row.observerAfter?.targets?.[0]?.readability ?? row.observerBefore?.targets?.[0]?.readability ?? null,
    headingNear: row.pixels.heading.nearSentinel,
    headingChanged: row.pixels.heading.changedGt8,
    negativeNear: row.pixels.negative.nearSentinel,
  }));
  console.log(JSON.stringify({ restored: report.indexRestored, chrome: report.chrome, brief }));
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (invoked) {
  main().catch((error) => {
    console.error(error);
    process.exit(1);
  });
}
