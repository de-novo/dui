import { requireExecutedScreens } from "./lib/pagesExecutionEvidence.ts";
import { viewportReads } from "./lib/pagesViewportReads.ts";
// Check static landing pages, archive evidence and the shipped GPUI WebAssembly viewer.
import {
  assertGraphScreens,
  bodyClip,
  hasBodyDetail,
  screenRecords,
  screenPlan,
  type SelectedFrame,
  type Screen,
} from "./lib/pagesScreens.ts";
import { verifyLanding } from "./lib/verifyLanding.ts";
import { expandedHeading, type HeadingModel } from "./lib/pagesHeading.ts";
import { assertPublicModel } from "./lib/pagesPublicModel.ts";
import { Ajv2020 } from "ajv/dist/2020.js";
import assert from "node:assert/strict";
import { projects } from "./prepare-showcase.mts";
import { checkCanvas } from "./showcase-canvas.mts";
import { checkPack, measure } from "./showcase-pack.mts";
import type { Comparison } from "./lib/comparison.ts";
import { execFile } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

import { launchChrome } from "../adapters/render-gpui/scripts/chromium.mts";
import { withChromiumPage, type ChromiumPage } from "./chromium-page.mts";

const root = process.cwd();
const validateModel = new Ajv2020({ strict: false }).compile(
  JSON.parse(fs.readFileSync(path.join(root, "schemas/source-model.v1.schema.json"), "utf8")),
);
/** Checks the built pages without a demo beside them. */
const layoutOnly = process.argv.includes("--layout-only");
/** Checks the staged pages. The demo beside them was verified when it was built. */
const pagesOnly = process.argv.includes("--pages-only");
// `npm run build:site` writes the pages; `scripts/stage-pages.mts` adds the demo and the installer.
const siteDir = path.resolve(
  root,
  process.env.DUI_SITE_DIR || (layoutOnly ? "site/dist" : "target/pages"),
);
const demoDir = path.join(siteDir, "demo");
const archiveDir = path.join(demoDir, "archive");

const products = [
  { path: "/en/products/tea", locale: "en", title: "Green tea" },
  { path: "/ko/products/rice", locale: "ko", title: "이천 쌀" },
];

type Entry = {
  key: string;
  comparison?: Comparison;
  comparisonOnly?: boolean;
  captureOnly?: boolean;
};
type Summary = {
  key: string;
  cells: number;
  populated: number;
  readyPreviews: number;
  modelScreens?: number;
  comparison?: boolean;
  comparisonOnly?: boolean;
  captureOnly?: boolean;
};
const plans = new Map<string, Map<number, ReturnType<typeof screenPlan>>>();
function verifyArchives(): Summary[] {
  const runsPath = path.join(archiveDir, "runs.json");
  if (!fs.existsSync(runsPath)) {
    throw new Error(`Missing ${runsPath}; run npm run build:pages-demo first`);
  }
  const runs = JSON.parse(fs.readFileSync(runsPath, "utf8")) as Entry[];
  if (runs.length === 0) throw new Error("runs.json is empty");

  assert(!runs.some((run) => run.key === "locale-products"), "Local fixture in public runs");
  assert(
    !fs.lstatSync(path.join(archiveDir, "locale-products"), { throwIfNoEntry: false }),
    "Stale local fixture in public archive",
  );
  return verifyRuns(runs);
}

