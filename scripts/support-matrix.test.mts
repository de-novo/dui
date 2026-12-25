import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSupportMatrix,
  chromeTestable,
  effectForCssProperty,
  formatGpuiViewerCell,
  renderSupportMatrixMarkdown,
  stableStringify,
  summarizeGpuiViewer,
  summarizeRendererCells,
  type SupportMatrixInput,
} from "./support-matrix.mts";

test("effectForCssProperty returns registry facts or the conservative default", () => {
  assert.deepEqual(
    effectForCssProperty("paint-only", {
      "paint-only": { affectsPaint: true, affectsLayout: false, category: "paint" },
    }),
    {
      cssProperty: "paint-only",
      category: "paint",
      affectsPaint: true,
      affectsLayout: false,
      classified: true,
    },
  );
  assert.deepEqual(effectForCssProperty("unknown", {}), {
    cssProperty: "unknown",
    category: "conservative",
    affectsPaint: true,
    affectsLayout: true,
    classified: false,
  });
});

test("summarizeRendererCells separates style counts from other cells", () => {
  const summary = summarizeRendererCells([
    { cell: "style.alpha=length:px", status: "supported" },
    { cell: "style.alpha=color", status: "unsupported", reason: "no color" },
    { cell: "style.beta=keyword:auto", status: "supported" },
    { cell: "when.width>=300", status: "unsupported", reason: "runtime only" },
  ]);
  assert.deepEqual(summary.styleCounts.get("alpha"), { supported: 1, total: 2 });
  assert.deepEqual(summary.styleCounts.get("beta"), { supported: 1, total: 1 });
  assert.equal(summary.styleCounts.has("when"), false);
  assert.deepEqual(summary.nonStyleCells.get("when.width>=300"), {
    status: "unsupported",
    reason: "runtime only",
  });
});

test("summarizeRendererCells rejects malformed, duplicate, and unknown-status cells", () => {
  assert.throws(
    () => summarizeRendererCells([{ cell: "style.alpha", status: "supported" }]),
    /malformed style cell/,
  );
  assert.throws(
    () =>
      summarizeRendererCells([
        { cell: "style.alpha=length:px", status: "supported" },
        { cell: "style.alpha=length:px", status: "unsupported" },
      ]),
    /duplicate renderer cell/,
  );
  assert.throws(
    () => summarizeRendererCells([{ cell: "style.alpha=length:px", status: "partial" }]),
    /unknown status/,
  );
});

function syntheticInput(): SupportMatrixInput {
  return {
    expandFacts: {
      modelProperties: [
        { property: "alpha", cssProperty: "alpha-css" },
        { property: "beta", cssProperty: null },
        { property: "gamma", cssProperty: null },
      ],
      chromeProperties: [
        {
          cssProperty: "alpha-css",
          handled: true,
          modelProperties: ["alpha"],
          affectedModelProperties: ["alpha"],
          decomposedCssProperties: ["alpha-css"],
          logicalCompetitors: [],
          effectiveModelProperties: ["alpha"],
        },
        {
          cssProperty: "alpha-alias",
          handled: true,
          modelProperties: ["alpha"],
          affectedModelProperties: ["alpha"],
          decomposedCssProperties: ["alpha-alias"],
          logicalCompetitors: [],
          effectiveModelProperties: ["alpha"],
        },
        {
          cssProperty: "beta-css",
          handled: true,
          modelProperties: ["beta"],
          affectedModelProperties: ["beta"],
          decomposedCssProperties: ["beta-css"],
          logicalCompetitors: [],
          effectiveModelProperties: ["beta"],
        },
        {
          cssProperty: "alpha-shorthand",
          handled: false,
          modelProperties: [],
          affectedModelProperties: ["alpha"],
          decomposedCssProperties: ["alpha-css"],
          logicalCompetitors: [],
          effectiveModelProperties: ["alpha"],
        },
        {
          cssProperty: "evidence-only",
          handled: true,
          modelProperties: [],
          affectedModelProperties: [],
          decomposedCssProperties: ["evidence-only"],
          logicalCompetitors: [],
          effectiveModelProperties: [],
        },
        {
          cssProperty: "z-gap",
          handled: false,
          modelProperties: [],
          affectedModelProperties: [],
          decomposedCssProperties: ["z-gap"],
          logicalCompetitors: [],
          effectiveModelProperties: [],
        },
        {
          cssProperty: "a-gap",
          handled: false,
          modelProperties: [],
          affectedModelProperties: [],
          decomposedCssProperties: ["a-gap"],
          logicalCompetitors: [],
          effectiveModelProperties: [],
        },
      ],
    },
    layoutFacts: {
      modelProperties: [
        { property: "alpha", affectsGeometry: false, inherited: true },
        { property: "beta", affectsGeometry: true, inherited: false },
        { property: "gamma", affectsGeometry: false, inherited: false },
      ],
    },
    cssEffects: {
      "alpha-css": { affectsPaint: true, affectsLayout: false, category: "paint" },
      "beta-css": { affectsPaint: true, affectsLayout: true, category: "geometry" },
    },
    renderers: {
      web: {
        cells: [
          { cell: "style.alpha=length:px", status: "supported" },
          { cell: "style.alpha=color", status: "unsupported", reason: "no color" },
          { cell: "style.beta=keyword:auto", status: "unsupported" },
          { cell: "when.width>=300", status: "supported" },
          { cell: "node.tag=div", status: "unsupported", reason: "not mapped" },
        ],
      },
      other: {
        cells: [
          { cell: "style.alpha=length:px", status: "unsupported" },
          { cell: "style.beta=keyword:auto", status: "supported" },
          { cell: "when.width>=300", status: "unsupported", reason: "runtime only" },
          { cell: "motion.opacity", status: "supported" },
        ],
      },
    },
    inputConverterEntries: ["rules/input/z.json", "rules/input/a.json"],
  };
}

