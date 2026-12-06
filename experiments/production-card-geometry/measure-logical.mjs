/**
 * Measure the viewer source-model card at explicit product width and height.
 * Host window is larger than the card. Inspector stays closed (view=overview).
 * Crops the mounted model rect at 1x DPR without resizing it.
 *
 * Usage: node measure-logical.mjs <dui> <run-dir> <out-dir> <observer.mjs>
 */
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";

const [dui, runDir, outDir, observerPath] = process.argv.slice(2);
if (!dui || !runDir || !outDir || !observerPath) {
  console.error("usage: node measure-logical.mjs <dui> <run-dir> <out-dir> <observer.mjs>");
  process.exit(2);
}
mkdirSync(outDir, { recursive: true });
const observerSource = readFileSync(observerPath, "utf8");

const frames = [
  { name: "1440x920", hostW: 3000, hostH: 2000, cardW: 1440, cardH: 920, mobile: false, role: "parity" },
  { name: "390x844", hostW: 3000, hostH: 2000, cardW: 390, cardH: 844, mobile: false, role: "parity" },
  { name: "deck-390x844", hostW: 390, hostH: 844, cardW: 390, cardH: 844, mobile: true, role: "deck-ux" },
];

const geometryFn = `(() => {
  const card = document.querySelector('article.screen-card[data-selected="true"], article.mobile-deck-card.selected, article.screen-card, article.mobile-deck-card');
  const host = card && card.querySelector(".approximate-model-content");
  const target = host;
  const rect = (el) => {
    if (!el) return null;
    const b = el.getBoundingClientRect();
    return { x: b.x, y: b.y, w: b.width, h: b.height, right: b.right, bottom: b.bottom };
  };
  const tb = rect(target);
  const view = { x: 0, y: 0, w: window.innerWidth, h: window.innerHeight };
  const clip = (a, b) => {
    if (!a || !b) return null;
    const x = Math.max(a.x, b.x);
    const y = Math.max(a.y, b.y);
    const r = Math.min(a.x + a.w, b.x + b.w);
    const btm = Math.min(a.y + a.h, b.y + b.h);
    if (r <= x || btm <= y) return null;
    return { x, y, w: r - x, h: btm - y };
  };
  const contains = (outer, inner) => Boolean(outer && inner && outer.x <= inner.x + 0.5 && outer.y <= inner.y + 0.5 && outer.x + outer.w >= inner.x + inner.w - 0.5 && outer.y + outer.h >= inner.y + inner.h - 0.5);
  const ancestors = [];
  let node = target;
  const seen = new Set();
  while (node && node.nodeType === 1 && !seen.has(node)) {
    seen.add(node);
    const s = getComputedStyle(node);
    const box = rect(node);
    const intersection = tb ? clip(tb, box) : null;
    ancestors.push({
      tag: node.tagName,
      cls: typeof node.className === "string" ? node.className.slice(0, 100) : "",
      overflow: s.overflowX + "/" + s.overflowY,
      transform: s.transform,
      border: [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth],
      box,
      intersection,
      containsTarget: contains(box, tb),
    });
    node = node.parentElement;
  }
  const viewportBox = { x: 0, y: 0, w: view.w, h: view.h };
  const viewportIntersection = tb ? clip(tb, viewportBox) : null;
  const matrixScale = (t) => {
    if (!t || !t.startsWith("matrix(")) return t === "none" ? 1 : null;
    const a = Number(t.slice(7, -1).split(",")[0]);
    return Number.isFinite(a) ? a : null;
  };
  const flow = document.querySelector(".react-flow__viewport");
  const flowTransform = flow ? getComputedStyle(flow).transform : null;
  const contentScale = target ? matrixScale(getComputedStyle(target).transform) : null;
  const queries = ["(max-width: 768px)", "(max-width: 390px)", "(min-width: 800px)", "(min-width: 1440px)", "(max-width: 844px)", "(min-height: 844px)"];
  const logicalW = host ? Number(host.dataset.logicalWidth) : null;
  const logicalH = host && host.dataset.logicalHeight ? Number(host.dataset.logicalHeight) : null;
  const logicalMatch = (condition) => {
    const parts = condition.split(/\\band\\b/i).map((part) => part.trim()).filter(Boolean);
    if (!parts.length || logicalW === null) return null;
    let ok = true;
    for (const part of parts) {
      const body = part.replace(/^\\(/, "").replace(/\\)$/, "").trim();
      const feature = body.match(/^(min-width|max-width|min-height|max-height)\\s*:\\s*(\\d+(?:\\.\\d+)?)px$/i);
      if (!feature) return null;
      const name = feature[1].toLowerCase();
      const limit = Number(feature[2]);
      const value = name.endsWith("width") ? logicalW : logicalH;
      if (value === null) return null;
      if (name.startsWith("min") && value < limit) ok = false;
      if (name.startsWith("max") && value > limit) ok = false;
    }
    return ok;
  };
  const shadowMedias = [];
  const shadow = host && host.shadowRoot;
  if (shadow) {
    for (const sheet of shadow.styleSheets) {
      let rules;
      try { rules = [...sheet.cssRules]; } catch { continue; }
      for (const rule of rules) {
        if (rule.type !== CSSRule.MEDIA_RULE) continue;
        let hostMatches = null;
        try { hostMatches = matchMedia(rule.conditionText).matches; } catch { hostMatches = null; }
        shadowMedias.push({
          condition: rule.conditionText,
          hostMatches,
          modelLogicalMatches: logicalMatch(rule.conditionText),
        });
      }
    }
  }
  const edgeNames = tb ? [
    ["left", tb.x + 2, tb.y + tb.h / 2],
    ["right", tb.x + tb.w - 2, tb.y + tb.h / 2],
    ["top", tb.x + tb.w / 2, tb.y + 2],
    ["bottom", tb.x + tb.w / 2, tb.y + tb.h - 2],
  ] : [];
  const edgeHits = edgeNames.map(([name, x, y]) => {
    const stack = document.elementsFromPoint(x, y).slice(0, 8).map((el) => ({
      tag: el.tagName,
      cls: typeof el.className === "string" ? el.className.slice(0, 80) : "",
      inCard: Boolean(card && (el === card || card.contains(el))),
    }));
    const top = stack[0] || null;
    const coveredByForeign = stack.some((el, index) => !el.inCard && stack.slice(index + 1).some((later) => later.inCard));
    return { name, x, y, top, coveredByForeign, inertPassthrough: Boolean(top && !top.inCard && !coveredByForeign) };
  });
  const controls = [...document.querySelectorAll("button, [role='tab']")].map((el) => {
    const label = (el.getAttribute("aria-label") || el.innerText || "").trim().replace(/\\s+/g, " ").slice(0, 80);
    const b = el.getBoundingClientRect();
    return { label, w: b.width, h: b.height, x: b.x, y: b.y, hidden: el.hidden || getComputedStyle(el).display === "none" };
  }).filter((el) => el.label && el.w > 0 && el.h > 0).slice(0, 12);
  return {
    href: location.href,
    viewport: { w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio },
    screenId: new URLSearchParams(location.search).get("screen"),
    selectedWidth: new URLSearchParams(location.search).get("width"),
    selectedHeight: new URLSearchParams(location.search).get("height"),
    view: new URLSearchParams(location.search).get("view"),
    inspector: Boolean(document.querySelector("aside.inspector")),
    hasReactFlow: Boolean(document.querySelector(".react-flow")),
    hasMobileDeck: Boolean(document.querySelector(".mobile-deck")),
    logical: host ? {
      w: Number(host.dataset.logicalWidth),
      h: host.dataset.logicalHeight ? Number(host.dataset.logicalHeight) : null,
    } : null,
    card: card && {
      cls: card.className,
      border: ((s) => [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth])(getComputedStyle(card)),
      bounds: rect(card),
    },
    target: tb,
    contentScale,
    flowScale: matrixScale(flowTransform),
    flowTransform,
    viewportIntersection,
    targetFullyInViewport: contains(viewportBox, tb),
    ancestors,
    hostMedia: Object.fromEntries(queries.map((q) => [q, matchMedia(q).matches])),
    modelLogicalMedia: Object.fromEntries(queries.map((q) => [q, logicalMatch(q)])),
    shadowMediaCount: shadowMedias.length,
    shadowMedias: shadowMedias.slice(0, 20),
    edgeHits,
    edgesUnobstructed: edgeHits.length === 4 && edgeHits.every((hit) => hit.top && hit.top.inCard && !hit.coveredByForeign),
    visualScale: window.visualViewport ? window.visualViewport.scale : null,
    controls,
    zoomButton: Boolean(document.querySelector('[aria-label="Zoom to 1:1 actual capture size"]')),
  };
})()`;