function verifyRuns(runs: Entry[]): Summary[] {
  const summary: Summary[] = [];
  assert.equal(new Set(runs.map((r) => r.key)).size, runs.length, "Duplicate run keys");
  for (const run of runs) {
    const dir = path.join(archiveDir, run.key);
    const spec = projects.find((p) => p.key === run.key);
    if (spec?.canvasSha256) {
      assert(
        !run.comparisonOnly && !run.comparison && run.captureOnly,
        run.key + " must be captureOnly",
      );
      checkCanvas(spec, dir);
    } else if (spec) {
      assert.deepEqual(run.comparison, checkPack(spec, dir), run.key + " invalid comparison");
      assert.equal(Boolean(run.comparisonOnly), !spec.archive);
      assert(!run.captureOnly, run.key + " must provide model artifacts");
      if (run.comparisonOnly) {
        summary.push({
          key: run.key,
          cells: 0,
          populated: 0,
          readyPreviews: 0,
          comparison: true,
          comparisonOnly: true,
        });
        continue;
      }
    } else assert(!run.comparisonOnly && !run.comparison);
    const graphPath = path.join(dir, "graph.json");
    if (!fs.existsSync(graphPath)) {
      throw new Error(`Missing graph.json for ${run.key}`);
    }
    const graph = JSON.parse(fs.readFileSync(graphPath, "utf8")) as {
      screenDiscovery?: { routeStates?: { rows?: Array<{ path: string }> } };
      edges?: Array<{ kind: string; source: string; target: string }>;
      nodes?: Array<{
        sourcePreview?: { status?: string; scene?: { frames?: unknown[] } };
      }>;
      cells?: Array<{
        image?: string | null;
        renderTree?: Array<{ tag?: string; text?: string }>;
        locale?: string;
        width?: number;
        path?: string;
        scenario?: string;
        status?: string;
      }>;
    };
    const capturePath = path.join(dir, "capture.json");
    assertPublicModel(graph, [root, os.homedir()]);
    for (const name of ["capture.json", "audit.json", "overview.json"]) {
      const file = path.join(dir, name);
      if (fs.existsSync(file))
        assertPublicModel(JSON.parse(fs.readFileSync(file, "utf8")), [root, os.homedir()]);
    }
    for (const name of [
      "snapshot.json",
      "browserless-next",
      "browserless-dom.json",
      "executed-document.json",
    ])
      assert(!fs.existsSync(path.join(dir, name)), run.key + "/" + name);
    const inputs = path.join(dir, "source-inputs.json");
    if (run.key === "workspace")
      assert.deepEqual(
        fs.readFileSync(inputs),
        fs.readFileSync(
          path.join(root, "adapters/render-gpui/fixtures/showcase/workspace/source-inputs.json"),
        ),
      );
    else assert(!fs.existsSync(inputs), run.key);
    const cells: NonNullable<typeof graph.cells> = fs.existsSync(capturePath)
      ? JSON.parse(fs.readFileSync(capturePath, "utf8")).cells
      : (graph.cells ?? []);
    let modelScreens: number | undefined;
    if (!run.captureOnly) {
      let source: Parameters<typeof requireExecutedScreens>[0] = [];
      let primary: Screen[] = [];
      const variants = new Map<number, ReturnType<typeof screenPlan>>();
      plans.set(run.key, variants);
      for (const name of [
        "source-model.json",
        "expanded-model.json",
        "expanded-model-1440x920.json",
      ]) {
        const modelPath = path.join(dir, name);
        assert(fs.existsSync(modelPath), `Missing ${name} for GPUI project ${run.key}`);
        const model = JSON.parse(fs.readFileSync(modelPath, "utf8")) as {
          environment?: { scrollbar?: { type: string } };
        } & HeadingModel;
        assert(
          Array.isArray(model.screens) &&
            model.screens.length > 0 &&
            Array.isArray(model.components) &&
            model.components.length > 0,
          run.key + "/" + name,
        );
        assertPublicModel(model, [root, os.homedir()]);
        assert(
          validateModel(model),
          run.key + "/" + name + " " + JSON.stringify(validateModel.errors?.slice(0, 2)),
        );
        if (name !== "source-model.json")
          assert.equal(model.environment?.scrollbar?.type, "overlay", run.key + "/" + name);
        if (run.key === "locale-products" && name !== "source-model.json") {
          for (const product of products)
            assert.equal(
              expandedHeading(model, product.path),
              product.title,
              name + " " + product.path,
            );
        }
        const archive = model as unknown as Parameters<typeof requireExecutedScreens>[1];
        if (name === "source-model.json") {
          source = archive.screens;
          assertGraphScreens(graph, source, run.key);
        } else {
          const counts = requireExecutedScreens(source, archive, run.key + "/" + name);
          console.log("[pages-execution]", run.key, name, counts);
          const records = screenRecords(model as Parameters<typeof screenRecords>[0]);
          if (name === "expanded-model.json") {
            primary = records;
            modelScreens = records.length;
          }
          variants.set(name === "expanded-model.json" ? 390 : 1440, screenPlan(primary, records));
        }
      }
      if (run.key === "workspace" || run.key === "dispatch") {
        assert.equal(cells.length, 0);
        summary.push({ key: run.key, cells: 0, populated: 0, readyPreviews: 0, modelScreens });
        continue;
      }
    }
    if (run.key === "locale-products") {
      assert.deepEqual(
        graph.screenDiscovery?.routeStates?.rows?.map((row) => row.path).sort(),
        products.map((product) => product.path),
        "Both URLs must come from the build",
      );
      assert.equal(cells.length, 4);
      for (const [index, product] of products.entries()) {
        const other = products[1 - index]!;
        assert(
          graph.edges?.some(
            (edge) =>
              edge.kind === "linksTo" &&
              edge.source === "route:" + product.path &&
              edge.target === "route:" + other.path,
          ),
          "Missing product link from " + product.path,
        );
        for (const width of [390, 1440]) {
          const cell = cells.find((c) => c.path === product.path && c.width === width);
          assert(cell?.image && cell.status === "verified", product.path + " at " + width);
          assert.equal(cell.locale, product.locale);
          assert.equal(cell.renderTree?.find((node) => node.tag === "h1")?.text, product.title);
        }
      }
    }
    if (run.key === "native-source-preview") {
      assert(run.captureOnly, "native-source-preview must be captureOnly");
      // An attached recording keeps its runtime as the cell scenario.
      const runtimes = cells.map((cell) => `${cell.scenario}:${cell.status}`).sort();
      if (runtimes.join() !== "android:unverified,ios:unverified")
        throw new Error("Expected unverified iOS and Android captures, got " + runtimes.join());
    }
    let populated = 0;
    for (const cell of cells) {
      if (cell.image) {
        const imgPath = path.join(dir, cell.image);
        if (!fs.existsSync(imgPath) || fs.statSync(imgPath).size < 1000) {
          throw new Error(`Missing or empty PNG ${cell.image} in ${run.key}`);
        }
      }
      if (Array.isArray(cell.renderTree) && cell.renderTree.length >= 10) {
        populated += 1;
      }
    }
    const readyPreviews = (graph.nodes ?? []).filter(
      (node) =>
        node.sourcePreview?.status === "ready" &&
        Array.isArray(node.sourcePreview.scene?.frames) &&
        node.sourcePreview.scene.frames.length >= 2,
    ).length;
    const nativeDeclarations = (graph.nodes ?? []).filter(
      (node) => (node as { nativeSource?: unknown }).nativeSource,
    ).length;
    if (run.key === "home-assistant-ios") {
      assert(run.captureOnly, "home-assistant-ios must be captureOnly");
      const shots = cells.filter((cell) => cell.scenario === "ios" && cell.status === "unverified");
      if (nativeDeclarations < 200 || shots.length < 1 || shots.length !== cells.length)
        throw new Error(
          `home-assistant-ios: expected 200+ declarations and unverified iOS captures, got ${nativeDeclarations} and ${cells.length} cells`,
        );
    }
    if (populated < 2 && readyPreviews < 2 && nativeDeclarations < 2) {
      throw new Error(
        `Self-dogfood gate failed: ${run.key} has only ${populated}/${cells.length} populated cells and ${readyPreviews} ready source previews (blank capture detected)`,
      );
    }
    summary.push({
      key: run.key,
      cells: cells.length,
      populated,
      readyPreviews,
      ...(modelScreens !== undefined ? { modelScreens } : {}),
      comparison: !!run.comparison,
      ...(run.captureOnly ? { captureOnly: true } : {}),
    });
  }
  return summary;
}

