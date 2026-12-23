import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "../cells.js";
import { ChromeCdp, type ChromePage } from "../chrome.js";
import { executedOrigin, MODEL_ASSET_ORIGIN, navigateExecuted } from "../executed-origin.js";
import { pageHtml, resolvedRenderColorScheme } from "../render-page.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function documentHeightTests(cdp: ChromeCdp, scratch: string) {
  const documentHeightModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "document-html",
          tag: "html",
          children: [
            {
              kind: "element",
              id: "document-body",
              tag: "body",
              children: [
                {
                  kind: "element",
                  id: "document-content",
                  tag: "div",
                  style: [declaration("height", { kind: "length", value: 1200, unit: "px" })],
                  children: [],
                  location,
                },
              ],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const documentPage = await openModel(cdp, scratch, "document-height", documentHeightModel, {
    component: "root",
    unresolvedLabels: false,
  });
  const documentMetrics = (await cdp.evaluate(
    documentPage.page,
    `(() => {
        const html = document.querySelector('[data-dui-node="document-html"]');
        const body = document.querySelector('[data-dui-node="document-body"]');
        return {
          htmlHeight: html?.getBoundingClientRect().height,
          bodyHeight: body?.getBoundingClientRect().height,
          outerBodyHeight: document.body.getBoundingClientRect().height,
        };
      })()`,
  )) as Json;
  assert.equal(documentMetrics.htmlHeight, 1200);
  assert.equal(documentMetrics.bodyHeight, 1200);
  assert.equal(documentMetrics.outerBodyHeight, 844);
  await cdp.closePage(documentPage.page);
}

export async function executedDocumentTests(cdp: ChromeCdp, scratch: string) {
  // An executed model keeps the document's own root-relative hrefs, as Chrome does. The
  // renderer serves the recorded document origin from the recorded build output, so the
  // link and the root-relative URLs inside its CSS resolve as they did during execution.
  // A missing file, an unparseable href, an unserved origin or a malformed record stays
  // visibly unresolved.
  const served = join(scratch, "served");
  mkdirSync(join(served, "assets"), { recursive: true });
  writeFileSync(
    join(served, "assets/app.css"),
    '@import "/assets/size.css";\n.executed-target{display:block;background-color:rgb(1, 2, 3)}\n.executed-multicol{column-count:3;column-gap:10px}\n.executed-card{break-inside:avoid}\n.executed-scaled{scale:1.25}\n.executed-rotated{rotate:45deg}\n.executed-composed{translate:-50% -50%;scale:100%;rotate:0deg}',
  );
  writeFileSync(join(served, "assets/size.css"), ".executed-target{width:123px;height:45px}");
  writeFileSync(
    join(served, "assets/app.js"),
    "document.documentElement.dataset.appCodeRan = 'yes'; document.body.textContent = '';",
  );
  const multicolImageAsset = `asset-${"0".repeat(63)}4.png`;
  writeFileSync(
    join(scratch, multicolImageAsset),
    Buffer.from(
      "89504e470d0a1a0a0000000d49484452000000010000000c0806000000a38bd757" +
        "0000001049444154789c63f8cfc0f09f813c0200cd8a17e9d6c617e10000000049454e44ae426082",
      "hex",
    ),
  );
  const link = (id: string, href: string) => ({
    kind: "element",
    id,
    tag: "link",
    props: {
      rel: { kind: "literal", value: "stylesheet" },
      href: { kind: "literal", value: href },
    },
    children: [],
    location,
  });
  const executedMulticolCard = (id: string): Json => ({
    kind: "element",
    id,
    tag: "div",
    props: { class: { kind: "literal", value: "executed-card" } },
    style: [
      declaration("fontSize", { kind: "length", value: 16, unit: "px" }),
      declaration("lineHeight", { kind: "number", value: 1.25 }),
      declaration("breakInside", { kind: "keyword", value: "avoid" }),
    ],
    children: [
      {
        kind: "element",
        id: `${id}-image`,
        tag: "img",
        props: {
          assetSrc: { kind: "literal", value: multicolImageAsset },
          alt: { kind: "literal", value: "" },
        },
        style: [declaration("display", { kind: "keyword", value: "block" })],
        children: [],
        location,
      },
      text(`${id}-text`, "x"),
    ],
    location,
  });
  const executedModel = (executedDocument: Json): Json => ({
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "executed-root",
          tag: "main",
          children: [
            link("link-served", "/assets/app.css"),
            link("link-missing", "/assets/missing.css"),
            link("link-invalid", "http://[invalid"),
            link("link-remote", "https://styles.example.test/remote.css#frag"),
            link("link-remote-absent", "https://styles.example.test/absent.css"),
            {
              kind: "element",
              id: "executed-script",
              tag: "script",
              props: {
                type: { kind: "literal", value: "module" },
                src: { kind: "literal", value: "/assets/app.js" },
              },
              children: [],
              location,
            },
            {
              kind: "element",
              id: "executed-target",
              tag: "div",
              props: { class: { kind: "literal", value: "executed-target" } },
              children: [],
              location,
            },
            {
              kind: "element",
              id: "executed-multicol",
              tag: "div",
              props: { class: { kind: "literal", value: "executed-multicol" } },
              style: [
                declaration("width", { kind: "length", value: 290, unit: "px" }),
                declaration("columnCount", { kind: "number", value: 3 }),
                declaration("columnGap", { kind: "length", value: 10, unit: "px" }),
              ],
              children: [1, 2, 3, 4, 5, 6].map((index) =>
                executedMulticolCard(`executed-card-${index}`),
              ),
              location,
            },
            {
              kind: "element",
              id: "executed-scaled",
              tag: "div",
              props: { class: { kind: "literal", value: "executed-scaled" } },
              style: [
                declaration("width", { kind: "length", value: 28, unit: "px" }),
                declaration("height", { kind: "length", value: 28, unit: "px" }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [{ scale: { x: 1.25, y: 1.25 } }],
                }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "executed-rotated",
              tag: "div",
              props: { class: { kind: "literal", value: "executed-rotated" } },
              style: [
                declaration("width", { kind: "length", value: 20, unit: "px" }),
                declaration("height", { kind: "length", value: 20, unit: "px" }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [{ rotate: { degrees: 45 } }],
                }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "executed-composed-parent",
              tag: "div",
              style: [
                declaration("position", { kind: "keyword", value: "relative" }),
                declaration("width", { kind: "length", value: 32, unit: "px" }),
                declaration("height", { kind: "length", value: 32, unit: "px" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "executed-composed",
                  tag: "div",
                  props: { class: { kind: "literal", value: "executed-composed" } },
                  style: [
                    declaration("position", { kind: "keyword", value: "absolute" }),
                    declaration("top", { kind: "length", value: 50, unit: "percent" }),
                    declaration("left", { kind: "length", value: 50, unit: "percent" }),
                    declaration("width", { kind: "length", value: 24, unit: "px" }),
                    declaration("height", { kind: "length", value: 24, unit: "px" }),
                    declaration("transform", {
                      kind: "transforms",
                      operations: [
                        { scale: { x: 1, y: 1 } },
                        { rotate: { degrees: 0 } },
                        {
                          translate: {
                            x: { value: -50, unit: "percent" },
                            y: { value: -50, unit: "percent" },
                          },
                        },
                      ],
                    }),
                  ],
                  children: [],
                  location,
                },
              ],
              location,
            },
          ],
          location,
        },
      },
    ],
    executedDocument,
  });
  const readExecuted = async (name: string, model: Json, serve: boolean): Promise<Json> => {
    let page: ChromePage;
    if (serve) {
      const origin = executedOrigin(model);
      assert.ok(origin && !("problem" in origin), JSON.stringify(origin));
      const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
      const input = {
        component: "root",
        unresolvedLabels: true,
        assetBaseUrl: `${MODEL_ASSET_ORIGIN}/`,
      };
      const html = pageHtml(model, input, browserJs, false);
      page = await cdp.page(390, 844, resolvedRenderColorScheme(model, input));
      await navigateExecuted(cdp, page, origin, html, scratch);
    } else {
      page = (
        await openModel(cdp, scratch, name, model, { component: "root", unresolvedLabels: true })
      ).page;
    }
    await cdp.evaluate(page, "window.__duiRenderSettled", true);
    const result = (await cdp.evaluate(
      page,
      `(() => {
          const target = document.querySelector('[data-dui-node="executed-target"]');
          const box = target.getBoundingClientRect();
          const link = (id) => {
            const element = document.querySelector('[data-dui-node="' + id + '"]');
            return {
              href: element.getAttribute('href'),
              executedHref: element.dataset.duiExecutedHref ?? null,
              resource: element.dataset.duiResource ?? null,
              reason: element.dataset.duiResourceReason ?? null,
            };
          };
          const round = (value) => Math.round(value * 1000) / 1000;
          const multicolBox = () => {
            const container = document.querySelector('[data-dui-node="executed-multicol"]');
            const containerRect = container.getBoundingClientRect();
            return {
              height: round(containerRect.height),
              cards: [1, 2, 3, 4, 5, 6].map((index) => {
                const rect = document
                  .querySelector('[data-dui-node="executed-card-' + index + '"]')
                  .getBoundingClientRect();
                return [
                  round(rect.x - containerRect.x),
                  round(rect.y - containerRect.y),
                  round(rect.width),
                ];
              }),
            };
          };
          const multicolBeforeReapply = multicolBox();
          window.__duiRenderWeb.reapply();
          const multicolAfterReapply = multicolBox();
          window.__duiRenderWeb.reapply();
          const multicolAfterSecondReapply = multicolBox();
          const scaledRect = document
            .querySelector('[data-dui-node="executed-scaled"]')
            .getBoundingClientRect();
          const rotatedRect = document
            .querySelector('[data-dui-node="executed-rotated"]')
            .getBoundingClientRect();
          const composedParentRect = document
            .querySelector('[data-dui-node="executed-composed-parent"]')
            .getBoundingClientRect();
          const composedRect = document
            .querySelector('[data-dui-node="executed-composed"]')
            .getBoundingClientRect();
          return {
            location: location.href,
            width: box.width,
            height: box.height,
            background: getComputedStyle(target).backgroundColor,
            served: link('link-served'),
            missing: link('link-missing'),
            remote: link('link-remote'),
            remoteAbsent: link('link-remote-absent'),
            textIndent: getComputedStyle(target).textIndent,
            invalid: link('link-invalid'),
            documentUnresolved: document.documentElement.dataset.duiUnresolved ?? '',
            documentMarked: document.documentElement.classList.contains('dui-unresolved'),
            appCodeRan: document.documentElement.dataset.appCodeRan ?? 'no',
            multicolBeforeReapply,
            multicolAfterReapply,
            multicolAfterSecondReapply,
            scaled: { width: round(scaledRect.width), height: round(scaledRect.height) },
            rotated: { width: round(rotatedRect.width), height: round(rotatedRect.height) },
            composed: {
              x: round(composedRect.x - composedParentRect.x),
              y: round(composedRect.y - composedParentRect.y),
              width: round(composedRect.width),
              height: round(composedRect.height),
            },
          };
        })()`,
    )) as Json;
    await cdp.closePage(page);
    return result;
  };
  // A remote stylesheet loads only from the copy dui recorded for its URL (#935); one
  // without a copy is refused and marked, never fetched from the network.
  const remoteCss = ".executed-target{text-indent:7px}";
  const remoteSha = createHash("sha256").update(remoteCss).digest("hex");
  writeFileSync(join(scratch, `remote-${remoteSha}`), remoteCss);
  const record = {
    url: "https://dui.local/nested/route",
    servedRoot: pathToFileURL(`${served}/`).href,
    remoteResources: [
      {
        url: "https://styles.example.test/remote.css",
        finalUrl: "https://styles.example.test/remote.css",
        kind: "stylesheet",
        contentType: "text/css; charset=utf-8",
        sha256: remoteSha,
        bytes: remoteCss.length,
        fetchedAt: "2026-12-08T00:00:00Z",
        asset: `remote-${remoteSha}`,
      },
    ],
  };
  const executed = await readExecuted("executed-resources", executedModel(record), true);
  assert.equal(executed.location, record.url, JSON.stringify(executed));
  assert.equal(executed.width, 123, JSON.stringify(executed));
  assert.equal(executed.height, 45, JSON.stringify(executed));
  assert.equal(executed.background, "rgb(1, 2, 3)", JSON.stringify(executed));
  const expectedExecutedMulticol = {
    height: 64,
    cards: [
      [0, 0, 90],
      [0, 32, 90],
      [100, 0, 90],
      [100, 32, 90],
      [200, 0, 90],
      [200, 32, 90],
    ],
  };
  assert.deepEqual(
    executed.multicolBeforeReapply,
    expectedExecutedMulticol,
    JSON.stringify(executed),
  );
  assert.deepEqual(
    executed.multicolAfterReapply,
    executed.multicolBeforeReapply,
    JSON.stringify(executed),
  );
  assert.deepEqual(
    executed.multicolAfterSecondReapply,
    executed.multicolBeforeReapply,
    JSON.stringify(executed),
  );
  assert.deepEqual(executed.scaled, { width: 35, height: 35 }, JSON.stringify(executed));
  assert.ok(
    Math.abs(Number(executed.rotated.width) - 20 * Math.SQRT2) < 0.1,
    JSON.stringify(executed),
  );
  assert.deepEqual(
    executed.composed,
    { x: 4, y: 4, width: 24, height: 24 },
    JSON.stringify(executed),
  );
  assert.equal(executed.served.href, "/assets/app.css", "the document's href stays as written");
  assert.equal(executed.served.resource, null);
  assert.equal(executed.missing.resource, "unresolved", JSON.stringify(executed));
  assert.match(String(executed.missing.reason), /^\/assets\/missing\.css: the served file/);
  assert.equal(executed.invalid.resource, "unresolved", JSON.stringify(executed));
  assert.equal(executed.invalid.href, null, "an unparseable href is not loaded");
  assert.equal(executed.invalid.executedHref, "http://[invalid");
  assert.match(String(executed.documentUnresolved), /resource \/assets\/missing\.css: /);
  assert.match(String(executed.documentUnresolved), /resource http:\/\/\[invalid: /);
  assert.equal(executed.remote.resource, null, JSON.stringify(executed));
  assert.equal(executed.textIndent, "7px", "the recorded remote copy is applied");
  assert.equal(executed.remoteAbsent.resource, "unresolved", JSON.stringify(executed));
  assert.match(String(executed.remoteAbsent.reason), /no recorded copy of this remote stylesheet/);
  assert.equal(executed.documentMarked, true);
  assert.equal(executed.appCodeRan, "no", "the renderer never runs the document's own scripts");

  const unserved = await readExecuted("executed-resources-unserved", executedModel(record), false);
  assert.equal(unserved.served.resource, "unresolved", JSON.stringify(unserved));
  assert.equal(unserved.served.href, null);
  assert.match(String(unserved.served.reason), /origin is not served to this renderer/);
  assert.notEqual(unserved.width, 123, "an unserved sheet is not applied from a guessed path");
  assert.equal(unserved.remote.resource, "unresolved", JSON.stringify(unserved));
  assert.match(String(unserved.remote.reason), /only from recorded copies/);
  assert.notEqual(unserved.textIndent, "7px", "an unserved remote sheet is not fetched");

  const malformed = await readExecuted(
    "executed-resources-malformed",
    executedModel({ url: "not a url", servedRoot: record.servedRoot }),
    false,
  );
  assert.equal(malformed.served.resource, "unresolved", JSON.stringify(malformed));
  assert.match(String(malformed.served.reason), /executed document URL is not a valid URL/);
  assert.deepEqual(executedOrigin(executedModel({ url: record.url, servedRoot: record.url })), {
    problem: "executed served root is not a file directory URL",
  });
}
