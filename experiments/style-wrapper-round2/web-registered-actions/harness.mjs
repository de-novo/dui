// Loopback capture for the registered button and link plans.
// Oracle HTML is read only when ORACLE=1. The drawer never reads it.

import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { applyCard } from "./draw.mjs";
import { interpretBehavior, interpretButton, interpretLink } from "./interpret.mjs";
import { readSheets, supportedFacts, unresolvedSections } from "./provenance.mjs";
import { buildPlan, flipEnabled, swapDestinations } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, "../../run39-rule-fixtures");
const evidence = join(here, "evidence");
const rawDir = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const oracle = process.env.ORACLE === "1";
const chromeCandidates = [
  process.env.CHROME,
  "/usr/bin/google-chrome",
  "/usr/bin/google-chrome-stable",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
].filter(Boolean);

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

function discover() {
  const modelDir = join(fixtures, "evidence/models");
  const groups = new Map();
  for (const name of readdirSync(modelDir)) {
    if (name.startsWith(".")) continue;
    const match = name.match(/^(.+)-(390|1440)\.json$/);
    if (!match) continue;
    const slot = groups.get(match[1]) || { stem: match[1], models: {}, texts: {} };
    slot.models[match[2]] = join(modelDir, name);
    slot.texts[match[2]] = readFileSync(slot.models[match[2]]);
    groups.set(match[1], slot);
  }
  const selected = [];
  for (const group of groups.values()) {
    if (!group.models["390"] || !group.models["1440"]) continue;
    const model = readJson(group.models["390"]);
    const componentId = model.screens?.[0]?.component;
    if (!componentId) continue;
    const before = structuredClone(model);
    const plan = buildPlan(model, componentId);
    if (JSON.stringify(model) !== JSON.stringify(before)) throw Error(group.stem + " model mutated");
    const kind = plan.nodes.some((node) => node.operation === "button")
      ? "button"
      : plan.nodes.some((node) => node.operation === "link")
        ? "link"
        : null;
    if (!kind) continue;
    const sheets = (model.files || []).filter((file) => file.language === "css").map((file) => ({
      file: file.path,
      css: readFileSync(join(fixtures, "source/pkg", file.path), "utf8"),
    }));
    let sheetPlan = null;
    let sheetError = null;
    try {
      sheetPlan = readSheets({ components: [{ root: model.components.find((item) => item.id === componentId).root }] }, sheets);
    } catch (error) {
      sheetError = { name: error.name, message: error.message };
    }
    const oraclePath = join(fixtures, "source/oracle", group.stem + ".html");
    const negativePath = join(fixtures, "source/oracle", group.stem + ".negative.html");
    selected.push({
      ...group,
      componentId,
      kind,
      plan,
      flipped: kind === "button" ? flipEnabled(plan, plan.nodes[0].id) : null,
      swapped: kind === "link" ? swapDestinations(plan) : null,
      sheets: sheets.map((sheet) => sheet.file),
      sheetPlan,
      sheetError,
      oraclePath,
      negativePath,
    });
  }
  selected.sort((a, b) => a.stem.localeCompare(b.stem));
  return selected;
}

const selected = discover();
if (!selected.length) throw Error("no frozen model lowered a button or a link");
const chromePath = chromeCandidates.find((candidate) => existsSync(candidate));
if (!chromePath) {
  mkdirSync(evidence, { recursive: true });
  writeFileSync(join(evidence, "blocker.txt"), [
    "chrome executable missing",
    "candidates: " + chromeCandidates.join(", "),
    "oracle: " + (oracle ? "1" : "0"),
    "capture_vm: " + (process.env.CAPTURE_VM || ""),
  ].join("\n") + "\n");
  process.exit(2);
}
if (!existsSync(join(fixtures, "bundle.js"))) throw Error("bundle.js is missing");
mkdirSync(rawDir, { recursive: true });

const destinations = new Set();
for (const row of selected) {
  for (const plan of [row.plan, row.swapped].filter(Boolean)) {
    for (const node of plan.nodes) {
      if (typeof node.fields.destination === "string") destinations.add(node.fields.destination);
    }
  }
}

const pages = new Map();
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(rawDir, name), bytes);
  hashes[name] = sha256(bytes);
  return bytes.length;
}