test("buildSupportMatrix derives rows, inverse mappings, gaps, totals, and summaries", () => {
  const matrix = buildSupportMatrix(syntheticInput());
  assert.equal(matrix.schemaVersion, 1);
  assert.deepEqual(matrix.inputConverters, {
    registryPattern: "rules/input/*.json",
    entries: ["rules/input/a.json", "rules/input/z.json"],
  });

  const [alpha, beta, gamma] = matrix.modelProperties;
  assert.deepEqual(alpha.cssInputNames, ["alpha-alias", "alpha-css", "alpha-shorthand"]);
  assert.deepEqual(alpha.directChromeCssInputNames, ["alpha-alias", "alpha-css"]);
  assert.deepEqual(alpha.effectiveChromeCssInputNames, [
    "alpha-alias",
    "alpha-css",
    "alpha-shorthand",
  ]);
  assert.deepEqual(alpha.effectClasses, ["conservative", "paint"]);
  assert.deepEqual(alpha.renderers, {
    other: { supported: 0, total: 1 },
    web: { supported: 1, total: 2 },
  });
  assert.equal(alpha.affectsGeometry, false);
  assert.equal(alpha.inherited, true);
  assert.equal(alpha.viewerCssProperty, null);

  assert.deepEqual(beta.cssInputNames, ["beta-css"]);
  assert.equal(beta.canonicalCssProperty, null);
  assert.equal(beta.viewerCssProperty, null);
  assert.deepEqual(beta.renderers, {
    other: { supported: 1, total: 1 },
    web: { supported: 0, total: 1 },
  });
  assert.deepEqual(gamma.cssInputNames, []);
  assert.deepEqual(gamma.renderers, {
    other: { supported: 0, total: 0 },
    web: { supported: 0, total: 0 },
  });

  assert.deepEqual(
    matrix.styleGaps.map((gap) => gap.cssProperty),
    ["a-gap", "evidence-only", "z-gap"],
  );
  assert.deepEqual(matrix.summary, {
    modelProperties: 3,
    chromePropertiesMeasured: 7,
    unmappedChromeProperties: 3,
    modelPropertiesWithoutRendererSupport: 1,
    inputConverterRegistryEntries: 2,
    renderers: {
      other: { supported: 1, total: 2 },
      web: { supported: 1, total: 3 },
    },
  });

  const nonStyle = new Map(matrix.nonStyleCells.map((row) => [row.cell, row.renderers]));
  assert.deepEqual(nonStyle.get("when.width>=300"), {
    other: { status: "unsupported", reason: "runtime only" },
    web: { status: "supported" },
  });
  assert.deepEqual(nonStyle.get("node.tag=div"), {
    web: { status: "unsupported", reason: "not mapped" },
  });
  assert.deepEqual(nonStyle.get("motion.opacity"), {
    other: { status: "supported" },
  });
});

test("buildSupportMatrix validates cross-source property references", () => {
  const layoutInput = syntheticInput();
  layoutInput.layoutFacts.modelProperties.pop();
  assert.throws(() => buildSupportMatrix(layoutInput), /layout facts are missing/);

  const mappingInput = syntheticInput();
  mappingInput.expandFacts.chromeProperties[0].modelProperties = ["missing"];
  assert.throws(() => buildSupportMatrix(mappingInput), /maps to unknown model property/);
});