function mimeType(filePath: string): string {
  if (filePath.endsWith(".wasm")) return "application/wasm";
  if (filePath.endsWith(".html")) return "text/html; charset=utf-8";
  if (filePath.endsWith(".css")) return "text/css; charset=utf-8";
  if (filePath.endsWith(".js") || filePath.endsWith(".mjs"))
    return "application/javascript; charset=utf-8";
  if (filePath.endsWith(".json")) return "application/json; charset=utf-8";
  if (filePath.endsWith(".png")) return "image/png";
  if (filePath.endsWith(".webp")) return "image/webp";
  if (filePath.endsWith(".svg")) return "image/svg+xml";
  return "application/octet-stream";
}

function startStaticServer(): Promise<{ server: http.Server; port: number }> {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = decodeURIComponent((req.url || "/").split("?")[0] || "/");
      let rel = urlPath.replace(/^\/+/, "");
      if (!rel || rel.endsWith("/")) rel += "index.html";
      const filePath = path.resolve(siteDir, rel);
      if (
        !filePath.startsWith(siteDir) ||
        !fs.existsSync(filePath) ||
        fs.statSync(filePath).isDirectory()
      ) {
        res.writeHead(404);
        res.end("Not Found");
        return;
      }
      res.writeHead(200, { "content-type": mimeType(filePath) });
      fs.createReadStream(filePath).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      if (!addr || typeof addr === "string") {
        reject(new Error("Failed to bind static server"));
        return;
      }
      resolve({ server, port: addr.port });
    });
  });
}

// Runs in Chromium after navigation. Compare the rendered boxes so the test
// follows the current gutter, font, language and action count.
async function checkContentPage() {
  if (location.pathname === "/showcase.html") {
    const showcaseTabs = Array.from(
      document.querySelectorAll<HTMLButtonElement>("[data-showcase-tab]"),
    );
    const showcaseImg = document.querySelector<HTMLImageElement>("[data-showcase-img]");
    if (showcaseTabs.length > 0 && showcaseImg) {
      const activeTab =
        showcaseTabs.find((tab) => tab.getAttribute("aria-selected") === "true") ??
        showcaseTabs[0]!;
      for (const tab of showcaseTabs) {
        tab.click();
        showcaseImg.loading = "eager";
        await showcaseImg.decode();
        if (showcaseImg.naturalWidth === 0) {
          throw Error(`Broken showcase image for tab: ${tab.textContent?.trim()}`);
        }
      }
      activeTab.click();
    }
    const previews = document.querySelectorAll<HTMLAnchorElement>("#ios-examples .native-preview");
    if (!previews.length) throw Error("Missing native example previews");
    for (const preview of previews) {
      const image = preview.querySelector("img")!;
      image.loading = "eager";
      await image.decode();
      if (
        image.currentSrc !== preview.href ||
        image.naturalWidth !== Number(image.getAttribute("width")) ||
        image.naturalHeight !== Number(image.getAttribute("height"))
      ) {
        throw Error(`Native example does not open its full-resolution capture: ${preview.href}`);
      }
    }
  }
  const rect = (selector: string) => document.querySelector(selector)!.getBoundingClientRect();
  const language = document.querySelector<HTMLSelectElement>("[data-lang-select]")!;
  const original = language.value;
  try {
    for (const option of language.options) {
      language.value = option.value;
      language.dispatchEvent(new Event("change", { bubbles: true }));
      if (location.pathname === "/showcase.html") {
        const ref = document.querySelector("[data-install-ref]")?.textContent?.trim();
        const guide = document.querySelector<HTMLAnchorElement>("[data-install-guide]");
        const quickstart = document.querySelector<HTMLAnchorElement>("[data-quickstart-guide]");
        const file = option.value === "en" ? "README.md" : `README.${option.value}.md`;
        if (!ref || guide?.href !== `https://github.com/de-novo/dui/blob/${ref}/${file}`) {
          throw Error(`Release guide must match the install ref and language: ${guide?.href}`);
        }
        if (quickstart?.href !== `https://github.com/de-novo/dui/blob/main/${file}#first-run`) {
          throw Error(`Quickstart must open the tested instructions: ${quickstart?.href}`);
        }
      }
      const content = rect("main > :first-child");
      const header = rect(".site-header");
      const brand = rect(".brand");
      const actions = rect(".header-actions");
      const viewport = document.documentElement.clientWidth;
      const main = document.querySelector("main")!;
      const rightEdge =
        main.getBoundingClientRect().right - parseFloat(getComputedStyle(main).paddingRight);
      if (
        Math.abs(brand.left - content.left) > 1 ||
        Math.abs(actions.right - rightEdge) > 1 ||
        Math.abs(brand.top + brand.height / 2 - (actions.top + actions.height / 2)) > 1 ||
        content.top <= header.bottom ||
        document.documentElement.scrollWidth > viewport + 1
      ) {
        throw Error(
          `Misaligned or overflowing layout: ${location.pathname}, ${option.value}, ${viewport}px`,
        );
      }
      const nav = rect(".site-nav");
      for (const link of document.querySelectorAll(".site-nav a")) {
        const bounds = link.getBoundingClientRect();
        if (bounds.left < nav.left - 1 || bounds.right > nav.right + 1) {
          throw Error(`Navigation link requires scrolling: ${link.textContent} at ${viewport}px`);
        }
      }
      for (const command of document.querySelectorAll(".card > pre.code-block:last-child")) {
        const card = command.parentElement!;
        const style = getComputedStyle(card);
        const bottom =
          card.getBoundingClientRect().bottom -
          parseFloat(style.paddingBottom) -
          parseFloat(style.borderBottomWidth);
        if (Math.abs(command.getBoundingClientRect().bottom - bottom) > 1) {
          throw Error(`Command panel above its card footer at ${viewport}px`);
        }
      }
      for (const button of document.querySelectorAll("main .cta-row .btn")) {
        const range = document.createRange();
        range.selectNodeContents(button);
        const text = range.getBoundingClientRect();
        const box = button.getBoundingClientRect();
        if (
          text.left < box.left - 1 ||
          text.right > box.right + 1 ||
          text.top < box.top - 1 ||
          text.bottom > box.bottom + 1
        ) {
          throw Error(`Clipped action: ${button.textContent?.trim()} at ${viewport}px`);
        }
      }
    }
    const theme = document.querySelector<HTMLButtonElement>("[data-theme-toggle]")!;
    const checkScheme = () => {
      const expected = document.documentElement.dataset.theme ?? "dark";
      if (getComputedStyle(document.documentElement).colorScheme !== expected) {
        throw Error(`Native controls do not match the ${expected} theme`);
      }
    };
    checkScheme();
    theme.click();
    try {
      checkScheme();
    } finally {
      theme.click();
    }
  } finally {
    language.value = original;
    language.dispatchEvent(new Event("change", { bubbles: true }));
  }
}

