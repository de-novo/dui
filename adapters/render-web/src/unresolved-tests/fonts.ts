import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, fixtureModel, resolvedBackground, openModel } from "./kit.js";
import type { labelsPageTests } from "./labels.js";

export async function rootFontFallbackTests(
  cdp: ChromeCdp,
  scratch: string,
  labelsPageTestsShared: Awaited<ReturnType<typeof labelsPageTests>>,
) {
  const { input } = labelsPageTestsShared;

  const fallbackModel = fixtureModel(resolvedBackground);
  delete fallbackModel.documentStyle.rootFontSize;
  const fallback = await openModel(cdp, scratch, "root-font-fallback", fallbackModel, input);
  const fallbackDiagnostics = (await cdp.evaluate(
    fallback.page,
    `(() => ({
        remWidth: getComputedStyle(document.querySelector('[data-dui-node="rem-probe"]')).width,
        marked: document.documentElement.classList.contains('dui-unresolved'),
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
  )) as Json;
  assert.equal(fallbackDiagnostics.remWidth, "32px", "unproven root falls back to 16px");
  assert.equal(fallbackDiagnostics.marked, true, "the fallback root carries the unresolved marker");
  assert.match(String(fallbackDiagnostics.marker), /root font size is unproven/);
  await cdp.closePage(fallback.page);

  const schemeModel = fixtureModel(resolvedBackground);
  schemeModel.documentStyle.colorScheme = "dark";
  const provenScheme = await openModel(cdp, scratch, "proven-color-scheme", schemeModel, {
    component: "root",
    unresolvedLabels: true,
  });
  const schemeDiagnostics = (await cdp.evaluate(
    provenScheme.page,
    `(() => ({
        background: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
  )) as Json;
  assert.equal(
    schemeDiagnostics.background,
    "rgb(23, 23, 23)",
    "proven model scheme selects dark declarations",
  );
  assert.equal(schemeDiagnostics.marker, "", "a proven scheme has no fallback marker");
  await cdp.closePage(provenScheme.page);

  const explicitLight = await openModel(cdp, scratch, "explicit-light-scheme", schemeModel, {
    component: "root",
    colorScheme: "light",
    unresolvedLabels: true,
  });
  assert.equal(
    await cdp.evaluate(
      explicitLight.page,
      `getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor`,
    ),
    "rgba(0, 0, 0, 0)",
    "an explicit caller scheme wins over the model",
  );
  await cdp.closePage(explicitLight.page);

  const unprovenScheme = await openModel(
    cdp,
    scratch,
    "unproven-color-scheme",
    fixtureModel(resolvedBackground),
    {
      component: "root",
      unresolvedLabels: true,
    },
  );
  const unprovenSchemeDiagnostics = (await cdp.evaluate(
    unprovenScheme.page,
    `(() => ({
        background: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
        marked: document.documentElement.classList.contains('dui-unresolved'),
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
  )) as Json;
  assert.equal(unprovenSchemeDiagnostics.background, "rgba(0, 0, 0, 0)");
  assert.equal(unprovenSchemeDiagnostics.marked, true);
  assert.match(String(unprovenSchemeDiagnostics.marker), /color scheme is unproven/);
  await cdp.closePage(unprovenScheme.page);
}

export async function fontFaceTests(cdp: ChromeCdp, scratch: string) {
  // Font-face declarations are evidence, not permission to use a font. Only a face whose
  // owning sheet execution proved screen-applicable is installed; an unknown face marks text
  // that depends on it unresolved instead of letting a fallback measurement look intentional.
  const sha = "0".repeat(64);
  const fontSource = (asset: string) => ({
    kind: "asset",
    path: asset,
    asset,
    sha256: sha,
    bytes: 1,
    format: "woff2",
  });
  const fontFace = (family: string, evidence?: Json) => ({
    id: `face-${family}`,
    family,
    ...(evidence ? { screenEvidence: evidence } : {}),
    sources: [fontSource(`${family.replaceAll(" ", "-")}.woff2`)],
    origin: "syntax",
    location,
  });
  const fontEvidenceModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: sha }],
    documentStyle: {
      fontFaces: [
        fontFace("Evidence Applied", { status: "applies", media: "" }),
        fontFace("Evidence Print", {
          status: "does-not-apply",
          media: "print",
          reason: "the settled sheet does not apply to the screen medium",
        }),
        fontFace("Evidence Unknown", {
          status: "unknown",
          reason: "its sheet's settled screen applicability is unknown",
        }),
        fontFace("Evidence Absent"),
      ],
    },
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "font-evidence-root",
          tag: "main",
          children: [
            {
              kind: "element",
              id: "font-evidence-applied",
              tag: "div",
              style: [
                declaration("fontFamily", {
                  kind: "keyword",
                  value: '"Evidence Applied", monospace',
                }),
              ],
              children: [text("font-evidence-applied-text", "applied")],
              location,
            },
            {
              kind: "element",
              id: "font-evidence-unknown",
              tag: "div",
              style: [
                declaration("fontFamily", {
                  kind: "keyword",
                  value: '"Evidence Unknown", monospace',
                }),
              ],
              children: [text("font-evidence-unknown-text", "unknown")],
              location,
            },
            {
              kind: "element",
              id: "font-evidence-absent",
              tag: "div",
              style: [
                declaration("fontFamily", {
                  kind: "keyword",
                  value: '"Evidence Absent", monospace',
                }),
              ],
              children: [text("font-evidence-absent-text", "absent")],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const fontPage = await openModel(cdp, scratch, "font-evidence", fontEvidenceModel, {
    component: "root",
    unresolvedLabels: false,
    assetBaseUrl: pathToFileURL(`${scratch}/`).href,
  });
  await cdp.evaluate(fontPage.page, "window.__duiRenderSettled", true);
  const fontEvidence = (await cdp.evaluate(
    fontPage.page,
    `(() => {
        const applied = document.querySelector('[data-dui-node="font-evidence-applied"]');
        const unknown = document.querySelector('[data-dui-node="font-evidence-unknown"]');
        const absent = document.querySelector('[data-dui-node="font-evidence-absent"]');
        return {
          fonts: Array.from(document.fonts).map((face) => face.family).sort(),
          appliedData: applied instanceof HTMLElement ? applied.dataset.duiUnresolved ?? '' : 'missing',
          unknownData: unknown instanceof HTMLElement ? unknown.dataset.duiUnresolved ?? '' : 'missing',
          absentData: absent instanceof HTMLElement ? absent.dataset.duiUnresolved ?? '' : 'missing',
        };
      })()`,
  )) as Json;
  assert.deepEqual(fontEvidence.fonts, ['"Evidence Applied"'], JSON.stringify(fontEvidence));
  assert.equal(fontEvidence.appliedData, "", JSON.stringify(fontEvidence));
  assert.match(String(fontEvidence.unknownData), /fontFamily/, JSON.stringify(fontEvidence));
  assert.match(String(fontEvidence.absentData), /fontFamily/, JSON.stringify(fontEvidence));
  await cdp.closePage(fontPage.page);
}

export async function relativeFontTests(cdp: ChromeCdp, scratch: string) {
  const relativeFontModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    documentStyle: {
      rootFontSize: { value: 16, unit: "px" },
    },
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "font-root",
          tag: "main",
          children: [
            {
              kind: "element",
              id: "em-parent",
              tag: "div",
              style: [declaration("fontSize", { kind: "length", value: 2, unit: "em" })],
              children: [
                {
                  kind: "element",
                  id: "em-child",
                  tag: "span",
                  style: [
                    declaration("display", { kind: "keyword", value: "inline-block" }),
                    declaration("marginTop", { kind: "length", value: -0.25, unit: "em" }),
                  ],
                  children: [text("em-child-text", "child")],
                  location,
                },
                {
                  kind: "element",
                  id: "em-inherit-child",
                  tag: "span",
                  style: [declaration("fontSize", { kind: "keyword", value: "inherit" })],
                  children: [text("em-inherit-text", "inherit")],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "lh-parent",
              tag: "div",
              style: [
                declaration("fontSize", { kind: "length", value: 20, unit: "px" }),
                declaration("lineHeight", { kind: "length", value: 1.5, unit: "em" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "lh-child",
                  tag: "span",
                  style: [declaration("fontSize", { kind: "length", value: 10, unit: "px" })],
                  children: [text("lh-child-text", "line")],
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
  const relativeFontPage = await openModel(cdp, scratch, "relative-font", relativeFontModel, {
    component: "root",
    unresolvedLabels: false,
  });
  const relativeFontMetrics = (await cdp.evaluate(
    relativeFontPage.page,
    `(() => {
        const read = (id) => {
          const el = document.querySelector('[data-dui-node="' + id + '"]');
          const cs = el ? getComputedStyle(el) : null;
          return {
            fontSize: cs?.fontSize ?? '',
            marginTop: cs?.marginTop ?? '',
            lineHeight: cs?.lineHeight ?? '',
            inlineFontSize: el instanceof HTMLElement ? el.style.fontSize : '',
          };
        };
        return {
          parent: read('em-parent'),
          child: read('em-child'),
          inheritChild: read('em-inherit-child'),
          lhChild: read('lh-child'),
        };
      })()`,
  )) as Json;
  assert.equal(relativeFontMetrics.parent.fontSize, "32px");
  assert.equal(relativeFontMetrics.child.fontSize, "32px");
  assert.equal(relativeFontMetrics.child.marginTop, "-8px");
  assert.equal(relativeFontMetrics.child.inlineFontSize, "");
  assert.equal(relativeFontMetrics.inheritChild.fontSize, "32px");
  assert.equal(relativeFontMetrics.lhChild.fontSize, "10px");
  assert.equal(relativeFontMetrics.lhChild.lineHeight, "30px");
  await cdp.closePage(relativeFontPage.page);
}
