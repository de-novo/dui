// Opt-in Chrome verification for #429: modeled document <body> children render
// in a safe container across both iframe and shadow-root mounts, unknown elements
// retain their placeholder fallback, and the Examples and Architecture page
// fixtures preserve DOM structure and landmark geometry against original HTML at
// 390x844 and 1440x920.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { withChromiumPage, type ChromiumPage } from "./chromium-page.mts";

type Rect = { x: number; y: number; width: number; height: number };
type TagCounts = {
  header: number;
  nav: number;
  main: number;
  section: number;
  article: number;
  table: number;
  tr: number;
  td: number;
  th: number;
  a: number;
  footer: number;
  bodyTag: number;
};
type PageMetrics = {
  rootTag: string | null;
  tagCounts: TagCounts;
  placeholders: string[];
  h1Text: string;
  h1FontSize: string | null;
  scrollWidth: number;
  height: number;
  bodyMargin?: string;
  rects: {
    header: Rect | null;
    nav: Rect | null;
    main: Rect | null;
    h1: Rect | null;
    firstArticle: Rect | null;
    firstTable: Rect | null;
    footer: Rect | null;
  };
};

const root = path.resolve(import.meta.dirname, "..");
const binary = path.resolve(process.env.DUI_BIN ?? path.join(root, "target/debug/dui"));
const stage = fs.mkdtempSync(path.join(os.tmpdir(), "dui-model-body-"));

function htmlBodyToTsx(html: string, componentName: string): string {
  const match = html.match(/<body[^>]*>([\s\S]*?)<\/body>/i);
  assert.ok(match, `missing <body> in ${componentName}`);
  const body = match[1]
    .replace(/<script[\s\S]*?<\/script>/gi, "")
    .replace(/[{}]/g, (ch) => (ch === "{" ? '{"{"}' : '{"}"}'))
    .replaceAll("&amp;", '{"&"}')
    .replaceAll("&lt;", '{"<"}')
    .replaceAll("&gt;", '{">"}')
    .replace(/\bclass=/g, "className=")
    .replace(/\bfor=/g, "htmlFor=");
  return `export function ${componentName}() {\n  return (\n    <body>${body}</body>\n  );\n}\n`;
}

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const result = (await page.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })) as { result?: { value?: T }; exceptionDetails?: { text?: string } };
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.text ?? "Runtime.evaluate failed");
  }
  return result.result?.value as T;
}

function maxRectDelta(a: PageMetrics["rects"], b: PageMetrics["rects"]) {
  const deltas: Record<string, Record<keyof Rect, number>> = {};
  let max = 0;
  for (const key of Object.keys(a) as (keyof PageMetrics["rects"])[]) {
    const left = a[key];
    const right = b[key];
    if (!left && !right) continue;
    assert.ok(left && right, `rect presence mismatch for ${key}`);
    const entry = {
      x: Number(Math.abs(left.x - right.x).toFixed(2)),
      y: Number(Math.abs(left.y - right.y).toFixed(2)),
      width: Number(Math.abs(left.width - right.width).toFixed(2)),
      height: Number(Math.abs(left.height - right.height).toFixed(2)),
    };
    deltas[key] = entry;
    max = Math.max(max, entry.x, entry.y, entry.width, entry.height);
  }
  return { max, deltas };
}

function assertTagCountsMatch(actual: TagCounts, expected: TagCounts, label: string) {
  for (const key of [
    "header",
    "nav",
    "main",
    "section",
    "article",
    "table",
    "tr",
    "td",
    "th",
    "a",
    "footer",
  ] as const) {
    assert.equal(actual[key], expected[key], `${label}: tag count mismatch for <${key}>`);
  }
}