// All public content pages use the same stylesheet. Chromium resolves its media
// lengths (including rem) in CSS pixels, so the probes follow stylesheet edits.
async function contentWidths(page: ChromiumPage, url: string) {
  await page.call("DOM.enable");
  await page.call("CSS.enable");
  await page.call("Page.navigate", { url });
  await page.call("Runtime.evaluate", {
    expression:
      'document.readyState === "complete" || new Promise(resolve => addEventListener("load", () => resolve(true), { once: true }))',
    awaitPromise: true,
  });
  const { medias } = (await page.call("CSS.getMediaQueries")) as {
    medias: Array<{
      mediaList?: Array<{ expressions: Array<{ feature: string; computedLength?: number }> }>;
    }>;
  };
  await page.call("CSS.disable");
  await page.call("DOM.disable");
  const widths = new Set([320, 390, 768, 1440]);
  for (const media of medias.flatMap((rule) => rule.mediaList ?? [])) {
    for (const { feature, computedLength } of media.expressions) {
      if (computedLength === undefined || !["width", "min-width", "max-width"].includes(feature))
        continue;
      const boundary = Math.floor(computedLength);
      for (const width of [boundary - 1, boundary, boundary + 1]) {
        if (width >= 320 && width <= 1440) widths.add(width);
      }
    }
  }
  return [...widths].sort((a, b) => a - b);
}

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const reply = await page.call("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (reply.exceptionDetails) throw Error(JSON.stringify(reply.exceptionDetails));
  return (reply.result as { value: T }).value;
}

async function navigate(page: ChromiumPage, url: string, width: number, height: number) {
  // Hidden targets can receive input while animation frames stay suspended.
  await page.call("Emulation.setFocusEmulationEnabled", { enabled: true });
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await page.call("Page.navigate", { url });
  await evaluate(
    page,
    'document.readyState === "complete" || new Promise(resolve => addEventListener("load", () => resolve(true), {once:true}))',
  );
}

/** The smoke needs WebGL, which headless Chromium only offers on machines without a GPU with these. */
const SOFTWARE_WEBGL = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

function verifyLandingPage(port: number) {
  const base = "http://127.0.0.1:" + port;
  return withChromiumPage(
    (page) =>
      verifyLanding(
        {
          page,
          navigate: (url, width, height) => navigate(page, url, width, height),
          evaluate: (expression) => evaluate(page, expression),
          checkLinks: () => checkLinks(page, base),
        },
        base + "/",
        siteDir,
      ),
    { extraArgs: SOFTWARE_WEBGL },
  );
}

/** Decodes every image and resolves every link of the current page. */
async function checkLinks(page: ChromiumPage, base: string) {
  const links = await evaluate<string[]>(
    page,
    `(async () => {
          if (document.documentElement.scrollWidth > innerWidth) throw Error("Horizontal overflow");
          for (const image of document.images) { image.loading = "eager"; await image.decode(); }
          return [...document.links].map(a => {
            const url = new URL(a.href);
            if (url.origin === location.origin && url.pathname === location.pathname && url.hash && !document.getElementById(url.hash.slice(1))) throw Error("Missing " + a.href);
            return url.href;
          });
        })()`,
  );
  for (const href of links) {
    const url = new URL(href);
    if (url.origin !== base || (layoutOnly && url.pathname.startsWith("/demo/"))) continue;
    const local = path.join(
      siteDir,
      decodeURIComponent(url.pathname),
      url.pathname.endsWith("/") ? "index.html" : "",
    );
    assert(fs.statSync(local).isFile(), href);
  }
  return links;
}

