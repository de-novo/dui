// Same-machine full / route / neutral invalidation. Disposable project copies only.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawn, execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

const COLOR_EXPECTS = new Set(["color", "inherited-color", "shared-color"]);

export function loadProbeTable() {
  const file = new URL("./probes.json", import.meta.url);
  const table = JSON.parse(fs.readFileSync(file, "utf8"));
  return Object.fromEntries((table.probes ?? []).map((probe) => [probe.id, probe]));
}

export function supplementEdit(edit, probeById, width, index) {
  const probe = probeById[edit.id] ?? {};
  const expect = edit.expect ?? probe.expect ?? null;
  const sentinel = edit.sentinel ?? probe.sentinel ?? null;
  const color = edit.color ?? (COLOR_EXPECTS.has(expect) ? sentinel : null);
  const unrelated = expect === "mounted-home-unchanged" || edit.id === "unrelated";
  const mode = unrelated ? "unrelated" : color ? "color" : "marker";
  const marker = edit.trace
    ? `Trace ${width} ${String(index + 1).padStart(2, "0")}`
    : (edit.marker ?? (mode === "unrelated" ? sentinel : null));
  return { ...edit, expect, sentinel, color: mode === "color" ? color : null, mode, marker };
}

export function styleControlEdit(probe) {
  const edit = {
    id: probe.id,
    file: probe.file,
    needle: probe.needle,
    replacement: probe.replacement,
    expect: probe.expect,
    sentinel: probe.sentinel,
  };
  if (COLOR_EXPECTS.has(probe.expect)) edit.color = probe.sentinel;
  return edit;
}

export function styleControlDocument(probeById = loadProbeTable()) {
  return {
    population: "style-controls",
    deadline: 7000,
    screen: "route:/",
    edits: Object.values(probeById).map(styleControlEdit),
  };
}

// One screen object supplies both fields. A route: prefix is not rewritten, and
// separate card and renderer arrays are not zipped.
export function cardRenderersFromModel(model) {
  if (!model || typeof model !== "object" || Array.isArray(model) || !Array.isArray(model.screens)) return null;
  const rows = [];
  const seen = new Map();
  for (const screen of model.screens) {
    if (!screen || typeof screen !== "object" || Array.isArray(screen)) return null;
    const card = screen.route;
    const renderer = screen.component;
    if (typeof card !== "string" || card === "") continue;
    if (typeof renderer !== "string" || renderer === "") return null;
    if (seen.has(card)) {
      if (seen.get(card) !== renderer) return null;
      continue;
    }
    seen.set(card, renderer);
    rows.push({ card, renderer });
  }
  return rows;
}

export function pairChanged(before, after) {
  const afterById = new Map();
  for (const card of after) {
    if (!afterById.has(card.id)) afterById.set(card.id, card);
  }
  const seen = new Set();
  const changed = [];
  const differ = (left, right) =>
    !right ||
    left.markupHash !== right.markupHash ||
    left.headingText !== right.headingText ||
    left.headingColor !== right.headingColor;
  for (const left of before) {
    if (seen.has(left.id)) continue;
    seen.add(left.id);
    const right = afterById.get(left.id);
    if (!differ(left, right)) continue;
    changed.push({
      id: left.id,
      headingText: right?.headingText ?? "",
      headingColor: right?.headingColor ?? "",
    });
  }
  for (const right of after) {
    if (seen.has(right.id)) continue;
    seen.add(right.id);
    changed.push({ id: right.id, headingText: right.headingText, headingColor: right.headingColor });
  }
  return changed;
}