const labelFn = `(() => {
  const targets = [];
  const add = (item) => {
    if (targets.length >= 10) return;
    if (!item.text || targets.some((t) => t.text === item.text && t.surface === item.surface)) return;
    targets.push(item);
  };
  const zoom = document.querySelector('[aria-label="Zoom to 1:1 actual capture size"]');
  if (zoom) add({ id: "control:1:1", text: "1:1", surface: "control", selector: '[aria-label="Zoom to 1:1 actual capture size"]' });
  const options = [...document.querySelectorAll("button")].find((el) => (el.innerText || "").includes("Map options"));
  if (options) add({ id: "control:map-options", text: "Map options", surface: "control", selector: "button.map-options" });
  const host = document.querySelector(".approximate-model-content");
  const shadow = host && host.shadowRoot;
  if (shadow) {
    const walker = document.createTreeWalker(shadow, NodeFilter.SHOW_TEXT);
    let node;
    while ((node = walker.nextNode())) {
      const text = node.data.replace(/\\s+/g, " ").trim();
      if (!text || text.startsWith(":host") || text.startsWith(".") || text.length > 48) continue;
      const clean = text.replace(/^\\[|\\]$/g, "");
      if (clean.length < 3) continue;
      add({ id: "model:" + clean.slice(0, 40), text: clean, surface: "model", host: ".approximate-model-content", presence: "shadow-textContent" });
    }
  }
  return targets;
})()`;