async function verifyContent(port: number) {
  return withChromiumPage(async (page) => {
    const base = "http://127.0.0.1:" + port;
    const widths = await contentWidths(page, base + "/showcase.html");
    for (const file of ["showcase.html", "architecture.html", "cli.html", "examples.html"]) {
      for (const width of widths) {
        await navigate(page, base + "/" + file, width, width < 768 ? 844 : 920);
        await evaluate(page, "(" + checkContentPage.toString() + ")()");
        if (width !== 390 && width !== 1440) continue;
        const links = await checkLinks(page, base);
        if (file === "showcase.html") assert(links.includes(base + "/demo/"), file);
      }
    }
    // Recompute the pinned evidence independently of the GPUI application.
    if (!layoutOnly && !pagesOnly) {
      const runs: Entry[] = JSON.parse(fs.readFileSync(path.join(archiveDir, "runs.json"), "utf8"));
      for (const run of runs) {
        for (const frame of run.comparison?.frames ?? []) {
          const files = [
            frame.original,
            ...(frame.reconstruction ? [frame.reconstruction.image] : []),
          ];
          const changed = await measure(
            page,
            files.map((file) => fs.readFileSync(path.join(archiveDir, run.key, file))),
          );
          assert.equal(
            changed,
            frame.reconstruction?.changedPixels ?? 0,
            run.key + " pixel count mismatch",
          );
        }
      }
    }
    return widths;
  });
}

