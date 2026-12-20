import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";
import {
  CANVAS_DIRECT_CSS_PATH,
  buildSupportMatrix,
  effectForCssProperty,
  formatGpuiViewerCell,
  loadCanvasDirectCss,
  parseCanvasDirectCss,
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
    viewerCss: { alpha: "alpha-css" },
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
  assert.equal(alpha.viewerCssProperty, "alpha-css");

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
  const input = syntheticInput();
  input.viewerCss = { missing: "missing-css" };
  assert.throws(() => buildSupportMatrix(input), /viewer directCss contains unknown/);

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
  assert.match(first, /\| GPUI viewer \| Canvas viewer \|/);
  assert.match(first, /\| `beta` \| .* \| layout \| no \|/);
  assert.match(first, /\| `alpha` \| .* \| — \| yes \|/);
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
  assert.match(markdown, /\| `alpha` \| .* \| 1\/2 \| yes \|/);
  assert.match(markdown, /\| `beta` \| .* \| layout \| no \|/);
  assert.match(markdown, /\| `gamma` \| .* \| 0\/1 \| no \|/);
  assert.match(markdown, /- Consumed by dui-layout: 1/);
  assert.match(markdown, /- Paint only: 1/);
  assert.match(markdown, /- Unsupported gpui style cells and no geometry consumption: 1/);
  assert.match(markdown, /- Recorded by neither source: 0/);
});

test("buildSupportMatrix omits the Canvas column when directCss is absent", () => {
  const input = syntheticInput();
  input.viewerCss = null;
  const matrix = buildSupportMatrix(input);
  assert.equal(
    matrix.modelProperties.every((row) => row.viewerCssProperty === null),
    true,
  );
  const markdown = renderSupportMatrixMarkdown(matrix, { canvasViewer: false });
  assert.match(markdown, /\| GPUI viewer \|/);
  assert.doesNotMatch(markdown, /\| Canvas viewer \|/);
  assert.match(markdown, /directCss\.ts` is absent/);
  assert.match(markdown, /\| `alpha` \| .* \| — \|/);
  assert.doesNotMatch(markdown, /\| `alpha` \| .* \| — \| yes \|/);
});

test("parseCanvasDirectCss rejects a module that is not a string map", () => {
  assert.deepEqual(parseCanvasDirectCss({ alpha: "alpha-css" }), { alpha: "alpha-css" });
  assert.throws(() => parseCanvasDirectCss(null), /does not export a directCss object/);
  assert.throws(() => parseCanvasDirectCss({ alpha: 1 }), /is not a CSS property name/);
});

test("loadCanvasDirectCss skips the import when the Canvas file is absent", async () => {
  const missing = mkdtempSync(join(tmpdir(), "dui-support-matrix-"));
  let calls = 0;
  const absent = await loadCanvasDirectCss(missing, async () => {
    calls += 1;
    return { directCss: { alpha: "alpha-css" } };
  });
  assert.equal(absent, null);
  assert.equal(calls, 0);
});

test("loadCanvasDirectCss reads directCss only after the file exists", async () => {
  const rootDir = mkdtempSync(join(tmpdir(), "dui-support-matrix-"));
  const file = join(rootDir, CANVAS_DIRECT_CSS_PATH);
  mkdirSync(join(rootDir, "apps/canvas/src/features/model"), { recursive: true });
  writeFileSync(file, "export const directCss = { alpha: 'alpha-css' };\n");
  let specifier = "";
  const loaded = await loadCanvasDirectCss(rootDir, async (requested) => {
    specifier = requested;
    return { directCss: { alpha: "alpha-css" } };
  });
  assert.equal(specifier, "../apps/canvas/src/features/model/directCss.ts");
  assert.deepEqual(loaded, { alpha: "alpha-css" });
});

test("loadCanvasDirectCss imports the repo Canvas module without a static import", async () => {
  const source = readFileSync(new URL("./support-matrix.mts", import.meta.url), "utf8");
  assert.doesNotMatch(source, /^import\s[\s\S]*from\s+["'][^"']*directCss\.ts["']/m);
  assert.match(source, /await import\("\.\.\/apps\/canvas\/src\/features\/model\/directCss\.ts"\)/);
  const repo = resolve(import.meta.dirname, "..");
  const loaded = await loadCanvasDirectCss(repo);
  assert.equal(loaded?.display, "display");
  assert.equal(loaded?.flexBasis, "flex-basis");
});