function openCdp() {
  let seq = 0;
  const pending = new Map();
  let ws;
  const ready = (async () => {
    const list = await (await fetch("http://127.0.0.1:9222/json/list")).json();
    const page = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
    if (!page) throw new Error("no chrome page");
    ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener("open", resolve);
      ws.addEventListener("error", reject);
    });
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(ev.data);
      if (!msg.id || !pending.has(msg.id)) return;
      const slot = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) slot.reject(new Error(JSON.stringify(msg.error)));
      else slot.resolve(msg.result);
    });
  })();
  return {
    async send(method, params = {}) {
      await ready;
      const id = ++seq;
      const result = new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
      ws.send(JSON.stringify({ id, method, params }));
      return result;
    },
    close() { ws?.close(); },
  };
}

async function serve() {
  const child = spawn(dui, ["serve", runDir, "--port", "4173"], { stdio: ["ignore", "pipe", "pipe"] });
  let log = "";
  child.stdout.on("data", (chunk) => { log += chunk.toString(); });
  child.stderr.on("data", (chunk) => { log += chunk.toString(); });
  const deadline = Date.now() + 20000;
  while (!log.includes("http://") && Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error("dui serve exited: " + log);
    await delay(100);
  }
  const url = log.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
  if (!url) throw new Error("no serve url: " + log);
  const runs = await (await fetch(url + "/archive/runs.json")).json();
  return { child, url, runs };
}

function pngSize(file) {
  const buf = readFileSync(file);
  return { w: buf.readUInt32BE(16), h: buf.readUInt32BE(20), bytes: buf.length };
}