type State = SelectedFrame & {
  viewport: [number, number];
  ready: boolean;
  loading?: boolean;
  renderer: string;
  error?: string;
  pan: [number, number];
  activeProject: string;
  memory: number;
  cards: number;
  painted: number;
  inView: string[];
  inexact: number;
  visible: number;
  filter: string;
  tab: string;
  projects: { key: string }[];
  selection?: { route: string; error?: string; waiting: boolean };
  theme: string;
  hasDiff: boolean;
  commentCount: number;
};

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
async function verifyDemo(port: number, width: number, height: number, siteCards: number) {
  const page = await launchChrome(width, height);
  try {
    const errors = page.errors;
    const requests = new Set<string>();
    const reads = viewportReads();
    const switchPaints: { project: string; width: number; elapsedMs: number }[] = [];
    page.ws.addEventListener("message", (event) => {
      const { method, params } = JSON.parse(String(event.data));
      if (method === "Network.requestWillBeSent") {
        const file = new URL(params.request.url).pathname;
        reads.request(file);
        requests.add(file);
        if (/\.png$/i.test(file)) errors.push(file);
      }
      if (method === "Network.loadingFailed" && !params.canceled) errors.push(params.errorText);
      if (
        (method === "Runtime.consoleAPICalled" && params.type === "error") ||
        (method === "Log.entryAdded" && params.entry.level === "error")
      )
        errors.push(JSON.stringify(params));
    });
    await page.call("Log.enable");
    await page.call("Page.addScriptToEvaluateOnNewDocument", {
      source: `
      addEventListener("TrunkApplicationStarted", e => {
        window.memories = Object.values(e.detail.wasm).filter(v => v instanceof WebAssembly.Memory);
      }, {once:true});
    `,
    });
    await navigate(page, "http://127.0.0.1:" + port + "/demo/", width, height);
    async function waitFor(check: (s: State) => boolean, timeout = 60000, label = "") {
      const end = Date.now() + timeout;
      let state;
      do {
        assert.deepEqual(errors, []);
        state = await evaluate<State>(
          page,
          'JSON.parse(document.documentElement?.dataset?.duiGpui || "{}")',
        );
        if (state.error) throw Error(state.error);
        if (state.ready && !state.loading && check(state)) return state;
        await pause(80);
      } while (Date.now() < end);
      throw Error("GPUI state timeout: " + label + check.toString() + " " + JSON.stringify(state));
    }
    async function key(key: string, code: string) {
      await page.call("Input.dispatchKeyEvent", {
        type: "keyDown",
        key,
        code,
        text: key.length === 1 ? key : "",
      });
      await page.call("Input.dispatchKeyEvent", { type: "keyUp", key, code });
    }
    async function clickControl(id: "find" | "viewport" | "theme") {
      const point = await evaluate<{ x: number; y: number }>(
        page,
        `(() => {
        const control = document.getElementById("${id}");
        const box = control.getBoundingClientRect();
        const x = box.left + box.width / 2, y = box.top + box.height / 2;
        if(document.elementFromPoint(x,y)!==control) throw Error("Obscured control: " + control.id);
        return {x,y};
      })()`,
      );
      for (const type of ["mousePressed", "mouseReleased"])
        await page.call("Input.dispatchMouseEvent", {
          type,
          ...point,
          button: "left",
          clickCount: 1,
        });
    }
    const initial = await waitFor((s) => s.painted > 0);
    assert.equal(initial.renderer, "gpui");
    assert.equal(initial.activeProject, "workspace");
    assert.equal(initial.cards, 4);
    assert.equal(initial.painted, initial.cards);
    const runs: Entry[] = JSON.parse(fs.readFileSync(path.join(archiveDir, "runs.json"), "utf8"));
    const expectedProjects = runs
      .filter((r) => !r.comparisonOnly && !r.captureOnly)
      .map((r) => r.key);
    assert.deepEqual(
      initial.projects.map((p) => p.key),
      expectedProjects,
    );
    for (const run of runs.filter((r) => r.comparisonOnly || r.captureOnly)) {
      assert(!requests.has("/demo/archive/" + run.key + "/graph.json"));
    }
    assert(initial.hasDiff && initial.commentCount > 0);
    assert(requests.has("/demo/archive/runs.json"));
    for (const project of ["workspace", "dispatch", "dui-site"]) {
      assert(initial.projects.some((p) => p.key === project));
    }
    assert.deepEqual(initial.viewport, [width, height]);
    reads.painted("workspace", width);
    assert(!requests.has("/demo/archive/workspace/source-model.json"), "workspace");
    const metrics = await evaluate(
      page,
      `(() => {
      const canvas = document.querySelector("canvas");
      if (!canvas?.width || !canvas.height || !window.memories?.length) throw Error("Missing WASM canvas or memory");
      for (const el of document.querySelectorAll("#tools > *")) {
        const box = el.getBoundingClientRect();
        if (!box.width || box.left < 0 || box.right > innerWidth || box.bottom > innerHeight) throw Error("Clipped " + el.id);
      }
      return {visibility:document.visibilityState,crossOriginIsolated,sharedMemories: memories.filter(m => !(m.buffer instanceof ArrayBuffer)).length,
        overflow:document.documentElement.scrollWidth-innerWidth, width:innerWidth,height:innerHeight};
    })()`,
    );
    assert.deepEqual(metrics, {
      visibility: "visible",
      crossOriginIsolated: false,
      sharedMemories: 0,
      overflow: 0,
      width,
      height,
    });
    const evidence = process.env.DUI_DEMO_FRAMES;
    const ossKeys = new Set(projects.filter((p) => p.archive).map((p) => p.key));
    async function capture(name: string, checkNonBlank = false) {
      if (!evidence && !checkNonBlank) return;
      await pause(320);
      const { data } = await page.call("Page.captureScreenshot", {
        format: "png",
        captureBeyondViewport: false,
      });
      if (checkNonBlank) {
        // Sample the composited map below the toolbar. A cleared GPU back buffer
        // cannot be reliably read through canvas.toDataURL().
        const colors = await evaluate<number>(
          page,
          `(async () => {
          const bytes = Uint8Array.from(atob("${data}"), c => c.charCodeAt(0));
          const image = await createImageBitmap(new Blob([bytes], {type:"image/png"}));
          const ctx = new OffscreenCanvas(200,200).getContext("2d");
          ctx.drawImage(image,0,110,image.width,image.height-185,0,0,200,200);
          return new Set(new Uint32Array(ctx.getImageData(0,0,200,200).data.buffer)).size;
        })()`,
        );
        assert(colors > 40, `Blank GPUI map for ${name}: ${colors} colors`);
      }
      if (evidence)
        fs.writeFileSync(
          path.join(evidence, width + "-" + name + ".png"),
          Buffer.from(String(data), "base64"),
        );
    }
    await capture("map", true);
    await clickControl("find");
    await page.call("Input.insertText", { text: "overview" });
    await waitFor((s) => s.filter === "overview" && s.visible === 1);
    await capture("search");
    await key("Escape", "Escape");
    await waitFor((s) => !s.filter && s.visible === initial.cards);
    await key("ArrowRight", "ArrowRight");
    const focused = await waitFor((s) => s.selection?.route === "/orders" && !s.selection.error);
    const center = { x: width / 2, y: height / 2 };
    await page.call("Input.dispatchMouseEvent", {
      type: "mousePressed",
      ...center,
      button: "left",
      buttons: 1,
      clickCount: 1,
    });
    const end = { ...center, y: center.y - 64 };
    await page.call("Input.dispatchMouseEvent", {
      type: "mouseMoved",
      ...end,
      button: "left",
      buttons: 1,
    });
    await page.call("Input.dispatchMouseEvent", {
      type: "mouseReleased",
      ...end,
      button: "left",
      clickCount: 1,
    });
    await waitFor((s) => s.selection?.route === "/orders" && s.pan[1] < focused.pan[1]);
    const screenResults: {
      project: string;
      id: string;
      route: string;
      provenance: string;
      kind: string;
      heldBytes: number;
      elapsedMs: number;
    }[] = [];
    let remainingMs = 180000;
    async function inspectScreens(project: string) {
      const plan = plans.get(project)?.get(width);
      assert(plan?.length, "Missing viewport plan for " + project);
      const start = performance.now();
      for (const record of plan) {
        const selectedAt = performance.now();
        const label = project + " " + width + " " + record.id;
        assert(performance.now() - start < remainingMs, "Screen audit budget exceeded at " + label);
        await evaluate(
          page,
          'window.__duiGpuiDispatch("select",' + JSON.stringify(record.value) + ")",
        );
        const state = await waitFor(
          (s) =>
            s.activeProject === project &&
            s.viewport[0] === width &&
            s.viewport[1] === height &&
            s.selected === record.index,
          5000,
          label,
        );
        assert.equal(state.cards, plan.length, label);
        // A selected frame paints first. A neighbouring card can wait for memory
        // until the next selection, even after this screen has its exact picture.
        const painted = await waitFor(
          (s) =>
            s.activeProject === project &&
            s.selected === record.index &&
            s.selection?.route === record.route &&
            !s.selection.error &&
            s.selection.waiting === false &&
            s.inView[0] === record.id &&
            s.inexact === 0 &&
            s.painted > 0,
          remainingMs - (performance.now() - start),
          label,
        );
        const elapsedMs = Math.round(performance.now() - selectedAt);
        const clip = bodyClip(painted, record, width, height);
        await evaluate(
          page,
          "new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))",
        );
        const { data } = await page.call("Page.captureScreenshot", {
          format: "png",
          clip,
          captureBeyondViewport: false,
        });
        const detail = await evaluate<boolean>(
          page,
          `(async()=>{
          const bytes=Uint8Array.from(atob("${data}"),c=>c.charCodeAt(0));
          const image=await createImageBitmap(new Blob([bytes],{type:"image/png"}));
          const ctx=new OffscreenCanvas(image.width,image.height).getContext("2d");
          ctx.drawImage(image,0,0);
          const pixels=ctx.getImageData(0,0,image.width,image.height);
          image.close();
          return (${hasBodyDetail.toString()})(pixels.data,pixels.width);
        })()`,
        );
        assert(detail, "Blank selected screen body: " + label);
        screenResults.push({
          project,
          id: record.id,
          route: record.route,
          kind: record.kind,
          provenance: record.provenance,
          heldBytes: painted.memory,
          elapsedMs,
        });
      }
      remainingMs -= performance.now() - start;
    }
    async function checkViewports(projectKey: string, loaded: State, route?: string) {
      assert.deepEqual(loaded.viewport, [width, height]);
      reads.painted(projectKey, width);
      const selected = loaded.selected;
      const identity = route ?? loaded.selection?.route;
      const other = width === 390 ? ([1440, 920] as const) : ([390, 844] as const);
      for (const [w, h] of [other, [width, height]] as const) {
        const start = performance.now();
        await clickControl("viewport");
        const painted = await waitFor(
          (s) =>
            s.activeProject === projectKey &&
            s.viewport[0] === w &&
            s.viewport[1] === h &&
            s.painted > 0,
        );
        switchPaints.push({
          project: projectKey,
          width: w,
          elapsedMs: Math.round(performance.now() - start),
        });
        reads.painted(projectKey, w);
        assert(!painted.selection?.error, projectKey);
        assert.equal(painted.selected, selected, projectKey);
        assert.equal(painted.selection?.route, identity, projectKey);
        assert.equal(painted.cards, loaded.cards, projectKey);
        if (w === 1440 && ossKeys.has(projectKey)) await capture(projectKey + "-wide");
        if (w === width) {
          await inspectScreens(projectKey);
          if (route) {
            await evaluate(
              page,
              'window.__duiGpuiDispatch("select",' + JSON.stringify(route) + ")",
            );
            await waitFor((s) => s.selection?.route === route && !s.selection.error);
          }
        }
        reads.painted(projectKey, w);
      }
    }
    await checkViewports("workspace", focused, "/orders");
    await capture("inspect");
    for (const [code, tab] of [
      ["2", "diff"],
      ["3", "comments"],
      ["1", "inspect"],
    ] as const) {
      await key(code, "Digit" + code);
      await waitFor((s) => s.tab === tab);
      if (tab !== "inspect") await capture(tab);
    }
    await key("p", "KeyP");
    assert.deepEqual(
      (
        await waitFor(
          (s) => s.activeProject === "dispatch" && s.cards === 3 && s.painted === s.cards,
        )
      ).viewport,
      [width, height],
    );
    reads.painted("dispatch", width);
    await capture("dispatch");
    await evaluate(page, 'window.__duiGpuiDispatch("project","dui-site")');
    assert.deepEqual(
      (
        await waitFor(
          (s) => s.activeProject === "dui-site" && s.cards === siteCards && s.painted === s.cards,
        )
      ).viewport,
      [width, height],
    );
    reads.painted("dui-site", width);
    await capture("site");

    // Hard CI gate: EVERY project exposed in the GPUI project switcher must load
    // expanded-model.json (never source-model.json fallback) and paint >= 1 real
    // non-error model screen (never 100% blank unverified · not-rendered cards).
    const projectStates: Record<string, { cards: number; painted: number }> = {
      workspace: { cards: initial.cards, painted: initial.painted },
    };
    let checkedOssScreenshot = false;
    for (const projectKey of expectedProjects) {
      if (projectKey === "workspace") continue;
      await evaluate(page, `window.__duiGpuiDispatch("project", ${JSON.stringify(projectKey)})`);
      const loaded = await waitFor(
        (s) => s.activeProject === projectKey && s.cards > 0 && s.painted > 0,
      );
      assert(
        loaded.painted >= 1,
        `GPUI project ${projectKey} painted 0/${loaded.cards} model screens`,
      );
      assert(
        !requests.has("/demo/archive/" + projectKey + "/source-model.json"),
        `${projectKey} must not fall back to source-model.json`,
      );
      await checkViewports(projectKey, loaded);
      projectStates[projectKey] = { cards: loaded.cards, painted: loaded.painted };
      if (ossKeys.has(projectKey) && (!checkedOssScreenshot || evidence)) {
        await capture(projectKey, !checkedOssScreenshot);
        checkedOssScreenshot = true;
      }
    }
    const override = width === 390 ? 1440 : 390;
    await clickControl("viewport");
    await waitFor((s) => s.viewport[0] === override && s.painted > 0);
    await evaluate(page, 'window.__duiGpuiDispatch("project","workspace")');
    const revisited = await waitFor((s) => s.activeProject === "workspace" && s.painted > 0);
    assert.equal(revisited.viewport[0], override);
    reads.painted("workspace", override);
    await clickControl("theme");
    await waitFor((s) => s.theme !== initial.theme);
    assert.deepEqual(errors, []);
    return {
      width,
      height,
      metrics,
      projects: initial.projects.length,
      painted: initial.painted,
      projectStates,
      screenResults,
      switchPaints,
      errors,
    };
  } finally {
    page.ws.close();
    // Chrome can still write profile data after SIGTERM on macOS.
    if (page.chrome.exitCode === null && page.chrome.signalCode === null) {
      await new Promise<void>((resolve) => {
        page.chrome.once("exit", () => resolve());
        page.chrome.kill("SIGTERM");
        const timer = setTimeout(() => page.chrome.kill("SIGKILL"), 5000);
        timer.unref();
        page.chrome.once("exit", () => clearTimeout(timer));
      });
    }
    page.chrome.stderr.destroy();
  }
}