// Browser-side probe. Serialized into the page; it does not close over Node.
export function probePage() {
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

  function cardId(card) {
    return card?.getAttribute("data-id") ?? card?.dataset.screenId ?? card?.getAttribute("title") ?? "";
  }

  function hosts() {
    return [...document.querySelectorAll(".approximate-model-content")]
      .map((host) => [host, host.closest("[data-id], [data-screen-id], .screen-card, .mobile-deck-card")])
      .filter(([host, card]) => host.shadowRoot && card);
  }

  function isHome(card, screen) {
    const identity = card.closest("[data-id]")?.getAttribute("data-id") ?? card.dataset.screenId ?? "";
    return identity === screen || card.classList.contains("selected") || card.dataset.selected === "true";
  }

  function paintedNode(rectSource, node, card) {
    const rect = rectSource.getBoundingClientRect();
    if (!(rect.width > 0 && rect.height > 0)) return false;
    const x = rect.left + rect.width * 0.5;
    const y = rect.top + rect.height * 0.5;
    if (!(x >= 0 && y >= 0 && x < innerWidth && y < innerHeight)) return false;
    const top = document.elementFromPoint(x, y);
    if (!top || !card.contains(top)) return false;
    const owner = node.nodeType === Node.TEXT_NODE ? node.parentElement : node;
    if (!owner) return false;
    const root = owner.getRootNode();
    if (!(root instanceof ShadowRoot) || typeof root.elementFromPoint !== "function") return false;
    const inner = root.elementFromPoint(x, y);
    return Boolean(inner && (inner === owner || owner.contains(inner)));
  }

  function textVisible(root, card, text) {
    if (!root || !text) return false;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (node.parentElement?.tagName === "STYLE") continue;
      const index = node.data.indexOf(text);
      if (index < 0) continue;
      const range = document.createRange();
      range.setStart(node, index);
      range.setEnd(node, index + text.length);
      if (paintedNode(range, node, card)) return true;
    }
    return false;
  }

  function colorVisible(screen, wanted) {
    if (!wanted) return false;
    for (const [host, card] of hosts()) {
      if (!isHome(card, screen)) continue;
      const heading = host.shadowRoot.querySelector("h1");
      if (!heading) continue;
      if (getComputedStyle(heading).color !== wanted) continue;
      if (paintedNode(heading, heading, card)) return true;
    }
    return false;
  }

  function unrelatedState(screen, before, sentinel) {
    const beforeById = new Map((before ?? []).map((card) => [card.id, card]));
    const homes = hosts().filter(([, card]) => isHome(card, screen));
    const homeStable =
      homes.length > 0 &&
      homes.every(([host, card]) => {
        const prior = beforeById.get(cardId(card));
        if (!prior) return false;
        const heading = host.shadowRoot.querySelector("h1");
        const text = heading?.textContent ?? "";
        const paint = heading ? getComputedStyle(heading).color : "";
        return text === prior.headingText && paint === prior.headingColor;
      });
    const targetChanged = hosts().some(([host, card]) => !isHome(card, screen) && textVisible(host.shadowRoot, card, sentinel));
    return { targetChanged, homeStable };
  }

  function attachShadow(host, html) {
    const root = host.attachShadow({ mode: "open" });
    root.innerHTML = html;
    return root;
  }

  function selfTest() {
    const checks = {};
    checks.hexNormalizes = browserColor("#b42318") === "rgb(180, 35, 24)";
    checks.rgbNormalizes = browserColor("rgb(29, 78, 216)") === "rgb(29, 78, 216)";
    checks.namedNormalizes = browserColor("rgb(180, 35, 24)") === browserColor("#b42318");

    const homeHost = document.createElement("div");
    homeHost.className = "approximate-model-content";
    const home = document.createElement("div");
    home.className = "screen-card selected";
    home.setAttribute("data-id", "/");
    home.append(homeHost);
    const otherHost = document.createElement("div");
    otherHost.className = "approximate-model-content";
    const other = document.createElement("div");
    other.className = "screen-card";
    other.setAttribute("data-id", "/examples.html");
    other.append(otherHost);
    document.body.append(home, other);

    attachShadow(
      homeHost,
      "<style>h1 { color: #112233 } h1::before { content: '#b42318' }</style><h1>Make the code the single source of truth for development and UI.</h1>",
    );
    checks.markupSubstringMisses = colorVisible("route:/", browserColor("#b42318")) === false;
    homeHost.shadowRoot.querySelector("h1").style.color = "#b42318";
    checks.computedHeadingHits = colorVisible("route:/", browserColor("#b42318")) === true;

    const cover = document.createElement("div");
    cover.style.position = "fixed";
    cover.style.inset = "0";
    cover.style.background = "white";
    cover.style.zIndex = "10";
    document.body.append(cover);
    checks.coveredHeadingMisses = colorVisible("route:/", browserColor("#b42318")) === false;
    cover.remove();

    attachShadow(otherHost, "<p>Real-world examples, zero boilerplate. Unrelated probe.</p>");
    const before = [{ id: "/", headingText: homeHost.shadowRoot.querySelector("h1").textContent, headingColor: getComputedStyle(homeHost.shadowRoot.querySelector("h1")).color }];
    const stable = unrelatedState("route:/", before, "Unrelated probe.");
    checks.unrelatedObservesTargetAndHome = stable.targetChanged === true && stable.homeStable === true;
    homeHost.shadowRoot.querySelector("h1").textContent = "changed home";
    const moved = unrelatedState("route:/", before, "Unrelated probe.");
    checks.unrelatedRejectsMovedHome = moved.targetChanged === true && moved.homeStable === false;
    otherHost.shadowRoot.innerHTML = "<style>p::before { content: 'Unrelated probe.' }</style><p>Real-world examples, zero boilerplate.</p>";
    const hidden = unrelatedState("route:/", [{ id: "/", headingText: "changed home", headingColor: before[0].headingColor }], "Unrelated probe.");
    checks.sentinelInStyleMisses = hidden.targetChanged === false;
    const failed = Object.entries(checks).filter(([, ok]) => ok !== true).map(([name]) => name);
    document.documentElement.dataset.probe = JSON.stringify({ ok: failed.length === 0, failed, checks, normalized: browserColor("#b42318") });
    return checks;
  }

  function watch(args) {
    window.__duiRendered = [];
    window.__result = null;
    window.__armed = false;
    window.__observation = { targetChanged: false, homeStable: false };
    const wanted = args.color ? browserColor(args.color) : "";
    const observers = [];
    const observed = new Set();
    let done = false;
    const finish = () => observers.forEach((observer) => observer.disconnect());
    const watchSet = () => (args.mode === "unrelated" ? hosts() : hosts().filter(([, card]) => isHome(card, args.screen)));
    const bind = () => {
      for (const [host] of watchSet()) {
        const root = host.shadowRoot;
        if (!root || observed.has(root)) continue;
        const observer = new MutationObserver(check);
        observer.observe(root, { subtree: true, childList: true, characterData: true, attributes: true });
        observers.push(observer);
        observed.add(root);
      }
    };
    const evaluate = () => {
      if (args.mode === "unrelated") {
        const state = unrelatedState(args.screen, args.before, args.sentinel);
        window.__observation = state;
        return state.targetChanged && state.homeStable;
      }
      if (args.mode === "color") return colorVisible(args.screen, wanted);
      return hosts().some(([host, card]) => isHome(card, args.screen) && textVisible(host.shadowRoot, card, args.marker));
    };
    const publish = (visible, timeClass) => {
      window.__result = {
        dom: visible ? performance.timeOrigin + performance.now() : null,
        paint: visible ? performance.timeOrigin + performance.now() : null,
        visible,
        renders: [...(window.__duiRendered ?? [])],
        observation: { ...window.__observation },
        timeClass,
      };
    };
    function check() {
      bind();
      if (!window.__armed || done || !evaluate()) return;
      done = true;
      finish();
      const dom = performance.timeOrigin + performance.now();
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          const still = evaluate();
          window.__result = {
            dom,
            paint: performance.timeOrigin + performance.now(),
            visible: still,
            renders: [...(window.__duiRendered ?? [])],
            observation: { ...window.__observation },
            timeClass: still ? "measured" : args.mode === "unrelated" ? "unmeasured" : "miss",
          };
        }),
      );
    }
    bind();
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
      finish();
      if (args.mode === "unrelated") window.__observation = unrelatedState(args.screen, args.before, args.sentinel);
      publish(false, args.mode === "unrelated" ? "unmeasured" : "miss");
    }, args.timeout);
  }

  return { browserColor, selfTest, watch };
}