async function shot(cdp, clip, file) {
  const image = await cdp.send("Page.captureScreenshot", {
    format: "png",
    fromSurface: true,
    captureBeyondViewport: false,
    clip: { x: clip.x, y: clip.y, width: clip.w, height: clip.h, scale: 1 },
  });
  writeFileSync(file, Buffer.from(image.data, "base64"));
  return pngSize(file);
}

const served = await serve();
const runKey = served.runs[0]?.key;
const results = [];
for (const frame of frames) {
  const chrome = spawn("google-chrome", [
    "--headless=new", "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
    "--force-device-scale-factor=1",
    "--use-mock-keychain", "--password-store=basic",
    `--window-size=${frame.hostW},${frame.hostH}`,
    "--remote-debugging-port=9222",
    `--user-data-dir=/tmp/chrome-502-logical-${frame.name}`,
    "about:blank",
  ], { stdio: "ignore" });
  try {
    let listed = false;
    for (let i = 0; i < 50 && !listed; i++) {
      try {
        const list = await (await fetch("http://127.0.0.1:9222/json/list")).json();
        listed = list.some((t) => t.type === "page");
      } catch {}
      if (!listed) await delay(100);
    }
    if (!listed) throw new Error("chrome did not open");
    const cdp = openCdp();
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width: frame.hostW,
      height: frame.hostH,
      deviceScaleFactor: 1,
      mobile: frame.mobile,
    });
    const params = new URLSearchParams({
      run: runKey,
      screen: "route:/",
      view: "overview",
      width: String(frame.cardW),
      height: String(frame.cardH),
    });
    await cdp.send("Page.navigate", { url: `${served.url}/?${params}` });
    let ready = false;
    for (let i = 0; i < 40; i++) {
      const probe = await cdp.send("Runtime.evaluate", {
        expression: `(() => {
          const host = document.querySelector(".approximate-model-content");
          return Boolean(host && host.shadowRoot && host.dataset.logicalWidth === "${frame.cardW}" && host.dataset.logicalHeight === "${frame.cardH}");
        })()`,
        returnByValue: true,
      });
      if (probe.result?.value) { ready = true; break; }
      await delay(250);
    }
    const zoom = await cdp.send("Runtime.evaluate", {
      expression: `(() => { const b = document.querySelector('[aria-label="Zoom to 1:1 actual capture size"]'); if (!b) return false; b.click(); return true; })()`,
      returnByValue: true,
    });
    await delay(700);
    const evaled = await cdp.send("Runtime.evaluate", { expression: geometryFn, returnByValue: true });
    const geometry = evaled.result?.value;
    if (!geometry) throw new Error("geometry missing " + JSON.stringify(evaled));
    geometry.modelReady = ready;
    geometry.zoomClicked = Boolean(zoom.result?.value);
    geometry.role = frame.role;
    geometry.requestedHost = { w: frame.hostW, h: frame.hostH, mobile: frame.mobile, dpr: 1 };
    let crop = null;
    const box = geometry.target;
    if (frame.role === "parity" && geometry.targetFullyInViewport && box && box.w > 1 && box.h > 1) {
      const file = `${outDir}/model-${frame.name}.png`;
      crop = await shot(cdp, box, file);
      crop.file = file;
      crop.css = { w: box.w, h: box.h };
      crop.matchesCss = crop.w === Math.round(box.w) && crop.h === Math.round(box.h);
      crop.resized = false;
      const logical = geometry.logical;
      crop.matchesLogical = Boolean(logical && crop.w === logical.w && crop.h === logical.h);
    } else if (frame.role === "parity") {
      crop = { skipped: true, reason: "target rect is not fully inside the host viewport" };
    }
    if (frame.role === "deck-ux") {
      const page = `${outDir}/deck-ux-${frame.name}.png`;
      const shotBox = { x: 0, y: 0, w: geometry.viewport.w, h: geometry.viewport.h };
      const deckShot = await shot(cdp, shotBox, page);
      geometry.deckUxShot = { ...deckShot, file: page, role: "deck-ux", notParity: true };
    }
    let visibility = [];
    let visibilityError = null;
    try {
      const injected = await cdp.send("Runtime.evaluate", { expression: observerSource });
      if (injected.exceptionDetails) throw new Error(JSON.stringify(injected.exceptionDetails).slice(0, 400));
      const labels = await cdp.send("Runtime.evaluate", { expression: labelFn, returnByValue: true });
      if (labels.exceptionDetails) throw new Error(JSON.stringify(labels.exceptionDetails).slice(0, 400));
      const observed = await cdp.send("Runtime.evaluate", {
        expression: `duiVisibility.observeVisibility(${JSON.stringify({ targets: labels.result?.value ?? [] })})`,
        returnByValue: true,
      });
      if (observed.exceptionDetails) throw new Error(JSON.stringify(observed.exceptionDetails).slice(0, 400));
      visibility = (observed.result?.value?.targets ?? []).map((t) => ({
        id: t.id,
        text: t.text,
        surface: t.surface,
        domExists: t.domExists,
        hitTestCandidate: t.hitTestCandidate,
        readableTarget: t.readableTarget,
        readability: t.readability,
        paint: t.paint,
        verdict: t.readableTarget === true ? "readable" : t.readableTarget === false ? "not-readable" : "unknown",
      }));
    } catch (error) {
      visibilityError = String(error);
    }
    geometry.visibility = visibility;
    geometry.visibilityError = visibilityError;
    geometry.crop = crop;
    writeFileSync(`${outDir}/geometry-${frame.name}.json`, JSON.stringify(geometry, null, 2));
    results.push({
      frame: frame.name,
      role: frame.role,
      ready,
      zoomClicked: geometry.zoomClicked,
      viewport: geometry.viewport,
      visualScale: geometry.visualScale,
      logical: geometry.logical,
      contentScale: geometry.contentScale,
      flowScale: geometry.flowScale,
      inspector: geometry.inspector,
      hasReactFlow: geometry.hasReactFlow,
      hasMobileDeck: geometry.hasMobileDeck,
      border: geometry.card?.border,
      target: geometry.target,
      targetFullyInViewport: geometry.targetFullyInViewport,
      edgesUnobstructed: geometry.edgesUnobstructed,
      edgeHits: geometry.edgeHits,
      clippedAncestors: (geometry.ancestors ?? []).filter((a) => a.containsTarget === false).map((a) => a.cls || a.tag),
      hostMedia: geometry.hostMedia,
      modelLogicalMedia: geometry.modelLogicalMedia,
      shadowMedias: geometry.shadowMedias,
      controls: (geometry.controls ?? []).map((c) => c.label),
      crop,
      deckUxShot: geometry.deckUxShot ?? null,
      visibilityError,
      visibility: visibility.map((t) => ({ text: t.text, hit: t.hitTestCandidate, readable: t.readableTarget, verdict: t.verdict })),
    });
    cdp.close();
  } finally {
    chrome.kill("SIGKILL");
    for (let i = 0; i < 25; i++) {
      try {
        await fetch("http://127.0.0.1:9222/json/version");
        await delay(200);
      } catch {
        break;
      }
    }
    await delay(200);
  }
}
const byName = Object.fromEntries(results.map((row) => [row.frame, row]));
const parity390 = byName["390x844"];
const deck = byName["deck-390x844"];
const mediaCrossCheck = (parity390?.shadowMedias ?? []).map((row) => {
  const other = (deck?.shadowMedias ?? []).find((item) => item.condition === row.condition);
  return {
    condition: row.condition,
    largeHostMatch: row.hostMatches,
    modelLogicalMatch: row.modelLogicalMatches,
    exactMobileViewerMatch: other ? other.hostMatches : null,
  };
});
const summary = {
  runKey,
  semanticPass: false,
  semanticReason: "Numeric model-rect pixels are not a semantic pass. This source model does not mount the archive catalog.",
  mediaCrossCheck,
  results,
};
writeFileSync(`${outDir}/summary.json`, JSON.stringify(summary, null, 2));
served.child.kill("SIGTERM");
console.log(JSON.stringify(summary, null, 2));