// Run dui without blocking this process: its own static server must keep answering dui's browser.
function dui(binary: string, args: string[], env: NodeJS.ProcessEnv) {
  return new Promise<{ status: number; stdout: string; stderr: string }>((resolve, reject) => {
    execFile(
      binary,
      args,
      { encoding: "utf8", env, maxBuffer: 64 * 1024 * 1024 },
      (error, stdout, stderr) => {
        const status = error ? (typeof error.code === "number" ? error.code : -1) : 0;
        if (error && status === -1) reject(error);
        else resolve({ status, stdout, stderr });
      },
    );
  });
}

async function dogfoodAudit(port: number) {
  const binary = [process.env.DUI_BIN, "target/release/dui", "target/debug/dui"]
    .filter((candidate): candidate is string => Boolean(candidate))
    .map((candidate) => path.resolve(root, candidate))
    .find((candidate) => fs.existsSync(candidate));
  if (!binary) throw new Error("Build dui before verifying Pages: the self-audit runs it");
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "dui-dogfood-home-"));
  const project = fs.mkdtempSync(path.join(os.tmpdir(), "dui-dogfood-"));
  // The viewer plugin's keyboard rules need the Tab walk, which dui only records on request.
  const env = { ...process.env, HOME: home, DUI_KEYBOARD_EVIDENCE: "1" };
  const failures: string[] = [];
  let cells = 0;
  const routes = new Set(
    fs
      .readdirSync(siteDir)
      .filter((file) => file.endsWith(".html"))
      .map((file) => "/" + file),
  );
  // The design audit checks HTML. GPUI has its own frame and input probes above.
  try {
    fs.writeFileSync(path.join(project, "dui.json"), JSON.stringify({ maxRoutes: 1 }));
    for (const key of routes) {
      const url = "http://127.0.0.1:" + port + key;
      const mapped = await dui(binary, ["map", project, "--url", url, "--capture"], env);
      if (mapped.status !== 0 && !mapped.stdout.trim())
        throw new Error(`dui map failed for ${key}: ${mapped.stderr}`);
      const run = JSON.parse(mapped.stdout);
      cells += run.coverage.attempted;
      if (run.coverage.attempted < 2 || run.coverage.verified !== run.coverage.attempted)
        failures.push(`${key}: ${run.coverage.verified}/${run.coverage.attempted} cells verified`);
      const audit = await dui(
        binary,
        ["audit", run.output, "--design", path.join(root, "scripts/lib/audit/dui.json")],
        env,
      );
      if (audit.status === 5) {
        const report = JSON.parse(audit.stdout).designAudit;
        for (const finding of report.findings)
          failures.push(
            `${key} ${finding.cell.path} @${finding.cell.width}: ${finding.rule} ${finding.nodeId} (${finding.measured})`,
          );
        for (const reason of report.unverified ?? [])
          failures.push(
            `${key}: unverified ${typeof reason === "string" ? reason : JSON.stringify(reason)}`,
          );
      } else if (audit.status !== 0) {
        throw new Error(`dui audit failed for ${key}: ${audit.stderr || audit.stdout}`);
      }
    }
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
    fs.rmSync(project, { recursive: true, force: true });
  }
  if (failures.length) throw new Error("dui self-audit:\n" + failures.slice(0, 40).join("\n"));
  return { pages: routes.size, cells };
}