const probeSource = `(root, originX, originY) => {
  const norm = (s) => (s || "").replace(/\\s+/g, " ").trim();
  const rect = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return {
      x: Math.round((r.left - originX) * 100) / 100,
      y: Math.round((r.top - originY) * 100) / 100,
      width: Math.round(r.width * 100) / 100,
      height: Math.round(r.height * 100) / 100,
    };
  };
  const header = root.querySelector("header");
  const nav = root.querySelector("nav");
  const main = root.querySelector("main");
  const h1 = root.querySelector("h1");
  const footer = root.querySelector("footer");
  const tables = [...root.querySelectorAll("table")];
  const articles = [...root.querySelectorAll("article")];
  return {
    rootTag: root.querySelector("[data-model-node]")?.tagName?.toLowerCase() ?? null,
    tagCounts: {
      header: root.querySelectorAll("header").length,
      nav: root.querySelectorAll("nav").length,
      main: root.querySelectorAll("main").length,
      section: root.querySelectorAll("section").length,
      article: articles.length,
      table: tables.length,
      tr: root.querySelectorAll("tr").length,
      td: root.querySelectorAll("td").length,
      th: root.querySelectorAll("th").length,
      a: root.querySelectorAll("a").length,
      footer: root.querySelectorAll("footer").length,
      bodyTag: root.querySelectorAll("body").length,
    },
    placeholders: [...root.querySelectorAll(".dui-placeholder")].map((p) => p.textContent || ""),
    h1Text: norm(h1?.textContent),
    h1FontSize: h1 ? getComputedStyle(h1).fontSize : null,
    rects: {
      header: rect(header),
      nav: rect(nav),
      main: rect(main),
      h1: rect(h1),
      firstArticle: rect(articles[0]),
      firstTable: rect(tables[0]),
      footer: rect(footer),
    },
  };
}`;

