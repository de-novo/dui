import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function imageTests(cdp: ChromeCdp, scratch: string) {
  const missingAsset = (id: string, width?: number, height?: number) => ({
    kind: "element",
    id,
    tag: "img",
    props: {
      assetSrc: {
        kind: "literal",
        value: `asset-${"0".repeat(63)}${id.endsWith("known") ? "1" : "2"}.png`,
      },
      alt: { kind: "literal", value: "" },
      ...(width && height
        ? {
            intrinsicWidth: { kind: "literal", value: width },
            intrinsicHeight: { kind: "literal", value: height },
          }
        : {}),
    },
    children: [],
    location,
  });
  const imageFailureModel: Json = {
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
          id: "image-root",
          tag: "main",
          children: [
            missingAsset("image-known", 37, 23),
            missingAsset("image-unknown"),
            {
              ...missingAsset("image-buffer"),
              props: { "aria-hidden": { kind: "literal", value: "true" } },
              style: [
                declaration("position", { kind: "keyword", value: "absolute" }),
                declaration("width", { kind: "length", unit: "px", value: 0 }),
                declaration("height", { kind: "length", unit: "px", value: 18 }),
              ],
            },
            text("hint", "Key"),
            {
              ...missingAsset("image-flat", 37, 23),
              style: [
                declaration("width", { kind: "length", unit: "px", value: 37 }),
                declaration("height", { kind: "length", unit: "px", value: 0 }),
              ],
            },
          ],
          location,
        },
      },
    ],
  };
  const imagePage = await openModel(cdp, scratch, "image-failure", imageFailureModel, {
    component: "root",
    unresolvedLabels: false,
    assetBaseUrl: pathToFileURL(`${scratch}/`).href,
  });
  await cdp.evaluate(imagePage.page, "window.__duiRenderSettled", true);
  const imageDiagnostics = (await cdp.evaluate(
    imagePage.page,
    `(() => {
        const known = document.querySelector('[data-dui-node="image-known"]');
        const unknown = document.querySelector('[data-dui-node="image-unknown"]');
        return {
          bufferWidth: document.querySelector('[data-dui-node="image-buffer"]').getBoundingClientRect().width,
          bufferHeight: document.querySelector('[data-dui-node="image-buffer"]').getBoundingClientRect().height,
          bufferReason: document.querySelector('[data-dui-node="image-buffer"]').getAttribute('title'),
          flatHeight: document.querySelector('[data-dui-node="image-flat"]').getBoundingClientRect().height,
          unknownWidthPx: unknown.getBoundingClientRect().width,
          knownTag: known?.tagName ?? 'missing',
          knownClass: known instanceof HTMLElement ? known.className : '',
          knownWidth: known instanceof HTMLElement ? known.style.width : '',
          knownHeight: known instanceof HTMLElement ? known.style.height : '',
          knownTitle: known?.getAttribute('title') ?? '',
          unknownTag: unknown?.tagName ?? 'missing',
          unknownClass: unknown instanceof HTMLElement ? unknown.className : '',
          unknownWidth: unknown instanceof HTMLElement ? unknown.style.width : '',
          unknownHeight: unknown instanceof HTMLElement ? unknown.style.height : '',
          remainingImages: document.querySelectorAll('img[data-dui-node^="image-"]').length,
        };
      })()`,
  )) as Json;
  assert.equal(imageDiagnostics.knownTag, "DIV");
  assert.match(String(imageDiagnostics.knownClass), /dui-placeholder/);
  assert.equal(imageDiagnostics.knownWidth, "37px");
  assert.equal(imageDiagnostics.knownHeight, "23px");
  assert.match(String(imageDiagnostics.knownTitle), /image asset failed to load/);
  assert.equal(imageDiagnostics.unknownTag, "DIV");
  assert.match(String(imageDiagnostics.unknownClass), /dui-placeholder/);
  assert.equal(imageDiagnostics.unknownWidth, "");
  assert.equal(imageDiagnostics.unknownHeight, "");
  assert.equal(imageDiagnostics.remainingImages, 0);
  assert.equal(imageDiagnostics.bufferWidth, 0);
  assert.equal(imageDiagnostics.bufferHeight, 18);
  assert.match(String(imageDiagnostics.bufferReason), /image bytes were not materialized/);
  assert.equal(imageDiagnostics.flatHeight, 0);
  assert.ok(imageDiagnostics.unknownWidthPx > 0);
  await cdp.closePage(imagePage.page);

  // A lazy image under `display: none` is never fetched by the browser, even when the
  // executed layout called it intersecting. It must not hold the capture forever.
  const lazyAsset = `asset-${"0".repeat(63)}3.png`;
  writeFileSync(
    join(scratch, lazyAsset),
    Buffer.from(
      "89504e470d0a1a0a0000000d4948445200000001000000010806000000" +
        "1f15c4890000000d49444154789c63f8cf500f0003870180" +
        "5a347d6b0000000049454e44ae426082",
      "hex",
    ),
  );
  const lazyImage = (id: string): Json => ({
    kind: "element",
    id,
    tag: "img",
    props: {
      assetSrc: { kind: "literal", value: lazyAsset },
      alt: { kind: "literal", value: "" },
      loading: { kind: "literal", value: "lazy" },
      "data-dui-lazy-intersection": { kind: "literal", value: "intersecting" },
    },
    children: [],
    location,
  });
  const lazyModel: Json = {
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
          id: "lazy-root",
          tag: "main",
          children: [
            {
              kind: "element",
              id: "lazy-hidden",
              tag: "div",
              style: [declaration("display", { kind: "keyword", value: "none" })],
              children: [lazyImage("lazy-hidden-image")],
              location,
            },
            lazyImage("lazy-visible-image"),
          ],
          location,
        },
      },
    ],
  };
  const lazyPage = await openModel(cdp, scratch, "lazy-hidden", lazyModel, {
    component: "root",
    unresolvedLabels: false,
    assetBaseUrl: pathToFileURL(`${scratch}/`).href,
  });
  const lazyResult = (await cdp.evaluate(
    lazyPage.page,
    `Promise.race([
        window.__duiRenderSettled.then(() => 'settled'),
        new Promise((resolve) => setTimeout(() => resolve('timeout'), 5000)),
      ]).then((outcome) => ({
        outcome,
        hidden: document.querySelector('[data-dui-node="lazy-hidden-image"]')?.tagName ?? 'missing',
        visible: document.querySelector('[data-dui-node="lazy-visible-image"]')?.tagName ?? 'missing',
        visibleLoaded: document.querySelector('[data-dui-node="lazy-visible-image"]')?.naturalWidth ?? 0,
      }))`,
    true,
  )) as Json;
  assert.equal(lazyResult.outcome, "settled", JSON.stringify(lazyResult));
  assert.equal(lazyResult.hidden, "IMG", JSON.stringify(lazyResult));
  assert.equal(lazyResult.visible, "IMG", JSON.stringify(lazyResult));
  assert.equal(lazyResult.visibleLoaded, 1, JSON.stringify(lazyResult));
  await cdp.closePage(lazyPage.page);

  // Known intrinsic dimensions are facts about the bytes, not author size attributes. An
  // image the stylesheet stretches to its container keeps its aspect ratio, as in a browser.
  const fluidModel: Json = {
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
          id: "fluid-root",
          tag: "main",
          style: [
            declaration("display", { kind: "keyword", value: "block" }),
            declaration("width", { kind: "length", unit: "px", value: 200 }),
          ],
          children: [
            {
              kind: "element",
              id: "fluid-image",
              tag: "img",
              props: {
                assetSrc: { kind: "literal", value: lazyAsset },
                alt: { kind: "literal", value: "" },
                intrinsicWidth: { kind: "literal", value: 1 },
                intrinsicHeight: { kind: "literal", value: 1 },
              },
              style: [
                declaration("display", { kind: "keyword", value: "block" }),
                declaration("width", { kind: "length", unit: "percent", value: 100 }),
              ],
              children: [],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const fluidPage = await openModel(cdp, scratch, "fluid-image", fluidModel, {
    component: "root",
    unresolvedLabels: false,
    assetBaseUrl: pathToFileURL(`${scratch}/`).href,
  });
  await cdp.evaluate(fluidPage.page, "window.__duiRenderSettled", true);
  const fluid = (await cdp.evaluate(
    fluidPage.page,
    `(() => {
        const image = document.querySelector('[data-dui-node="fluid-image"]');
        const box = image?.getBoundingClientRect();
        return {
          tag: image?.tagName ?? 'missing',
          width: box?.width ?? 0,
          height: box?.height ?? 0,
          widthAttribute: image?.getAttribute('width') ?? null,
          heightAttribute: image?.getAttribute('height') ?? null,
        };
      })()`,
  )) as Json;
  assert.equal(fluid.tag, "IMG", JSON.stringify(fluid));
  assert.equal(fluid.width, 200, JSON.stringify(fluid));
  assert.equal(fluid.height, 200, JSON.stringify(fluid));
  assert.equal(fluid.widthAttribute, null, JSON.stringify(fluid));
  assert.equal(fluid.heightAttribute, null, JSON.stringify(fluid));
  await cdp.closePage(fluidPage.page);

  // A non-fill fit may use only the natural dimensions proven in the model. Loaded bytes
  // give Chrome the same fact, but render-web must not rely on that unrecorded knowledge.
  const fitEvidenceImage = (id: string, proven: boolean): Json => ({
    kind: "element",
    id,
    tag: "img",
    props: {
      assetSrc: { kind: "literal", value: lazyAsset },
      alt: { kind: "literal", value: "" },
      style: {
        kind: "object",
        properties: {
          objectFit: { kind: "literal", value: "cover" },
          objectPosition: { kind: "literal", value: "25% 75%" },
        },
      },
      ...(proven
        ? {
            intrinsicWidth: { kind: "literal", value: 1 },
            intrinsicHeight: { kind: "literal", value: 1 },
          }
        : {}),
    },
    style: [
      declaration("width", { kind: "length", unit: "px", value: 40 }),
      declaration("height", { kind: "length", unit: "px", value: 20 }),
      declaration("replacedContentFit", { kind: "keyword", value: "cover" }),
      declaration("replacedContentPosition", {
        kind: "position",
        x: { alignment: 0.25 },
        y: { alignment: 0.75 },
      }),
    ],
    children: [],
    location,
  });
  const fitEvidenceCanvas = (id: string, props: Json = {}): Json => ({
    kind: "element",
    id,
    tag: "canvas",
    props,
    style: [
      declaration("width", { kind: "length", unit: "px", value: 40 }),
      declaration("height", { kind: "length", unit: "px", value: 20 }),
      declaration("replacedContentFit", { kind: "keyword", value: "cover" }),
      declaration("replacedContentPosition", {
        kind: "position",
        x: { alignment: 0.25 },
        y: { alignment: 0.75 },
      }),
    ],
    children: [],
    location,
  });
  const fitEvidenceModel: Json = {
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
          id: "fit-evidence-root",
          tag: "main",
          children: [
            fitEvidenceImage("fit-evidence-known", true),
            fitEvidenceImage("fit-evidence-unknown", false),
            fitEvidenceCanvas("fit-evidence-canvas", {
              width: { kind: "literal", value: 40 },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-default-canvas"),
            fitEvidenceCanvas("fit-evidence-invalid-canvas", {
              width: { kind: "literal", value: "invalid" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-decimal-zero-canvas", {
              width: { kind: "literal", value: "0.5" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-plus-canvas", {
              width: { kind: "literal", value: " +42" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-trailing-canvas", {
              width: { kind: "literal", value: "42junk" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-negative-canvas", {
              width: { kind: "literal", value: "-1" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-negative-zero-canvas", {
              width: { kind: "literal", value: "-0" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-max-canvas", {
              width: { kind: "literal", value: "2147483647" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-too-large-canvas", {
              width: { kind: "literal", value: "2147483648" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-negative-large-canvas", {
              width: { kind: "literal", value: "-2147483648" },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-long-zero-canvas", {
              width: {
                kind: "literal",
                value: "0000000000000000000000000000000000000000000000000000000000000000",
              },
              height: { kind: "literal", value: 20 },
            }),
            fitEvidenceCanvas("fit-evidence-zero-canvas", {
              width: { kind: "literal", value: 0 },
              height: { kind: "literal", value: 20 },
            }),
            {
              kind: "element",
              id: "fit-evidence-unresolved-fit",
              tag: "img",
              props: {
                assetSrc: { kind: "literal", value: lazyAsset },
                alt: { kind: "literal", value: "" },
                intrinsicWidth: { kind: "literal", value: 1 },
                intrinsicHeight: { kind: "literal", value: 1 },
              },
              style: [
                declaration("width", { kind: "length", unit: "px", value: 40 }),
                declaration("height", { kind: "length", unit: "px", value: 20 }),
                declaration("replacedContentFit", {
                  kind: "unresolved",
                  text: "var(--fit)",
                  reason: "Cannot prove the winning built CSS cascade",
                }),
                declaration("replacedContentPosition", {
                  kind: "position",
                  x: { alignment: 0.25 },
                  y: { alignment: 0.75 },
                }),
              ],
              children: [],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const fitEvidencePage = await openModel(cdp, scratch, "fit-evidence", fitEvidenceModel, {
    component: "root",
    unresolvedLabels: false,
    assetBaseUrl: pathToFileURL(`${scratch}/`).href,
  });
  await cdp.evaluate(fitEvidencePage.page, "window.__duiRenderSettled", true);
  const fitEvidence = (await cdp.evaluate(
    fitEvidencePage.page,
    `(() => {
        const read = (id) => {
          const image = document.querySelector('[data-dui-node="' + id + '"]');
          return {
            fit: image instanceof HTMLElement ? image.style.objectFit : 'missing',
            position: image instanceof HTMLElement ? image.style.objectPosition : 'missing',
            unresolved: image instanceof HTMLElement ? image.dataset.duiUnresolved ?? '' : 'missing',
          };
        };
        return {
          known: read('fit-evidence-known'),
          unknown: read('fit-evidence-unknown'),
          zeroCanvas: read('fit-evidence-zero-canvas'),
          canvas: read('fit-evidence-canvas'),
          defaultCanvas: read('fit-evidence-default-canvas'),
          invalidCanvas: read('fit-evidence-invalid-canvas'),
          decimalZeroCanvas: read('fit-evidence-decimal-zero-canvas'),
          plusCanvas: read('fit-evidence-plus-canvas'),
          trailingCanvas: read('fit-evidence-trailing-canvas'),
          negativeCanvas: read('fit-evidence-negative-canvas'),
          negativeZeroCanvas: read('fit-evidence-negative-zero-canvas'),
          maxCanvas: read('fit-evidence-max-canvas'),
          tooLargeCanvas: read('fit-evidence-too-large-canvas'),
          negativeLargeCanvas: read('fit-evidence-negative-large-canvas'),
          longZeroCanvas: read('fit-evidence-long-zero-canvas'),
          unresolvedFit: read('fit-evidence-unresolved-fit'),
        };
      })()`,
  )) as Json;
  assert.deepEqual(
    fitEvidence.known,
    { fit: "cover", position: "25% 75%", unresolved: "" },
    JSON.stringify(fitEvidence),
  );
  assert.equal(fitEvidence.unknown.fit, "", JSON.stringify(fitEvidence));
  assert.equal(fitEvidence.unknown.position, "", JSON.stringify(fitEvidence));
  assert.match(
    String(fitEvidence.unknown.unresolved),
    /replacedContentFit/,
    JSON.stringify(fitEvidence),
  );
  const appliedFit = { fit: "cover", position: "25% 75%", unresolved: "" };
  for (const provenCanvas of [
    fitEvidence.canvas,
    fitEvidence.defaultCanvas,
    fitEvidence.invalidCanvas,
    fitEvidence.plusCanvas,
    fitEvidence.trailingCanvas,
    fitEvidence.negativeCanvas,
    fitEvidence.maxCanvas,
    fitEvidence.negativeLargeCanvas,
  ]) {
    assert.deepEqual(provenCanvas, appliedFit, JSON.stringify(fitEvidence));
  }
  assert.equal(fitEvidence.tooLargeCanvas.fit, "", JSON.stringify(fitEvidence));
  assert.equal(fitEvidence.tooLargeCanvas.position, "", JSON.stringify(fitEvidence));
  assert.match(
    String(fitEvidence.tooLargeCanvas.unresolved),
    /replacedContentFit/,
    JSON.stringify(fitEvidence),
  );
  for (const zeroCanvas of [
    fitEvidence.decimalZeroCanvas,
    fitEvidence.negativeZeroCanvas,
    fitEvidence.longZeroCanvas,
    fitEvidence.zeroCanvas,
  ]) {
    assert.equal(zeroCanvas.fit, "", JSON.stringify(fitEvidence));
    assert.equal(zeroCanvas.position, "", JSON.stringify(fitEvidence));
    assert.match(String(zeroCanvas.unresolved), /replacedContentFit/, JSON.stringify(fitEvidence));
  }
  assert.equal(fitEvidence.unresolvedFit.fit, "", JSON.stringify(fitEvidence));
  assert.equal(fitEvidence.unresolvedFit.position, "", JSON.stringify(fitEvidence));
  assert.match(
    String(fitEvidence.unresolvedFit.unresolved),
    /replacedContentFit/,
    JSON.stringify(fitEvidence),
  );
  await cdp.closePage(fitEvidencePage.page);
}