async function verifyPages(port: number) {
  const [widths] = await Promise.all([verifyContent(port), verifyLandingPage(port)]);
  console.log(JSON.stringify(widths));
}

async function main() {
  if (process.argv.includes("--locale-fixture-only")) {
    console.log(JSON.stringify(verifyRuns([{ key: "locale-products" }])));
    return;
  }
  const { server, port } = await startStaticServer();
  try {
    if (layoutOnly) return await verifyPages(port);
    const installer = await fetch(`http://127.0.0.1:${port}/install`);
    if (
      installer.status !== 200 ||
      !Buffer.from(await installer.arrayBuffer()).equals(
        fs.readFileSync(path.join(root, "scripts/install")),
      )
    ) {
      throw new Error("The published /install must serve scripts/install byte for byte");
    }
    if (pagesOnly) return await verifyPages(port);
    const archiveSummary = verifyArchives();
    const site = await dui(
      "cargo",
      ["run", "--quiet", "--locked", "-p", "dui-check", "--", "demo-routes", siteDir],
      process.env,
    );
    assert.equal(site.status, 0, site.stderr);
    const siteCards = Number(site.stdout);
    const rendered = [
      await verifyDemo(port, 1440, 920, siteCards),
      await verifyDemo(port, 390, 844, siteCards),
    ];
    await verifyContent(port);
    await verifyLandingPage(port);
    const dogfood = await dogfoodAudit(port);
    console.log(
      JSON.stringify({ status: "ok", archives: archiveSummary, rendered, dogfood }, null, 2),
    );
  } finally {
    server.close();
  }
}

await main();