test("stableStringify is deterministic and sorts object keys recursively", () => {
  assert.equal(
    stableStringify({ z: 1, a: { z: 2, a: 3 }, list: [{ b: 1, a: 2 }] }),
    '{\n  "a": {\n    "a": 3,\n    "z": 2\n  },\n  "list": [\n    {\n      "a": 2,\n      "b": 1\n    }\n  ],\n  "z": 1\n}\n',
  );
});

test("renderSupportMatrixMarkdown is deterministic and carries the generated header", () => {
  const matrix = buildSupportMatrix(syntheticInput());
  const first = renderSupportMatrixMarkdown(matrix);
  assert.equal(first, renderSupportMatrixMarkdown(matrix));
  assert.match(first, /Generated by scripts\/support-matrix\.mts — do not edit\./);
  assert.match(
    first,
    /\| `alpha` \| `alpha-alias`, `alpha-css`, `alpha-shorthand` \| conservative, paint \|/,
  );
  assert.match(first, /\| `a-gap` \| conservative \|/);
  assert.match(first, /\| GPUI viewer \|$/m);
  assert.doesNotMatch(first, /Canvas viewer \|/);
  assert.match(first, /\| `beta` \| .* \| layout \|$/m);
  assert.match(first, /\| `alpha` \| .* \| — \|$/m);
  assert.doesNotMatch(first, /20\d\d-\d\d-\d\dT/);
  assert.deepEqual(summarizeGpuiViewer(matrix), {
    layout: 1,
    paint: 0,
    unsupported: 0,
    unrecorded: 2,
  });
});

test("formatGpuiViewerCell reads geometry consumption and gpui paint cells", () => {
  assert.equal(formatGpuiViewerCell(true, { supported: 3, total: 20 }), "layout 3/20");
  assert.equal(formatGpuiViewerCell(true, { supported: 0, total: 0 }), "layout");
  assert.equal(formatGpuiViewerCell(true, undefined), "layout");
  assert.equal(formatGpuiViewerCell(false, { supported: 1, total: 4 }), "1/4");
  assert.equal(formatGpuiViewerCell(false, { supported: 0, total: 4 }), "0/4");
  assert.equal(formatGpuiViewerCell(false, undefined), "—");
  assert.equal(formatGpuiViewerCell(false, { supported: 0, total: 0 }), "—");
});

test("GPUI viewer column follows rules/render gpui cells without a handwritten status list", () => {
  const input = syntheticInput();
  input.renderers.gpui = {
    cells: [
      { cell: "style.alpha=length:px", status: "supported" },
      { cell: "style.alpha=color", status: "unsupported" },
      { cell: "style.gamma=keyword:auto", status: "unsupported" },
    ],
  };
  const markdown = renderSupportMatrixMarkdown(buildSupportMatrix(input));
  assert.match(markdown, /\| `alpha` \| .* \| 1\/2 \|$/m);
  assert.match(markdown, /\| `beta` \| .* \| layout \|$/m);
  assert.match(markdown, /\| `gamma` \| .* \| 0\/1 \|$/m);
  assert.match(markdown, /- Consumed by dui-layout: 1/);
  assert.match(markdown, /- Paint only: 1/);
  assert.match(markdown, /- Unsupported gpui style cells and no geometry consumption: 1/);
  assert.match(markdown, /- Recorded by neither source: 0/);
});

test("buildSupportMatrix keeps viewerCssProperty null after the Canvas viewer removal", () => {
  const matrix = buildSupportMatrix(syntheticInput());
  assert.equal(
    matrix.modelProperties.every((row) => row.viewerCssProperty === null),
    true,
  );
  const markdown = renderSupportMatrixMarkdown(matrix);
  assert.match(markdown, /- Canvas viewer: removed with `apps\/canvas`/);
  assert.doesNotMatch(markdown, /\| Canvas viewer \|/);
});

test("chromeTestable leaves out only the cells no picture of Chrome can test", () => {
  const unproven = (cell: string, detail: string) => ({
    cell,
    status: "unsupported",
    reason: "no-official-renderer-proof",
    detail,
  });
  assert.deepEqual(
    chromeTestable([
      { cell: "style.a=x", status: "supported" },
      { cell: "style.a=y", status: "unsupported", reason: "assertion-failed", detail: "differs" },
      { cell: "style.a=unresolved", status: "unsupported", reason: "placeholder-only" },
      unproven(
        "style.b=native",
        "Chrome cannot draw this value, so no picture of Chrome proves it",
      ),
      unproven(
        "style.b=mode",
        "the web renderer's picture of this value differs from Chrome's own drawing",
      ),
      unproven("style.b=other", "no reason this function knows"),
      { cell: "node.tag=div", status: "unsupported", reason: "placeholder-only" },
    ]),
    { supported: 1, total: 3, placeholder: 1, noWebForm: 1, referenceCannotDraw: 1 },
  );
});