const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const send = (body, type = "text/html; charset=utf-8") => {
    res.setHeader("content-type", type);
    res.setHeader("cache-control", "no-store");
    res.end(body);
  };
  if (url.pathname.includes("..")) {
    res.writeHead(400);
    return res.end("bad path");
  }
  if (url.pathname === "/harness.html") {
    return send("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}iframe{border:0;width:100%;height:100vh}</style><iframe id=card></iframe><script src=/bundle.js></script><script type=module>import { applyCard } from '/draw.mjs'; window.Drawer = { applyCard };</script>");
  }
  if (url.pathname === "/history.html") return send("<!doctype html><meta charset=utf-8><title>history</title><p>history host</p>");
  if (url.pathname === "/blank.html") return send("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  if (url.pathname === "/bundle.js") return send(readFileSync(join(fixtures, "bundle.js")), "text/javascript");
  if (url.pathname.startsWith("/models/")) {
    const [, , stem, width] = url.pathname.split("/");
    const row = selected.find((item) => item.stem === stem);
    const body = row?.texts?.[width];
    if (!body) {
      res.writeHead(404);
      return res.end("missing");
    }
    return send(body, "application/json");
  }
  if (oracle && (url.pathname.startsWith("/oracle/") || url.pathname.startsWith("/negative/"))) {
    const negative = url.pathname.startsWith("/negative/");
    const stem = decodeURIComponent(url.pathname.split("/").at(-1) || "");
    const row = selected.find((item) => item.stem === stem);
    const path = negative ? row?.negativePath : row?.oraclePath;
    if (!path || !existsSync(path)) {
      res.writeHead(404);
      return res.end("missing");
    }
    return send(readFileSync(path));
  }
  if (url.pathname.startsWith("/pages/")) {
    const body = pages.get(url.pathname);
    if (!body) {
      res.writeHead(404);
      return res.end("missing");
    }
    return send(body);
  }
  if (url.pathname.startsWith("/raw/")) {
    const name = decodeURIComponent(url.pathname.slice("/raw/".length));
    const path = join(rawDir, name);
    if (name !== name.replace(/[/\\]/g, "") || !existsSync(path)) {
      res.writeHead(404);
      return res.end("missing");
    }
    return send(readFileSync(path), "image/png");
  }
  const requested = url.pathname + url.search;
  if (destinations.has(requested)) {
    return send("<!doctype html><meta charset=utf-8><title>arrived</title><p id=arrived>arrived</p>");
  }
  const file = join(here, decodeURIComponent(url.pathname));
  if (!file.startsWith(here) || !existsSync(file) || extname(file) === "") {
    res.writeHead(404);
    return res.end("missing");
  }
  const types = { ".mjs": "text/javascript", ".js": "text/javascript", ".json": "application/json", ".html": "text/html; charset=utf-8" };
  return send(readFileSync(file), types[extname(file)] || "application/octet-stream");
});