export function readCards() {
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

async function main() {
  const { chromium } = await import("playwright-core");
  const cfg = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
  const project = path.resolve(cfg.project);
  const binary = cfg.binary;
  const lane = cfg.lane;
  const deadline = cfg.deadline ?? 7000;
  const out = path.resolve(cfg.out);
  fs.mkdirSync(out, { recursive: true });
  const home = path.join(out, "home");
  fs.mkdirSync(home, { recursive: true });
  const probeById = loadProbeTable();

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
    const model = JSON.parse(bytes.toString("utf8"));
    return { output: parsed.output, hash: modelHash(model), bytes: bytes.length, model };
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
  const cardRenderers = cardRenderersFromModel(mapped.model);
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
  const probeSource = probePage.toString();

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
        const edit = supplementEdit(edits[index], probeById, width, index);
        const needle = edit.needle;
        const replacement = edit.trace ? edit.marker : edit.replacement;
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
          ({ source: factorySource, args }) => {
            const api = (0, eval)(`(${factorySource})`)();
            api.watch(args);
          },
          {
            source: probeSource,
            args: {
              marker: edit.marker,
              timeout: deadline,
              color: edit.color,
              screen,
              before: before.map((card) => ({ id: card.id, headingText: card.headingText, headingColor: card.headingColor })),
              mode: edit.mode,
              sentinel: edit.sentinel,
            },
          },
        );
        fs.writeFileSync(abs, next);
        const write = performance.timeOrigin + performance.now();
        // Arm only after the write returns so a stale frame cannot latch the clock.
        await page.evaluate(() => {
          window.__armed = true;
        });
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
        const measured = result.visible === true && result.timeClass === "measured" && typeof result.paint === "number";
        const timeClass = measured ? "measured" : result.timeClass === "unmeasured" ? "unmeasured" : "miss";
        samples.push({
          id: edit.id,
          index: index + 1,
          first: index === 0,
          file: edit.file,
          expect: edit.expect,
          visible: measured,
          timeClass,
          totalMs: measured ? result.paint - write : null,
          saveToDomMs: measured ? result.dom - write : null,
          renders: result.renders ?? [],
          uniqueRenders: [...new Set(result.renders ?? [])],
          mountedBefore: before.map((card) => card.id),
          cardRenderers,
          changedCards: pairChanged(before, after),
          observation: result.observation ?? null,
          wire,
          invalidation,
          parsedFiles: editTrace?.parsedFiles?.length ?? null,
          extractMs: editTrace?.extractionMs ?? null,
          freshHash: fresh?.hash ?? null,
          freshError: fresh?.error ?? null,
          watcherHash: watcher?.hash ?? null,
          modelAgrees: Boolean(fresh?.hash && watcher?.hash && fresh.hash === watcher.hash),
          within66: measured && result.paint - write <= 66,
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
  console.log(
    JSON.stringify({
      lane,
      out,
      rows: rows.map((row) => ({ width: row.width, n: row.samples.length, visible: row.samples.filter((sample) => sample.visible).length })),
    }),
  );
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
if (invoked) {
  main().catch((error) => {
    console.error(error);
    process.exit(1);
  });
}