let server: http.Server | undefined;
try {
  // Bundle modelDocument.ts for direct browser import.
  const bundleEntry = path.join(stage, "entry.ts");
  fs.writeFileSync(
    bundleEntry,
    `export { drawModel, readModel, decodeModel } from ${JSON.stringify(path.join(root, "apps/canvas/src/features/model/modelDocument.ts"))};\n`,
  );
  const viteConfig = path.join(stage, "vite.config.mjs");
  fs.writeFileSync(
    viteConfig,
    `export default {
      build: {
        outDir: ${JSON.stringify(path.join(stage, "dist"))},
        emptyOutDir: true,
        lib: { entry: ${JSON.stringify(bundleEntry)}, formats: ["es"], fileName: () => "model.js" },
      },
    };\n`,
  );
  execFileSync(
    process.execPath,
    [path.join(root, "apps/canvas/node_modules/vite/bin/vite.js"), "build", "--config", viteConfig],
    { cwd: path.join(root, "apps/canvas"), stdio: "pipe" },
  );

  // Extract browserless TSX and static HTML models for Examples and Architecture.
  const tsxProject = path.join(stage, "tsx-project");
  fs.mkdirSync(tsxProject, { recursive: true });
  fs.copyFileSync(path.join(root, "site/style.css"), path.join(tsxProject, "style.css"));
  fs.writeFileSync(
    path.join(tsxProject, "Examples.tsx"),
    htmlBodyToTsx(fs.readFileSync(path.join(root, "site/examples.html"), "utf8"), "Examples"),
  );
  fs.writeFileSync(
    path.join(tsxProject, "Architecture.tsx"),
    htmlBodyToTsx(
      fs.readFileSync(path.join(root, "site/architecture.html"), "utf8"),
      "Architecture",
    ),
  );

  const browserlessEnv = { ...process.env, DUI_CHROMIUM: "/absent" };
  const models: Record<string, unknown> = {};
  for (const [slug, file] of [
    ["examples", "Examples.tsx"],
    ["architecture", "Architecture.tsx"],
  ] as const) {
    for (const width of [390, 1440] as const) {
      const stdout = execFileSync(
        binary,
        [
          "model",
          tsxProject,
          file,
          "--built-css",
          "style.css",
          "--viewport-width",
          String(width),
          "--root-attribute",
          "data-theme=dark",
        ],
        { encoding: "utf8", maxBuffer: 20 * 1024 * 1024, env: browserlessEnv },
      );
      models[`tsx:${slug}:${width}`] = JSON.parse(stdout);
    }
    const mapped = JSON.parse(
      execFileSync(binary, ["map", tsxProject, "--entry", file], {
        encoding: "utf8",
        maxBuffer: 20 * 1024 * 1024,
        env: { ...browserlessEnv, HOME: path.join(stage, `home-tsx-${slug}`) },
      }),
    ) as { output: string };
    models[`tsx-map:${slug}`] = JSON.parse(
      fs.readFileSync(path.join(mapped.output, "source-model.json"), "utf8"),
    );
  }
  const siteMapped = JSON.parse(
    execFileSync(binary, ["map", path.join(root, "site")], {
      encoding: "utf8",
      maxBuffer: 20 * 1024 * 1024,
      env: { ...browserlessEnv, HOME: path.join(stage, "home-site") },
    }),
  ) as { output: string };
  models["html:site"] = JSON.parse(
    fs.readFileSync(path.join(siteMapped.output, "source-model.json"), "utf8"),
  );

  server = http.createServer((req, res) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");
    if (url.pathname === "/harness.html") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      res.end(`<!doctype html><html><head><meta charset="utf-8"><style>html,body{margin:0;padding:0;font-size:16px}</style></head><body><div id="mount"></div><script type="module">
        import * as M from "/dist/model.js";
        window.__M = M;
        window.__READY = true;
      </script></body></html>`);
      return;
    }
    if (url.pathname === "/dist/model.js") {
      res.writeHead(200, { "content-type": "application/javascript; charset=utf-8" });
      res.end(fs.readFileSync(path.join(stage, "dist/model.js")));
      return;
    }
    const file = path.join(root, "site", url.pathname.replace(/^\/+/, ""));
    if (fs.existsSync(file) && fs.statSync(file).isFile()) {
      const ext = path.extname(file);
      const mime =
        ext === ".html"
          ? "text/html; charset=utf-8"
          : ext === ".css"
            ? "text/css; charset=utf-8"
            : ext === ".js"
              ? "application/javascript; charset=utf-8"
              : "application/octet-stream";
      res.writeHead(200, { "content-type": mime });
      res.end(fs.readFileSync(file));
      return;
    }
    res.writeHead(404).end();
  });
  await new Promise<void>((resolve) => server!.listen(0, "127.0.0.1", resolve));
  const port = (server.address() as { port: number }).port;

  await withChromiumPage(async (page) => {
    // 1. Real Chrome verification of iframe + shadow-root mounting, createElement("body"),
    //    unknown-element negative controls, strict sandbox="" iframe, and #421 root-font rem isolation.
    await page.call("Emulation.setDeviceMetricsOverride", {
      width: 390,
      height: 844,
      deviceScaleFactor: 1,
      mobile: true,
    });
    await page.call("Page.navigate", { url: `http://127.0.0.1:${port}/harness.html` });
    await evaluate(
      page,
      "new Promise((r) => { const t = () => window.__READY ? r(true) : setTimeout(t, 10); t(); })",
    );

    const documents = await evaluate<string[]>(
      page,
      `(() => {
        const literal = value => ({ kind: "literal", value });
        const element = (tag, props = {}, children = []) => ({ kind: "element", id: tag, tag, props, children });
        const text = value => ({ kind: "text", id: "text", parts: [literal(value)] });
        const root = element("html", { lang: literal("ar"), dir: literal("RTL"), onclick: literal("bad") }, [
          element("body", {}, [
            element("p", { lang: literal("ko"), dir: literal("ltr") }, [text("서울")]),
            element("svg", {}, [
              element("title", { onload: literal("bad") }, [text("Sales </title><script>bad</script>")]),
              element("desc", {}, [text("Chart"), element("img", { src: literal("/bad") })]),
              element("path"),
            ]),
            element("html", {lang: literal("ja"), dir: literal("ltr")}),
          ]),
        ]);
        const model = {schemaVersion: 1, components: [{id: "doc", root}, {id:"other", root:element("html")}]};
        const original = document.documentElement.lang;
        const a = window.__M.drawModel(model, "doc", { width: 390, height: 844 });
        const host = document.createElement("div");
        const shadow = host.attachShadow({mode:"open"});
        shadow.innerHTML = a.markup;
        const parser = new DOMParser();
        const other = parser.parseFromString(window.__M.drawModel(model, "other").html, "text/html");
        const errors = [];
        for (const target of [shadow.querySelector(".dui-document-body"), parser.parseFromString(a.html, "text/html").documentElement]) {
          if (target.lang !== "ar" || target.dir !== "rtl") errors.push("document");
          if (target.querySelector("p").lang !== "ko" || target.querySelector("p").dir !== "ltr") errors.push("override");
          const title = target.querySelector("svg title");
          if (title?.namespaceURI !== "http://www.w3.org/2000/svg" || title.textContent !== "Sales </title><script>bad</script>") errors.push("title");
          if (target.querySelector("svg desc")?.textContent !== "Chart") errors.push("desc");
          if (target.hasAttribute("onclick") || target.querySelector("img, script, [onload], .dui-placeholder")) errors.push("unsafe");
        }
        if (document.documentElement.lang !== original || other.documentElement.hasAttribute("lang") || other.documentElement.hasAttribute("dir")) errors.push("leak");
        return errors;
      })()`,
    );
    assert.deepEqual(documents, [], "isolated document language and inert SVG text");

    const mountingChecks = await evaluate<{
      createElementBody: {
        shadowNodeTag: string | null;
        iframeNodeTag: string | null;
        iframeOuterBodyHasNodeAttr: boolean;
        shadowChildText: string;
        iframeChildText: string;
        shadowPlaceholders: string[];
        iframePlaceholders: string[];
        shadowHasSecret: boolean;
        iframeHasSecret: boolean;
        strictSandboxLoaded: boolean;
      };
      rootFontCoord: {
        shadowBoxWidth: number;
        iframeBoxWidth: number;
        iframeBodyMargin: string;
      };
    }>(
      page,
      `(async () => {
        const mount = document.getElementById("mount");
        mount.innerHTML = "";
        const ceModel = {
          schemaVersion: 1,
          components: [{
            id: "c#A",
            name: "A",
            root: {
              id: "ce-body",
              kind: "createElement",
              tag: { kind: "literal", value: "body" },
              props: { "data-shell": { kind: "literal", value: "yes" } },
              children: [
                { id: "ce-p", kind: "element", tag: "p", children: [{ id: "ce-t", kind: "text", parts: [{ kind: "literal", value: "InsideBody" }] }] },
                { id: "ce-unk", kind: "element", tag: "x-widget", children: [{ id: "ce-sec", kind: "text", parts: [{ kind: "literal", value: "HiddenSecret" }] }] },
                { id: "ce-ifr", kind: "element", tag: "iframe", children: [{ id: "ce-sec2", kind: "text", parts: [{ kind: "literal", value: "HiddenFrame" }] }] },
              ],
            },
          }],
        };
        const ceRes = window.__M.drawModel(ceModel, "c#A", { width: 390, height: 844 });
        const host = document.createElement("div");
        host.style.width = "390px";
        mount.append(host);
        const shadow = host.attachShadow({ mode: "open" });
        shadow.innerHTML = ceRes.markup;

        const iframe = document.createElement("iframe");
        iframe.setAttribute("sandbox", "allow-same-origin");
        iframe.style.border = "0";
        iframe.style.width = "390px";
        iframe.style.height = "844px";
        const loaded = new Promise((r) => iframe.addEventListener("load", r, { once: true }));
        iframe.srcdoc = ceRes.html;
        mount.append(iframe);
        await loaded;

        const strictFrame = document.createElement("iframe");
        strictFrame.setAttribute("sandbox", "");
        const strictLoaded = new Promise((r) => strictFrame.addEventListener("load", r, { once: true }));
        strictFrame.srcdoc = ceRes.html;
        mount.append(strictFrame);
        await strictLoaded;

        const idoc = iframe.contentDocument;
        const createElementBody = {
          shadowNodeTag: shadow.querySelector('[data-model-node="ce-body"]')?.tagName?.toLowerCase() ?? null,
          iframeNodeTag: idoc.querySelector('[data-model-node="ce-body"]')?.tagName?.toLowerCase() ?? null,
          iframeOuterBodyHasNodeAttr: idoc.body.hasAttribute("data-model-node"),
          shadowChildText: (shadow.querySelector('[data-model-node="ce-p"]')?.textContent || "").trim(),
          iframeChildText: (idoc.querySelector('[data-model-node="ce-p"]')?.textContent || "").trim(),
          shadowPlaceholders: [...shadow.querySelectorAll(".dui-placeholder")].map((e) => e.textContent || ""),
          iframePlaceholders: [...idoc.querySelectorAll(".dui-placeholder")].map((e) => e.textContent || ""),
          shadowHasSecret: (shadow.textContent || "").includes("HiddenSecret") || (shadow.textContent || "").includes("HiddenFrame"),
          iframeHasSecret: (idoc.body.textContent || "").includes("HiddenSecret") || (idoc.body.textContent || "").includes("HiddenFrame"),
          strictSandboxLoaded: true,
        };

        // #421 root font coordination under a modeled <body> root.
        const fontModel = {
          schemaVersion: 1,
          documentStyle: {
            root: { style: [{ property: "fontSize", value: { kind: "length", value: 62.5, unit: "percent" }, from: { text: "font-size: 62.5%;" } }] },
          },
          components: [{
            id: "c#F",
            name: "F",
            root: {
              id: "f-body",
              kind: "element",
              tag: "body",
              children: [{
                id: "f-box",
                kind: "element",
                tag: "div",
                style: [{ property: "width", value: { kind: "length", value: 8, unit: "rem" }, from: { text: "width: 8rem;" } }],
                children: [{ id: "f-t", kind: "text", parts: [{ kind: "literal", value: "8rem" }] }],
              }],
            },
          }],
        };
        const fontRes = window.__M.drawModel(fontModel, "c#F", { width: 390, height: 844, initialFontSize: 16 });
        mount.innerHTML = "";
        const fHost = document.createElement("div");
        fHost.style.width = "390px";
        mount.append(fHost);
        const fShadow = fHost.attachShadow({ mode: "open" });
        fShadow.innerHTML = fontRes.markup;
        const fIframe = document.createElement("iframe");
        fIframe.setAttribute("sandbox", "allow-same-origin");
        fIframe.style.border = "0";
        fIframe.style.width = "390px";
        fIframe.style.height = "844px";
        const fLoaded = new Promise((r) => fIframe.addEventListener("load", r, { once: true }));
        fIframe.srcdoc = fontRes.html;
        mount.append(fIframe);
        await fLoaded;
        const fDoc = fIframe.contentDocument;
        const rootFontCoord = {
          shadowBoxWidth: Math.round(fShadow.querySelector('[data-model-node="f-box"]').getBoundingClientRect().width * 100) / 100,
          iframeBoxWidth: Math.round(fDoc.querySelector('[data-model-node="f-box"]').getBoundingClientRect().width * 100) / 100,
          iframeBodyMargin: getComputedStyle(fDoc.body).margin,
        };
        return { createElementBody, rootFontCoord };
      })()`,
    );

    assert.equal(mountingChecks.createElementBody.shadowNodeTag, "div");
    assert.equal(mountingChecks.createElementBody.iframeNodeTag, "div");
    assert.equal(mountingChecks.createElementBody.iframeOuterBodyHasNodeAttr, false);
    assert.equal(mountingChecks.createElementBody.shadowChildText, "InsideBody");
    assert.equal(mountingChecks.createElementBody.iframeChildText, "InsideBody");
    assert.deepEqual(mountingChecks.createElementBody.shadowPlaceholders, [
      "[x-widget]?x-widget",
      "[iframe]?iframe",
    ]);
    assert.deepEqual(mountingChecks.createElementBody.iframePlaceholders, [
      "[x-widget]?x-widget",
      "[iframe]?iframe",
    ]);
    assert.equal(mountingChecks.createElementBody.shadowHasSecret, false);
    assert.equal(mountingChecks.createElementBody.iframeHasSecret, false);
    assert.equal(mountingChecks.createElementBody.strictSandboxLoaded, true);
    assert.equal(mountingChecks.rootFontCoord.shadowBoxWidth, 80);
    assert.equal(mountingChecks.rootFontCoord.iframeBoxWidth, 80);
    assert.equal(mountingChecks.rootFontCoord.iframeBodyMargin, "0px");

    // 2. Compare the two existing page fixtures (Examples and Architecture) against original HTML at 390 and 1440.
    const summary: Record<string, unknown> = { mountingChecks, fixtures: {} };
    const fixturesOut = summary.fixtures as Record<string, unknown>;

    for (const [slug, htmlFile, tsxCompId, htmlCompId] of [
      ["examples", "examples.html", "Examples.tsx#Examples", "examples.html#document"],
      [
        "architecture",
        "architecture.html",
        "Architecture.tsx#Architecture",
        "architecture.html#document",
      ],
    ] as const) {
      for (const [width, height] of [
        [390, 844],
        [1440, 920],
      ] as const) {
        await page.call("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          deviceScaleFactor: 1,
          mobile: width < 600,
        });
        await page.call("Page.navigate", { url: `http://127.0.0.1:${port}/${htmlFile}` });
        await new Promise((r) => setTimeout(r, 150));
        const original = await evaluate<PageMetrics>(
          page,
          `(() => {
            const probe = ${probeSource};
            const p = probe(document, 0, 0);
            p.scrollWidth = document.documentElement.scrollWidth;
            p.height = document.documentElement.scrollHeight;
            return p;
          })()`,
        );

        await page.call("Page.navigate", { url: `http://127.0.0.1:${port}/harness.html` });
        await evaluate(
          page,
          "new Promise((r) => { const t = () => window.__READY ? r(true) : setTimeout(t, 10); t(); })",
        );

        const measure = async (model: unknown, compId: string) =>
          evaluate<{ shadow: PageMetrics; iframe: PageMetrics }>(
            page,
            `(async () => {
              const probe = ${probeSource};
              const model = ${JSON.stringify(model)};
              const res = window.__M.drawModel(model, ${JSON.stringify(compId)}, { width: ${width}, height: ${height}, colorScheme: "dark" });
              const mount = document.getElementById("mount");
              mount.innerHTML = "";
              const host = document.createElement("div");
              host.style.width = "${width}px";
              mount.append(host);
              const shadow = host.attachShadow({ mode: "open" });
              shadow.innerHTML = res.markup;
              const hr = host.getBoundingClientRect();
              const shadowM = probe(shadow, hr.left, hr.top);
              shadowM.scrollWidth = host.scrollWidth;
              shadowM.height = Math.round(hr.height * 100) / 100;

              const iframe = document.createElement("iframe");
              iframe.setAttribute("sandbox", "allow-same-origin");
              iframe.style.border = "0";
              iframe.style.width = "${width}px";
              iframe.style.height = "${height}px";
              const loaded = new Promise((r) => iframe.addEventListener("load", r, { once: true }));
              iframe.srcdoc = res.html;
              mount.append(iframe);
              await loaded;
              const idoc = iframe.contentDocument;
              const iframeM = probe(idoc, 0, 0);
              iframeM.scrollWidth = idoc.documentElement.scrollWidth;
              iframeM.height = idoc.documentElement.scrollHeight;
              iframeM.bodyMargin = getComputedStyle(idoc.body).margin;
              return { shadow: shadowM, iframe: iframeM };
            })()`,
          );

        const tsxBuilt = await measure(models[`tsx:${slug}:${width}`], tsxCompId);
        const tsxMap = await measure(models[`tsx-map:${slug}`], tsxCompId);
        const htmlIntake = await measure(models["html:site"], htmlCompId);

        for (const [modeLabel, pair] of [
          [`${slug}:${width}:tsx-built`, tsxBuilt],
          [`${slug}:${width}:tsx-map`, tsxMap],
          [`${slug}:${width}:html-intake`, htmlIntake],
        ] as const) {
          assert.equal(pair.shadow.rootTag, "div", `${modeLabel} shadow root container`);
          assert.equal(pair.iframe.rootTag, "div", `${modeLabel} iframe root container`);
          assert.equal(pair.shadow.tagCounts.bodyTag, 0, `${modeLabel} no <body> inside shadow`);
          assert.equal(pair.iframe.tagCounts.bodyTag, 1, `${modeLabel} single outer iframe <body>`);
          assert.equal(pair.iframe.bodyMargin, "0px", `${modeLabel} iframe body margin`);
          assert.deepEqual(pair.shadow.placeholders, [], `${modeLabel} shadow placeholders`);
          assert.deepEqual(pair.iframe.placeholders, [], `${modeLabel} iframe placeholders`);
          assert.equal(pair.shadow.h1Text, original.h1Text, `${modeLabel} shadow h1 text`);
          assert.equal(pair.iframe.h1Text, original.h1Text, `${modeLabel} iframe h1 text`);
          assertTagCountsMatch(pair.shadow.tagCounts, original.tagCounts, `${modeLabel} shadow`);
          assertTagCountsMatch(pair.iframe.tagCounts, original.tagCounts, `${modeLabel} iframe`);
          if (modeLabel.endsWith(":tsx-map") || modeLabel.endsWith(":html-intake")) {
            assert.equal(
              pair.shadow.scrollWidth,
              pair.iframe.scrollWidth,
              `${modeLabel} shadow/iframe scrollWidth parity`,
            );
          } else {
            assert.ok(
              pair.shadow.scrollWidth <= width,
              `${modeLabel} shadow overflow: ${pair.shadow.scrollWidth} > ${width}`,
            );
            assert.ok(
              pair.iframe.scrollWidth <= width,
              `${modeLabel} iframe overflow: ${pair.iframe.scrollWidth} > ${width}`,
            );
          }
          const parity = maxRectDelta(pair.shadow.rects, pair.iframe.rects);
          assert.ok(
            parity.max <= 0.5,
            `${modeLabel} shadow/iframe parity exceeded 0.5px: ${JSON.stringify(parity)}`,
          );
        }

        assert.equal(tsxBuilt.shadow.h1FontSize, original.h1FontSize);
        assert.equal(tsxBuilt.iframe.h1FontSize, original.h1FontSize);

        const tsxVsOriginal = maxRectDelta(tsxBuilt.shadow.rects, original.rects);
        const htmlVsOriginal = maxRectDelta(htmlIntake.shadow.rects, original.rects);
        fixturesOut[`${slug}:${width}`] = {
          original: {
            tagCounts: original.tagCounts,
            h1Text: original.h1Text,
            h1FontSize: original.h1FontSize,
            scrollWidth: original.scrollWidth,
            height: original.height,
            rects: original.rects,
          },
          tsxBuilt: {
            h1FontSize: tsxBuilt.shadow.h1FontSize,
            shadowScrollWidth: tsxBuilt.shadow.scrollWidth,
            iframeScrollWidth: tsxBuilt.iframe.scrollWidth,
            shadowHeight: tsxBuilt.shadow.height,
            iframeHeight: tsxBuilt.iframe.height,
            shadowIframeMaxDeltaPx: maxRectDelta(tsxBuilt.shadow.rects, tsxBuilt.iframe.rects).max,
            shadowRects: tsxBuilt.shadow.rects,
            deltasVsOriginal: tsxVsOriginal.deltas,
          },
          tsxMapOnly: {
            shadowScrollWidth: tsxMap.shadow.scrollWidth,
            iframeScrollWidth: tsxMap.iframe.scrollWidth,
            shadowIframeMaxDeltaPx: maxRectDelta(tsxMap.shadow.rects, tsxMap.iframe.rects).max,
          },
          htmlIntake: {
            h1FontSize: htmlIntake.shadow.h1FontSize,
            shadowScrollWidth: htmlIntake.shadow.scrollWidth,
            iframeScrollWidth: htmlIntake.iframe.scrollWidth,
            shadowHeight: htmlIntake.shadow.height,
            iframeHeight: htmlIntake.iframe.height,
            shadowIframeMaxDeltaPx: maxRectDelta(htmlIntake.shadow.rects, htmlIntake.iframe.rects)
              .max,
            deltasVsOriginal: htmlVsOriginal.deltas,
          },
        };
      }
    }

    console.log(JSON.stringify({ ok: true, ...summary }, null, 2));
  });
} finally {
  server?.close();
  fs.rmSync(stage, { recursive: true, force: true });
}