await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-registered-actions-${process.pid}`);
mkdirSync(profile, { recursive: true });
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });

const observations = { rows: {}, behavior: {}, sharedCard: null, requests: [] };
const errors = [];

try {
  const wsUrl = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("chrome debugging port did not open\n" + debugLog)), 20000);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      const match = String(debugLog).match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (match) {
        clearTimeout(timer);
        resolve(match[0]);
      }
    });
    browser.on("exit", (code) => reject(Error("chrome exited " + code)));
  });
  const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(Error("devtools socket"));
  });
  let seq = 0;
  const pending = new Map();
  const waiters = [];
  const requests = [];
  let recordRequests = false;
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (recordRequests && message.method === "Network.requestWillBeSent") requests.push(message.params?.request?.url || "");
    if (message.method) {
      for (const waiter of [...waiters]) waiter(message);
    }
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
  function waitFor(sessionId, method, timeout = 3000) {
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        const index = waiters.indexOf(onMessage);
        if (index >= 0) waiters.splice(index, 1);
        resolve("timeout");
      }, timeout);
      function onMessage(message) {
        if (message.method !== method || message.sessionId !== sessionId) return;
        clearTimeout(timer);
        const index = waiters.indexOf(onMessage);
        if (index >= 0) waiters.splice(index, 1);
        resolve(message.params || "event");
      }
      waiters.push(onMessage);
    });
  }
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
    console.log("png", name, writePng(name, data));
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
  async function press(sessionId, key, code, vk) {
    const event = { key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
    await send("Input.dispatchKeyEvent", { type: "keyDown", ...event }, sessionId);
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...event }, sessionId);
  }

  const probeSource = `function probe(root) {
    const describe = (el) => {
      const rect = el.getBoundingClientRect();
      return {
        tag: el.tagName,
        text: (el.textContent || "").replace(/\\s+/g, " ").trim(),
        href: el.getAttribute("href"),
        destination: el.getAttribute("data-destination"),
        arguments: el.getAttribute("data-arguments"),
        disabled: "disabled" in el ? !!el.disabled : null,
        attrDisabled: el.getAttribute("disabled"),
        attributes: [...el.attributes].map((item) => item.name).sort(),
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
      };
    };
    return {
      buttons: [...root.querySelectorAll("button")].map(describe),
      links: [...root.querySelectorAll("a")].map(describe),
      href: root.defaultView ? root.defaultView.location.href : location.href,
    };
  }`;

  async function materialize(sessionId, row, width, mode) {
    return evaluate(sessionId, `(async () => {
      if (!window.Drawer) await new Promise((resolve) => {
        const timer = setInterval(() => { if (window.Drawer) { clearInterval(timer); resolve(true); } }, 20);
      });
      const text = await fetch(${JSON.stringify(`${origin}/models/${row.stem}/${width}`)}).then((response) => {
        if (!response.ok) throw Error("model HTTP " + response.status);
        return response.text();
      });
      const model = dui.readModel(text);
      const drawn = dui.drawModel(model, ${JSON.stringify(row.componentId)});
      const frame = document.querySelector("#card");
      const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
      frame.srcdoc = drawn.html;
      await ready;
      const doc = frame.contentDocument;
      const root = doc.querySelector(${JSON.stringify(`[data-model-node]`)} ) && [...doc.querySelectorAll("[data-model-node]")].find((el) => el.getAttribute("data-model-node") === ${JSON.stringify(row.plan.rootId)});
      if (!root) throw Error("card root missing");
      const plan = ${JSON.stringify(mode === "flip" || mode === "ua-flip" ? row.flipped : mode === "swapped" ? row.swapped : row.plan)};
      let painted = null;
      if (${mode !== "stock" ? "true" : "false"}) {
        painted = window.Drawer.applyCard(root, plan, { exposeHref: ${mode === "href" ? "true" : "false"} });
        if (!painted.applied) throw Error(painted.reason || "draw failed");
      }
      const removed = [];
      if (${mode === "ua" || mode === "ua-flip" ? "true" : "false"}) {
        for (const sheet of [...doc.styleSheets]) {
          let rules;
          try { rules = [...sheet.cssRules]; } catch (error) { removed.push({ error: String(error) }); continue; }
          for (let index = rules.length - 1; index >= 0; index -= 1) {
            const rule = rules[index];
            if (rule.selectorText === "button" && rule.style && rule.style.getPropertyValue("font")) {
              removed.push(rule.cssText);
              sheet.deleteRule(index);
            }
          }
        }
      }
      if (${mode === "span-negative" ? "true" : "false"}) {
        for (const anchor of [...doc.querySelectorAll("a")]) {
          const span = doc.createElement("span");
          span.textContent = anchor.textContent;
          anchor.replaceWith(span);
        }
      }
      ${probeSource}
      return {
        html: "<!doctype html>" + doc.documentElement.outerHTML,
        unresolved: drawn.unresolved,
        painted,
        removed,
        exposure: probe(doc),
      };
    })()`);
  }

  await session(1440, 920, async (sessionId) => {
    await open(sessionId, `${origin}/harness.html`);
    for (const row of selected) {
      observations.rows[row.stem] = { kind: row.kind, widths: {} };
      for (const [width] of widths) {
        const modes = row.kind === "button"
          ? ["stock", "candidate", "flip", "ua", "ua-flip"]
          : ["stock", "candidate", "href", "span-negative"];
        const made = {};
        for (const mode of modes) {
          made[mode] = await materialize(sessionId, row, width, mode);
          if (mode === "ua" && !made[mode].removed.some((item) => typeof item === "string")) {
            observations.rows[row.stem].widths[width] = observations.rows[row.stem].widths[width] || {};
            continue;
          }
          pages.set(`/pages/${row.stem}/${width}/${mode}`, made[mode].html);
        }
        observations.rows[row.stem].widths[width] = {
          ...(observations.rows[row.stem].widths[width] || {}),
          prepared: Object.fromEntries(Object.entries(made).map(([mode, value]) => [mode, {
            unresolved: value.unresolved,
            painted: value.painted,
            removed: value.removed,
            exposure: value.exposure,
          }])),
        };
        console.log("prepared", row.stem, width);
      }
    }
    const button = selected.find((row) => row.kind === "button");
    const link = selected.find((row) => row.kind === "link");
    observations.sharedCard = await evaluate(sessionId, `(async () => {
      const buttonPlan = ${JSON.stringify(button?.plan || null)};
      const flipped = ${JSON.stringify(button?.flipped || null)};
      const linkPlan = ${JSON.stringify(link?.plan || null)};
      const swapped = ${JSON.stringify(link?.swapped || null)};
      function card(id, tag, text) {
        const section = document.createElement("section");
        const node = document.createElement(tag);
        node.setAttribute("data-model-node", id);
        node.textContent = text;
        section.append(node);
        document.body.append(section);
        return { section, node };
      }
      const out = {};
      if (buttonPlan) {
        const node = buttonPlan.nodes.find((item) => item.supported);
        const left = card(node.id, "button", node.fields.label);
        const right = card(node.id, "button", node.fields.label);
        left.node.disabled = true;
        right.node.disabled = true;
        const applied = window.Drawer.applyCard(left.section, flipped || buttonPlan);
        out.button = {
          applied: applied.applied,
          left: { text: left.node.textContent, disabled: left.node.disabled },
          right: { text: right.node.textContent, disabled: right.node.disabled },
        };
      }
      if (linkPlan) {
        const [first, second] = linkPlan.nodes.filter((item) => item.supported);
        const caption = first.caption;
        const leftA = card(first.id, "a", caption);
        const leftB = card(second.id, "a", caption);
        const left = document.createElement("section");
        left.append(leftA.section, leftB.section);
        document.body.append(left);
        const rightA = card(first.id, "a", caption);
        const right = rightA.section;
        const applied = window.Drawer.applyCard(left, swapped || linkPlan);
        out.link = {
          applied: applied.applied,
          captions: [leftA.node.textContent, leftB.node.textContent, rightA.node.textContent],
          left: [leftA.node.getAttribute("data-destination"), leftB.node.getAttribute("data-destination")],
          right: rightA.node.getAttribute("data-destination"),
        };
      }
      return out;
    })()`);
  });

  const buttonCard = observations.sharedCard?.button;
  if (buttonCard) {
    observations.sharedCard.buttonUnrelatedUnchanged = buttonCard.right.disabled === true && buttonCard.left.text === buttonCard.right.text;
    if (buttonCard.left.disabled !== false) errors.push("plan-only enabled flip did not reach the targeted button");
    if (buttonCard.right.disabled !== true || buttonCard.left.text !== buttonCard.right.text) errors.push("shared button card changed the unrelated control");
  }
  const linkCard = observations.sharedCard?.link;
  if (linkCard) {
    const swapped = selected.find((row) => row.kind === "link")?.swapped;
    const expected = swapped.nodes.filter((node) => node.supported).map((node) => node.fields.destination);
    if (JSON.stringify(linkCard.left) !== JSON.stringify(expected)) errors.push("swapped destinations were not painted on the targeted card");
    if (linkCard.right !== null) errors.push("unrelated link card received a destination");
    if (new Set(linkCard.captions).size !== 1) errors.push("identical captions diverged");
    observations.sharedCard.linkUnrelatedUnchanged = linkCard.right === null && new Set(linkCard.captions).size === 1;
  }

  for (const [width, height] of widths) {
    for (const row of selected) {
      const record = observations.rows[row.stem].widths[width];
      record.arms = {};
      const captures = [];
      if (oracle) captures.push(["oracle", `${origin}/oracle/${encodeURIComponent(row.stem)}`, false], ["oracle-repeat", `${origin}/oracle/${encodeURIComponent(row.stem)}`, false], ["negative", `${origin}/negative/${encodeURIComponent(row.stem)}`, false]);
      const modes = row.kind === "button" ? ["stock", "candidate", "flip"] : ["stock", "candidate", "href", "span-negative"];
      if (row.kind === "button" && record.prepared.ua?.removed?.some((item) => typeof item === "string")) modes.push("ua", "ua-flip");
      for (const mode of modes) captures.push([mode, `${origin}/pages/${row.stem}/${width}/${mode}`, row.kind === "button" && mode !== "stock"]);
      if (row.kind === "button") captures.push(["candidate-repeat", `${origin}/pages/${row.stem}/${width}/candidate`, true]);
      if (row.kind === "link") captures.push(["candidate-repeat", `${origin}/pages/${row.stem}/${width}/candidate`, false]);
      for (const [name, url, click] of captures) {
        try {
          record.arms[name] = await session(width, height, async (sessionId) => {
            await open(sessionId, url);
            const reading = await evaluate(sessionId, `(() => { ${probeSource}; return probe(document); })()`);
            await shot(sessionId, `${row.stem}-${width}-${name}.png`);
            let activation = null;
            if (click) {
              activation = await evaluate(sessionId, `(() => {
                const button = document.querySelector("button");
                if (!button) return null;
                let clicks = 0;
                button.addEventListener("click", () => { clicks += 1; });
                button.click();
                return { clicks, disabled: !!button.disabled, attr: button.getAttribute("disabled") };
              })()`);
            }
            return { reading, activation };
          });
        } catch (error) {
          errors.push(row.stem + " " + width + " " + name + " " + error.message);
        }
      }
    }
  }

  for (const [width, height] of widths) {
    const link = selected.find((row) => row.kind === "link");
    const button = selected.find((row) => row.kind === "button");
    if (link) {
      const key = link.stem + ":" + width;
      try {
        requests.length = 0;
        recordRequests = true;
        const cut = () => requests.length;
        const localAt = cut();
        const local = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/pages/${link.stem}/${width}/candidate`);
          return evaluate(sessionId, `(async () => {
            const before = { length: history.length, href: location.href };
            const steps = [];
            for (const anchor of document.querySelectorAll("a")) {
              anchor.addEventListener("click", (event) => {
                event.preventDefault();
                steps.push({ op: "dispatch", text: (anchor.textContent || "").trim(), destination: anchor.getAttribute("data-destination"), href: anchor.getAttribute("href"), attributes: [...anchor.attributes].map((item) => item.name).sort() });
              });
              anchor.click();
            }
            steps.push({ op: "back", destination: steps.at(-2)?.destination ?? null });
            return { steps, before, after: { length: history.length, href: location.href } };
          })()`);
        });
        const afterLocal = cut();
        const equal = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/harness.html`);
          return evaluate(sessionId, `(async () => {
            const frame = document.querySelector("#card");
            const ready = new Promise((resolve) => { frame.onload = () => resolve(true); });
            frame.srcdoc = await fetch(${JSON.stringify(`${origin}/pages/${link.stem}/${width}/candidate`)}).then((response) => response.text());
            await ready;
            const doc = frame.contentDocument;
            const anchors = [...doc.querySelectorAll("a")];
            const caption = anchors[0] ? anchors[0].textContent : "";
            for (const anchor of anchors) anchor.textContent = caption;
            const applied = window.Drawer.applyCard(doc.body, ${JSON.stringify(link.swapped)});
            const steps = [];
            for (const anchor of anchors) {
              anchor.addEventListener("click", (event) => {
                event.preventDefault();
                steps.push({ text: (anchor.textContent || "").trim(), destination: anchor.getAttribute("data-destination"), href: anchor.getAttribute("href") });
              });
              anchor.click();
            }
            return { applied, steps };
          })()`);
        });
        const equalAt = cut();
        const historyHost = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/history.html`);
          return evaluate(sessionId, `(async () => {
            const declared = ${JSON.stringify(link.plan.nodes.filter((node) => node.supported).map((node) => node.fields.destination))};
            const before = { length: history.length, href: location.href, state: history.state };
            const steps = [];
            for (const destination of declared) {
              history.pushState({ destination, via: "history" }, "", location.href);
              steps.push({ op: "push", length: history.length, href: location.href, state: history.state });
            }
            const waited = new Promise((resolve) => addEventListener("popstate", () => resolve("pop"), { once: true }));
            history.back();
            const signal = await Promise.race([waited, new Promise((resolve) => setTimeout(() => resolve("timeout"), 1000))]);
            steps.push({ op: "back", signal, length: history.length, href: location.href, state: history.state });
            return { before, steps };
          })()`);
        });
        const historyAt = cut();
        const keyboard = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/pages/${link.stem}/${width}/href`);
          await evaluate(sessionId, `(() => {
            window.__keys = [];
            for (const anchor of document.querySelectorAll("a")) {
              anchor.addEventListener("click", (event) => {
                event.preventDefault();
                window.__keys.push({ text: anchor.textContent, destination: anchor.getAttribute("data-destination"), href: anchor.getAttribute("href") });
              });
            }
            document.querySelector("a").focus();
            return document.activeElement === document.querySelector("a");
          })()`);
          await press(sessionId, "Enter", "Enter", 13);
          await press(sessionId, " ", "Space", 32);
          return evaluate(sessionId, `({ active: document.activeElement === document.querySelector("a"), keys: window.__keys, href: location.href })`);
        });
        const keyboardAt = cut();
        const urlChannel = await session(width, height, async (sessionId) => {
          await open(sessionId, `${origin}/pages/${link.stem}/${width}/href`);
          const before = await evaluate(sessionId, `location.href`);
          const navigated = waitFor(sessionId, "Page.loadEventFired");
          await evaluate(sessionId, `document.querySelector("a").click()`).catch(() => null);
          const signal = await navigated;
          const afterClick = await evaluate(sessionId, `({ href: location.href, path: location.pathname + location.search })`);
          const returned = waitFor(sessionId, "Page.loadEventFired");
          await evaluate(sessionId, `history.back()`).catch(() => null);
          const backSignal = await returned;
          const afterBack = await evaluate(sessionId, `location.href`);
          return { before, signal, afterClick, backSignal, afterBack };
        });
        recordRequests = false;
        const prepared = observations.rows[link.stem].widths[width].prepared;
        const declared = link.plan.nodes.filter((node) => node.supported).map((node) => node.fields.destination);
        const dispatched = local.steps.filter((step) => step.op === "dispatch").map((step) => step.destination);
        const equalSteps = equal.steps || [];
        observations.behavior[key] = {
          anchor: {
            candidate: prepared.candidate.exposure.links,
            href: prepared.href.exposure.links,
          },
          localBroadcast: local,
          equalCaptions: equal,
          browserHistory: historyHost,
          keyboard,
          url: urlChannel,
          localHistoryUnchanged: local.before.length === local.after.length,
          localLocationUnchanged: local.before.href === local.after.href,
          historyLocationUnchanged: historyHost.steps.every((step) => step.href === historyHost.before.href),
          urlChanged: urlChannel.afterClick.path === declared[0],
          urlBack: urlChannel.afterBack === urlChannel.before,
          keyboardSeparate: true,
          captionsEqualDestinationsDiffer: new Set(equalSteps.map((step) => step.text)).size === 1 && new Set(equalSteps.map((step) => step.destination)).size > 1,
          declaredMatched: JSON.stringify(dispatched) === JSON.stringify(declared),
          requestsByChannel: {
            local: requests.slice(localAt, afterLocal),
            equalCaptions: requests.slice(afterLocal, equalAt),
            history: requests.slice(equalAt, historyAt),
            keyboard: requests.slice(historyAt, keyboardAt),
            url: requests.slice(keyboardAt),
          },
          destinationRequests: requests.slice(keyboardAt).filter((item) => {
            try {
              const got = new URL(item);
              return declared.includes(got.pathname + got.search);
            } catch {
              return false;
            }
          }),
        };
        const behavior = observations.behavior[key];
        const stray = ["local", "equalCaptions", "history", "keyboard"].flatMap((name) => behavior.requestsByChannel[name]).filter((item) => {
          try { return declared.includes(new URL(item).pathname + new URL(item).search); } catch { return false; }
        });
        if (stray.length) errors.push(key + " destination request outside the url channel");
        if (!behavior.declaredMatched) errors.push(key + " local dispatch did not follow the plan");
        if (!behavior.localHistoryUnchanged || !behavior.localLocationUnchanged) errors.push(key + " local broadcast changed history or the url");
        if (!behavior.historyLocationUnchanged) errors.push(key + " pushState changed the url");
        if (!behavior.captionsEqualDestinationsDiffer) errors.push(key + " identical captions did not keep distinct destinations");
        if (!behavior.urlChanged) errors.push(key + " url channel did not reach the destination");
        if (!behavior.urlBack) errors.push(key + " back did not restore the url");
        observations.requests.push(...requests);
      } catch (error) {
        recordRequests = false;
        errors.push("behavior " + key + " " + error.message);
      }
    }
    if (button) {
      try {
        observations.behavior[button.stem + ":" + width] = await session(width, height, async (sessionId) => {
          async function arm(mode) {
            await open(sessionId, `${origin}/pages/${button.stem}/${width}/${mode}`);
            await evaluate(sessionId, `(() => { window.__count = 0; const button = document.querySelector("button"); button.addEventListener("click", () => { window.__count += 1; }); button.focus(); return true; })()`);
            const focused = await evaluate(sessionId, `document.activeElement === document.querySelector("button")`);
            await press(sessionId, "Enter", "Enter", 13);
            const enter = await evaluate(sessionId, `window.__count`);
            await evaluate(sessionId, `window.__count = 0`);
            await press(sessionId, " ", "Space", 32);
            const space = await evaluate(sessionId, `window.__count`);
            await evaluate(sessionId, `window.__count = 0`);
            const click = await evaluate(sessionId, `document.querySelector("button").click(); window.__count`);
            const disabled = await evaluate(sessionId, `!!document.querySelector("button").disabled`);
            return { focused, enter, space, click, disabled };
          }
          return { candidate: await arm("candidate"), flip: await arm("flip") };
        });
        const keys = observations.behavior[button.stem + ":" + width];
        if (keys.candidate.disabled !== true || keys.candidate.click !== 0) errors.push(button.stem + " " + width + " disabled button accepted a click");
        if (keys.flip.disabled !== false || keys.flip.click !== 1) errors.push(button.stem + " " + width + " enabled plan did not accept one click");
      } catch (error) {
        errors.push("keyboard " + button.stem + " " + width + " " + error.message);
      }
    }
  }

  const jobs = [];
  for (const row of selected) {
    for (const [width] of widths) {
      const names = Object.keys(observations.rows[row.stem].widths[width].arms || {});
      jobs.push({ stem: row.stem, width, kind: row.kind, names });
    }
  }
  const metrics = await session(1600, 1400, async (sessionId) => {
    await open(sessionId, `${origin}/blank.html`);
    return evaluate(sessionId, `(async () => {
      const jobs = ${JSON.stringify(jobs)};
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
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        context.drawImage(image, 0, 0);
        return context.getImageData(0, 0, canvas.width, canvas.height);
      };
      const nonblank = (image) => {
        let count = 0;
        for (let index = 0; index < image.data.length; index += 4) {
          if (image.data[index] < 250 || image.data[index + 1] < 250 || image.data[index + 2] < 250) count += 1;
        }
        return count;
      };
      const compare = (left, right, limited) => {
        const width = Math.min(left.width, right.width, limited ? crop.w : left.width);
        const height = Math.min(left.height, right.height, limited ? crop.h : left.height);
        let count = 0;
        for (let y = 0; y < height; y += 1) for (let x = 0; x < width; x += 1) {
          const i = (y * left.width + x) * 4;
          const j = (y * right.width + x) * 4;
          const distance = Math.max(Math.abs(left.data[i] - right.data[j]), Math.abs(left.data[i + 1] - right.data[j + 1]), Math.abs(left.data[i + 2] - right.data[j + 2]));
          if (distance > delta) count += 1;
        }
        return { mismatch: count, width, height };
      };
      const out = {};
      for (const job of jobs) {
        const loaded = {};
        for (const name of job.names) {
          try { loaded[name] = pixels(await load(job.stem + "-" + job.width + "-" + name + ".png")); }
          catch (error) { loaded[name] = { error: String(error) }; }
        }
        const pair = (left, right, limited) => loaded[left]?.data && loaded[right]?.data ? compare(loaded[left], loaded[right], limited) : null;
        const reference = loaded.oracle?.data ? "oracle" : "stock";
        out[job.stem + ":" + job.width] = {
          size: Object.fromEntries(job.names.map((name) => [name, loaded[name]?.width ? [loaded[name].width, loaded[name].height] : null])),
          nonblank: Object.fromEntries(job.names.map((name) => [name, loaded[name]?.data ? nonblank(loaded[name]) : null])),
          whole: {
            repeat: pair("oracle", "oracle-repeat", false),
            candidateRepeat: pair("candidate", "candidate-repeat", false),
            candidate: pair("candidate", reference, false),
            stock: pair("stock", reference, false),
            href: pair("href", reference, false),
            hrefVsCandidate: pair("href", "candidate", false),
            flip: pair("flip", reference, false),
            negative: pair(job.kind === "link" ? "span-negative" : "negative", reference, false),
            ua: pair("ua", reference, false),
            uaFlip: pair("ua-flip", reference, false),
          },
          crop: {
            repeat: pair("oracle", "oracle-repeat", true),
            candidateRepeat: pair("candidate", "candidate-repeat", true),
            candidate: pair("candidate", reference, true),
            href: pair("href", reference, true),
            hrefVsCandidate: pair("href", "candidate", true),
            negative: pair(job.kind === "link" ? "span-negative" : "negative", reference, true),
          },
        };
      }
      return out;
    })()`);
  });

  for (const [width] of widths) {
    const plate = await session(2600, 1600, async (sessionId) => {
      await open(sessionId, `${origin}/blank.html`);
      return evaluate(sessionId, `(async () => {
        const rows = ${JSON.stringify(selected.map((row) => row.stem))};
        const width = ${width};
        const crop = ${JSON.stringify(crop)};
        const columns = ["oracle", "stock", "candidate", "candidate-repeat", "href", "flip", "span-negative", "negative"];
        const canvas = document.createElement("canvas");
        canvas.width = 240 + columns.length * (crop.w + 8);
        canvas.height = 48 + rows.length * (crop.h + 36);
        const context = canvas.getContext("2d");
        context.fillStyle = "#fff";
        context.fillRect(0, 0, canvas.width, canvas.height);
        context.fillStyle = "#1a1a1a";
        context.font = "16px sans-serif";
        context.fillText("width " + width, 8, 24);
        const load = (name) => new Promise((resolve) => {
          const image = new Image();
          image.onload = () => resolve(image);
          image.onerror = () => resolve(null);
          image.src = ${JSON.stringify(origin + "/raw/")} + encodeURIComponent(name);
        });
        for (let index = 0; index < rows.length; index += 1) {
          const y = 40 + index * (crop.h + 36);
          context.fillStyle = "#1a1a1a";
          context.fillText(rows[index], 8, y + 16);
          let column = 0;
          for (const name of columns) {
            const image = await load(rows[index] + "-" + width + "-" + name + ".png");
            if (!image) continue;
            context.drawImage(image, 0, 0, crop.w, crop.h, 220 + column * (crop.w + 8), y, crop.w, crop.h);
            column += 1;
          }
        }
        return canvas.toDataURL("image/png").split(",")[1];
      })()`);
    });
    const plateName = `plate-${width}.png`;
    writeFileSync(join(evidence, plateName), Buffer.from(plate, "base64"));
    hashes[plateName] = sha256(readFileSync(join(evidence, plateName)));
  }

  const results = {
    vm: process.env.CAPTURE_VM || null,
    chrome: version.Browser || null,
    oracle,
    channelDelta,
    crop,
    widths: widths.map(([width, height]) => [width, height]),
    errors,
    sources: Object.fromEntries(selected.flatMap((row) => Object.entries(row.texts).map(([width, bytes]) => [row.stem + "-" + width, sha256(bytes)]))),
    rows: {},
  };
  for (const row of selected) {
    const provenance = {
      sheets: row.sheets,
      error: row.sheetError,
      diagnostics: row.sheetPlan?.diagnostics || [],
      unresolved: row.sheetPlan ? unresolvedSections(row.sheetPlan) : [],
      facts: row.sheetPlan ? supportedFacts(row.sheetPlan) : [],
      claimed: false,
    };
    provenance.claimed = provenance.facts.some((fact) => typeof fact.location?.file === "string") && provenance.unresolved.length === 0;
    results.rows[row.stem] = { kind: row.kind, provenance, widths: {} };
    for (const [width] of widths) {
      const metric = metrics[row.stem + ":" + width] || {};
      const behavior = observations.behavior[row.stem + ":" + width] || null;
      const arms = observations.rows[row.stem].widths[width].arms || {};
      const counts = {
        repeat: metric.whole?.repeat?.mismatch ?? null,
        candidateRepeat: metric.whole?.candidateRepeat?.mismatch ?? null,
        candidate: metric.whole?.candidate?.mismatch ?? null,
        href: metric.whole?.href?.mismatch ?? null,
        hrefVsCandidate: metric.whole?.hrefVsCandidate?.mismatch ?? null,
        candidateClicks: arms.candidate?.activation?.clicks ?? null,
        flipClicks: arms.flip?.activation?.clicks ?? null,
        marginClaimed: provenance.claimed && provenance.facts.some((fact) => JSON.stringify(fact.fields).includes("margin")),
        marginDiagnostics: provenance.unresolved,
      };
      results.rows[row.stem].widths[width] = {
        frames: metric.size || {},
        nonblank: metric.nonblank || {},
        whole: metric.whole || {},
        crop: metric.crop || {},
        exposure: {
          candidate: observations.rows[row.stem].widths[width].prepared.candidate?.exposure || null,
          href: observations.rows[row.stem].widths[width].prepared.href?.exposure || null,
          flip: observations.rows[row.stem].widths[width].prepared.flip?.exposure || null,
        },
        notes: row.kind === "button" ? interpretButton(counts) : [...interpretLink(counts), ...interpretBehavior(behavior)],
        behavior,
      };
    }
  }
  results.sharedCard = observations.sharedCard;
  writeFileSync(join(evidence, "results.json"), JSON.stringify(results, null, 2) + "\n");
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2) + "\n");
  writeFileSync(join(evidence, "host.txt"), [
    `date ${new Date().toISOString()}`,
    `chrome ${version.Browser || ""}`,
    `path ${chromePath}`,
    `oracle ${oracle}`,
    `vm ${process.env.CAPTURE_VM || ""}`,
    `errors ${errors.length}`,
  ].join("\n") + "\n");
  console.log(JSON.stringify({ errors, chrome: version.Browser, oracle }));
  if (errors.length) process.exitCode = 1;
} finally {
  browser.kill("SIGTERM");
  await new Promise((resolve) => browser.on("exit", () => resolve()).on("error", () => resolve()));
  await new Promise((resolve) => server.close(() => resolve()));
}
