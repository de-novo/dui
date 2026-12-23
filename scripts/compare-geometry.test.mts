import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import { analyzeGeometry, type GeometryInput, type Rect } from "./geometry-root-causes.mts";

type GeometryCaseResult = {
  status: number | null;
  stdout: string;
  stderr: string;
  report: Record<string, any>;
};

function runGeometryCase(
  stage: string,
  model: Record<string, unknown>,
  chrome: Record<string, unknown>,
  boxes: Record<string, unknown>[],
): GeometryCaseResult {
  const modelPath = join(stage, "model.json");
  const chromePath = join(stage, "chrome.json");
  const boxesPath = join(stage, "boxes.json");
  const outPath = join(stage, "geometry.json");
  writeFileSync(modelPath, JSON.stringify(model));
  writeFileSync(chromePath, JSON.stringify(chrome));
  writeFileSync(boxesPath, JSON.stringify(boxes));
  const result = spawnSync(
    process.execPath,
    [
      resolve(import.meta.dirname, "compare-geometry.mts"),
      "--model",
      modelPath,
      "--component",
      "test#Root",
      "--chrome",
      chromePath,
      "--boxes",
      boxesPath,
      "--out",
      outPath,
    ],
    { encoding: "utf8" },
  );
  return {
    status: result.status,
    stdout: result.stdout,
    stderr: result.stderr,
    report: existsSync(outPath) ? JSON.parse(readFileSync(outPath, "utf8")) : {},
  };
}

function positioningChains({
  positioningSources,
  positioningExclusions,
}: GeometryCaseResult["report"]) {
  const chains: Record<string, string[]> = {};
  for (const { nodeId, sourceNodeId } of positioningExclusions) {
    const ids: string[] = [];
    let id: string | null = sourceNodeId;
    while (id !== null) {
      assert.ok(!ids.includes(id), "positioning source cycle");
      ids.push(id);
      id = positioningSources[id].parentSourceNodeId;
    }
    chains[nodeId] = ids;
  }
  return chains;
}

function textChildren(value: string): Record<string, unknown>[] {
  return [{ kind: "text", parts: [{ kind: "literal", value }] }];
}

function element(
  id: string,
  tag: string,
  children: Record<string, unknown>[],
): Record<string, unknown> {
  return { kind: "element", id, tag, style: [], props: {}, children };
}

function rect(x: number, y: number, width = 100, height = 20): Rect {
  return { x, y, width, height };
}

function entry(
  key: string,
  actual: Rect,
  expected: Rect,
  relations: Partial<GeometryInput> = {},
): GeometryInput {
  return { key, actual, expected, ...relations };
}

function classifications(inputs: GeometryInput[]): Map<string, string> {
  return new Map(analyzeGeometry(inputs, 4).map((row) => [row.key, row.classification]));
}

test("a single root shift marks descendants as inherited drift", () => {
  const rootExpected = rect(0, 0, 100, 100);
  const rootActual = rect(20, 24, 100, 100);
  const childExpected = rect(10, 10, 80, 20);
  const childActual = rect(30, 34, 80, 20);
  const grandchildExpected = rect(15, 15, 30, 10);
  const grandchildActual = rect(35, 39, 30, 10);
  const result = classifications([
    entry("root", rootActual, rootExpected),
    entry("child", childActual, childExpected, {
      parentKey: "root",
      actualParent: rootActual,
      expectedParent: rootExpected,
    }),
    entry("grandchild", grandchildActual, grandchildExpected, {
      parentKey: "child",
      actualParent: childActual,
      expectedParent: childExpected,
    }),
  ]);
  assert.equal(result.get("root"), "root-cause");
  assert.equal(result.get("child"), "inherited-drift");
  assert.equal(result.get("grandchild"), "inherited-drift");
});

test("independent roots in separate stable parents are both root causes", () => {
  const parent = rect(0, 0, 300, 200);
  const leftExpected = rect(0, 0, 100, 20);
  const leftActual = rect(0, 0, 112, 20);
  const rightExpected = rect(150, 40, 100, 20);
  const rightActual = rect(150, 49, 100, 20);
  const result = classifications([
    entry("parent", parent, parent),
    entry("left", leftActual, leftExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
    entry("right", rightActual, rightExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
  ]);
  assert.equal(result.get("left"), "root-cause");
  assert.equal(result.get("right"), "root-cause");
});

test("a resize-only root is a root cause and the displaced sibling is inherited drift", () => {
  const parent = rect(0, 0, 200, 200);
  const rootExpected = rect(0, 0, 200, 50);
  const rootActual = rect(0, 0, 200, 74);
  const child = rect(10, 10, 100, 20);
  const siblingExpected = rect(0, 50, 200, 20);
  const siblingActual = rect(0, 74, 200, 20);
  const inputs = [
    entry("parent", parent, parent),
    entry("root", rootActual, rootExpected, {
      parentKey: "parent",
      actualParent: parent,
      expectedParent: parent,
    }),
    entry("child", child, child, {
      parentKey: "root",
      actualParent: rootActual,
      expectedParent: rootExpected,
    }),
    entry("sibling", siblingActual, siblingExpected, {
      parentKey: "parent",
      previousSiblingKey: "root",
      actualParent: parent,
      expectedParent: parent,
      actualPreviousSibling: rootActual,
      expectedPreviousSibling: rootExpected,
    }),
  ];
  const analyses = analyzeGeometry(inputs, 4);
  const result = new Map(analyses.map((row) => [row.key, row.classification]));
  const sibling = analyses.find((row) => row.key === "sibling");
  assert.equal(result.get("root"), "root-cause");
  assert.equal(result.get("child"), "within-threshold");
  assert.equal(result.get("sibling"), "inherited-drift");
  assert.equal(sibling?.relativeToParent?.deltas.y, 24);
  assert.equal(sibling?.previousSiblingOffset?.deltas.y, 24);
  assert.equal(sibling?.previousSiblingOffset?.deltas.yFromBottom, 0);
  assert.equal(sibling?.localMaxAbsDelta, 0);
});

test("an element with an unpaired parent is not reported as a root cause", () => {
  const result = classifications([
    entry("orphan", rect(10, 20, 120, 20), rect(10, 20, 100, 20), {
      parentKey: "missing-parent",
      actualParent: rect(0, 0, 200, 200),
      expectedParent: rect(0, 0, 200, 200),
    }),
  ]);
  assert.equal(result.get("orphan"), "unclassified");
});

test("an independent parent frame can expose a nested candidate", () => {
  const parentExpected = rect(100, 0, 13, 13);
  const parentActual = rect(89, 0, 24, 13);
  const childExpected = rect(103.25, 4.875, 6.5, 3.25);
  const childActual = rect(97.75, 4.875, 6.5, 3.25);
  const result = classifications([
    entry("parent", parentActual, parentExpected),
    entry("child", childActual, childExpected, {
      parentKey: "parent",
      actualParent: parentActual,
      expectedParent: parentExpected,
      independentParentFrame: true,
    }),
  ]);
  assert.equal(result.get("parent"), "root-cause");
  assert.equal(result.get("child"), "root-cause");
});

test("an unverified (layout-read-unknown) screen has no compared geometry, not even lucky within-4px rows", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-layout-unverified-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const boxesPath = join(stage, "boxes.json");
    const outPath = join(stage, "geometry.json");
    const text = (value: string) => [{ kind: "text", parts: [{ kind: "literal", value }] }];
    const model = (diagnostics: unknown[]) => ({
      diagnostics,
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            id: "body",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                id: "cell",
                tag: "div",
                style: [],
                props: {},
                children: text("long text"),
              },
              {
                kind: "element",
                id: "line",
                tag: "p",
                style: [],
                props: {},
                children: text("line"),
              },
            ],
          },
        },
      ],
    });
    const chrome = {
      viewport: { width: 400, height: 300 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          rect: { x: 0, y: 0, width: 400, height: 300 },
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: { own: "long text", inner: "long text" },
          rect: { x: 0, y: 0, width: 100, height: 20 },
        },
        {
          index: 3,
          tag: "p",
          xpath: "/html[1]/body[1]/p[1]",
          rendered: true,
          text: { own: "line", inner: "line" },
          rect: { x: 0, y: 20, width: 100, height: 20 },
        },
      ],
    };
    // Every box happens to match Chrome exactly; an unverified screen must still compare none.
    const boxes = [
      { id: "body", x: 0, y: 0, width: 400, height: 300 },
      { id: "cell", x: 0, y: 0, width: 100, height: 20 },
      { id: "line", x: 0, y: 20, width: 100, height: 20 },
    ];
    writeFileSync(chromePath, JSON.stringify(chrome));
    writeFileSync(boxesPath, JSON.stringify(boxes));
    const script = resolve(import.meta.dirname, "compare-geometry.mts");
    const geometry = (diagnostics: unknown[]) => {
      writeFileSync(modelPath, JSON.stringify(model(diagnostics)));
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--boxes",
          boxesPath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };
    const verified = geometry([]);
    assert.equal(verified.verification, undefined);
    assert.ok(verified.summary.compared >= 2, JSON.stringify(verified.rows));
    assert.equal(verified.summary.within4px.all.count, verified.summary.compared);
    assert.equal(verified.summary.unverifiedLayoutReadUnknown, 0);

    const report = geometry([{ code: "layout-read-unknown", message: "scrollWidth x1" }]);
    assert.deepEqual(report.verification, { status: "unverified", reason: "layout-read-unknown" });
    assert.equal(report.summary.compared, 0, JSON.stringify(report.rows));
    assert.equal(report.summary.within4px.all.count, 0);
    assert.equal(report.summary.background.compared, 0);
    assert.equal(report.summary.unverifiedLayoutReadUnknown, report.rows.length);
    assert.ok(report.rows.length >= 2);
    for (const row of report.rows) {
      assert.equal(row.unverified, "layout read unknown", JSON.stringify(row));
      assert.equal(row.renderer, undefined, JSON.stringify(row));
    }

    const neverSettled = geometry([
      { code: "never-settled-time-dependent", message: "1 timer still pending at the drain bound" },
    ]);
    assert.deepEqual(neverSettled.verification, {
      status: "unverified",
      reason: "never-settled-time-dependent",
    });
    assert.equal(neverSettled.summary.compared, 0, JSON.stringify(neverSettled.rows));
    assert.equal(neverSettled.summary.within4px.all.count, 0);
    assert.equal(
      neverSettled.summary.unverifiedNeverSettledTimeDependent,
      neverSettled.rows.length,
    );
    assert.equal(neverSettled.summary.unverifiedLayoutReadUnknown, 0);
    for (const row of neverSettled.rows) {
      assert.equal(row.unverified, "never-settled time-dependent", JSON.stringify(row));
      assert.equal(row.renderer, undefined, JSON.stringify(row));
    }

    const animated = geometry([
      { code: "script-animation-unverified", message: "unplayed keyframes" },
    ]);
    assert.deepEqual(animated.verification, {
      status: "unverified",
      reason: "script-animation-unverified",
    });
    assert.equal(animated.summary.compared, 0);
    assert.equal(animated.summary.unverifiedScriptAnimation, report.rows.length);

    const random = geometry([{ code: "random-values-unseeded", message: "RSA-PSS generateKey" }]);
    assert.deepEqual(random.verification, {
      status: "unverified",
      reason: "random-values-unseeded",
    });
    assert.equal(random.summary.compared, 0);
    assert.equal(random.summary.unverifiedRandomValues, report.rows.length);

    for (const [code, count] of [
      ["timer-drain-incomplete", "unverifiedTimerDrainIncomplete"],
      ["shadow-root-unresolved", "unverifiedShadowRoot"],
      ["runtime-only-document-elements", "unverifiedRuntimeOnlyElements"],
      ["dialog-presentation-unverified", "unverifiedDialogPresentation"],
    ]) {
      const excluded = geometry([{ code, message: "not a fact" }]);
      assert.deepEqual(excluded.verification, { status: "unverified", reason: code });
      assert.equal(excluded.summary.compared, 0, code);
      assert.equal(excluded.summary[count], report.rows.length, code);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("only the explicit font-evidence marker excludes a geometry row", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-font-evidence-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const boxesPath = join(stage, "boxes.json");
    const outPath = join(stage, "geometry.json");
    writeFileSync(
      modelPath,
      JSON.stringify({
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "other",
                  tag: "div",
                  style: [],
                  props: {},
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "other" }] }],
                },
                {
                  kind: "element",
                  id: "proof",
                  tag: "p",
                  style: [],
                  props: {},
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "proof" }] }],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 400, height: 300 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            rect: { x: 0, y: 0, width: 400, height: 300 },
          },
          {
            index: 2,
            tag: "div",
            xpath: "/html[1]/body[1]/div[1]",
            rendered: true,
            text: { own: "other", inner: "other" },
            rect: { x: 0, y: 0, width: 100, height: 20 },
          },
          {
            index: 3,
            tag: "p",
            xpath: "/html[1]/body[1]/p[1]",
            rendered: true,
            text: { own: "proof", inner: "proof" },
            rect: { x: 0, y: 20, width: 100, height: 20 },
          },
        ],
      }),
    );
    writeFileSync(
      boxesPath,
      JSON.stringify([
        { id: "body", x: 0, y: 0, width: 400, height: 300 },
        { id: "other", x: 0, y: 0, width: 100, height: 20, unresolved: "fontFamily" },
        {
          id: "proof",
          x: 0,
          y: 20,
          width: 100,
          height: 20,
          unresolved: "fontFamily",
          fontEvidence: "unknown",
        },
      ]),
    );
    const result = spawnSync(
      process.execPath,
      [
        resolve(import.meta.dirname, "compare-geometry.mts"),
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--boxes",
        boxesPath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const other = report.rows.find((row: Record<string, unknown>) => row.nodeId === "other");
    const proof = report.rows.find((row: Record<string, unknown>) => row.nodeId === "proof");
    assert.equal(other.unverified, undefined, JSON.stringify(other));
    assert.equal(proof.fontEvidence, "unknown", JSON.stringify(proof));
    assert.equal(report.summary.unverifiedFontEvidence, 1);
    assert.equal(report.summary.compared, 2, JSON.stringify(report.rows));
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("renderer placeholders are background-not-comparable, never mismatches", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-placeholder-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const boxesPath = join(stage, "boxes.json");
    const outPath = join(stage, "geometry.json");
    writeFileSync(
      modelPath,
      JSON.stringify({
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "canvas-node",
                  tag: "canvas",
                  style: [],
                  props: {},
                  children: [],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 400, height: 300 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            rect: { x: 0, y: 0, width: 400, height: 300 },
            computed: { backgroundColor: "rgba(0, 0, 0, 0)", backgroundImage: "none" },
          },
          {
            index: 2,
            tag: "canvas",
            xpath: "/html[1]/body[1]/canvas[1]",
            rendered: true,
            text: {},
            rect: { x: 0, y: 0, width: 300, height: 150 },
            computed: { backgroundColor: "rgba(0, 0, 0, 0)", backgroundImage: "none" },
          },
        ],
      }),
    );
    writeFileSync(
      boxesPath,
      JSON.stringify([
        {
          id: "body",
          x: 0,
          y: 0,
          width: 400,
          height: 300,
          background: { color: "rgba(0, 0, 0, 0)", image: "none" },
        },
        {
          id: "canvas-node",
          x: 0,
          y: 0,
          width: 300,
          height: 150,
          rendererPlaceholder: true,
          rendererPlaceholderReason: "unrenderable (canvas drawing not rasterized)",
          background: {
            color: "rgb(245, 245, 245)",
            image: "repeating-linear-gradient(135deg, red 0px, blue 6px)",
          },
        },
      ]),
    );
    const result = spawnSync(
      process.execPath,
      [
        resolve(import.meta.dirname, "compare-geometry.mts"),
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--boxes",
        boxesPath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /backgrounds not comparable 1/);
    assert.match(result.stdout, /does not record its emulated color scheme/);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.colorScheme.scheme, "light");
    assert.equal(report.colorScheme.source, "reference-capture-default");
    assert.equal(report.summary.background.compared, 1);
    assert.equal(report.summary.background.matching, 1);
    assert.equal(report.summary.background.mismatched, 0);
    assert.equal(report.summary.background.notComparable, 1);
    const canvas = report.rows.find((row: Record<string, unknown>) => row.nodeId === "canvas-node");
    assert.equal(canvas.background.comparable, false);
    assert.equal(canvas.background.reason, "unrenderable (canvas drawing not rasterized)");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("unresolved position geometry excludes the box and its descendants from page measurement", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-position-unresolved-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const boxesPath = join(stage, "boxes.json");
    const outPath = join(stage, "geometry.json");
    const text = (value: string) => [{ kind: "text", parts: [{ kind: "literal", value }] }];
    writeFileSync(
      modelPath,
      JSON.stringify({
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "uncertain-parent",
                  tag: "section",
                  style: [],
                  props: {},
                  children: [
                    {
                      kind: "element",
                      id: "uncertain-child",
                      tag: "div",
                      style: [],
                      props: {},
                      children: [
                        {
                          kind: "element",
                          id: "uncertain-grandchild",
                          tag: "p",
                          style: [],
                          props: {},
                          children: text("grandchild"),
                        },
                      ],
                    },
                  ],
                },
                {
                  kind: "element",
                  id: "independent",
                  tag: "aside",
                  style: [],
                  props: {},
                  children: text("independent"),
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 400, height: 300 },
        scroll: { x: 0, y: 500 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            rect: { x: 0, y: -500, width: 400, height: 900 },
          },
          {
            index: 2,
            tag: "section",
            xpath: "/html[1]/body[1]/section[1]",
            rendered: true,
            text: { inner: "grandchild" },
            rect: { x: 0, y: 0, width: 300, height: 100 },
          },
          {
            index: 3,
            tag: "div",
            xpath: "/html[1]/body[1]/section[1]/div[1]",
            rendered: true,
            text: { inner: "grandchild" },
            rect: { x: 10, y: 10, width: 200, height: 50 },
          },
          {
            index: 4,
            tag: "p",
            xpath: "/html[1]/body[1]/section[1]/div[1]/p[1]",
            rendered: true,
            text: { own: "grandchild", inner: "grandchild" },
            rect: { x: 10, y: 10, width: 100, height: 20 },
          },
          {
            index: 5,
            tag: "aside",
            xpath: "/html[1]/body[1]/aside[1]",
            rendered: true,
            text: { own: "independent", inner: "independent" },
            rect: { x: 0, y: 100, width: 100, height: 20 },
          },
        ],
      }),
    );
    writeFileSync(
      boxesPath,
      JSON.stringify([
        { id: "body", x: 0, y: -500, width: 400, height: 900 },
        {
          id: "uncertain-parent",
          x: 0,
          y: -140,
          width: 300,
          height: 100,
          positioning: {
            status: "unverified",
            reason:
              "box position is unknown because position is unresolved (fixture); normal-flow layout is only an unverified approximation",
            approximation: "normal-flow",
            properties: ["position"],
          },
        },
        { id: "uncertain-child", x: 10, y: -130, width: 200, height: 50 },
        { id: "uncertain-grandchild", x: 10, y: -130, width: 100, height: 20 },
        { id: "independent", x: 0, y: 100, width: 100, height: 20 },
      ]),
    );
    const result = spawnSync(
      process.execPath,
      [
        resolve(import.meta.dirname, "compare-geometry.mts"),
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--boxes",
        boxesPath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /unverified \(unresolved position\) 3/);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.summary.compared, 2, JSON.stringify(report.rows));
    assert.equal(report.summary.unverifiedPosition, 3);
    assert.equal(report.summary.unverifiedPositionRoots, 1);
    assert.equal(report.summary.unverifiedPositionDescendants, 2);
    assert.equal(report.positioningExclusions.length, 3);
    assert.deepEqual(Object.keys(report.positioningSources), ["uncertain-parent"]);
    assert.equal(report.positioningSources["uncertain-parent"].parentSourceNodeId, null);
    assert.deepEqual(positioningChains(report), {
      "uncertain-parent": ["uncertain-parent"],
      "uncertain-child": ["uncertain-parent"],
      "uncertain-grandchild": ["uncertain-parent"],
    });
    const parent = report.rows.find(
      (row: Record<string, unknown>) => row.nodeId === "uncertain-parent",
    );
    const child = report.rows.find(
      (row: Record<string, unknown>) => row.nodeId === "uncertain-child",
    );
    const grandchild = report.rows.find(
      (row: Record<string, unknown>) => row.nodeId === "uncertain-grandchild",
    );
    const independent = report.rows.find(
      (row: Record<string, unknown>) => row.nodeId === "independent",
    );
    for (const row of [parent, child, grandchild]) {
      assert.equal(row.unverified, "unresolved position geometry", JSON.stringify(row));
      assert.equal(row.renderer, undefined, JSON.stringify(row));
      assert.match(row.positionUncertainty.reason, /position is unresolved/);
      assert.equal(row.positionUncertainty.approximation, "normal-flow");
      assert.equal(row.positionUncertainty.sourceNodeId, "uncertain-parent");
    }
    assert.equal(parent.positionUncertainty.inherited, false);
    assert.equal(child.positionUncertainty.inherited, true);
    assert.equal(grandchild.positionUncertainty.inherited, true);
    assert.deepEqual(parent.positionUncertainty.properties, ["position"]);
    assert.deepEqual(parent.approximateRenderer, { x: 0, y: -140, width: 300, height: 100 });
    assert.equal(independent.unverified, undefined, JSON.stringify(independent));
    assert.ok(independent.renderer, JSON.stringify(independent));
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("position-uncertain descendants are compared relative to their nearest uncertain root", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-relative-nested-"));
  try {
    const model = {
      components: [
        {
          id: "test#Root",
          root: element("html", "html", [
            element("body", "body", [
              element("outer-root", "section", [
                element("outer-child", "div", [
                  element("nested-root", "span", [
                    element("nested-child", "p", [
                      element("nested-grandchild", "em", textChildren("grandchild")),
                    ]),
                  ]),
                ]),
              ]),
              element("independent", "aside", textChildren("independent")),
            ]),
          ]),
        },
      ],
    };
    const chromeElement = (
      index: number,
      tag: string,
      xpath: string,
      rectValue: Record<string, number>,
      text: Record<string, string> = {},
    ) => ({ index, tag, xpath, rendered: true, text, rect: rectValue });
    const chrome = {
      viewport: { width: 400, height: 500 },
      elements: [
        chromeElement(0, "html", "/html[1]", { x: 0, y: 0, width: 400, height: 500 }),
        chromeElement(1, "body", "/html[1]/body[1]", { x: 0, y: 0, width: 400, height: 500 }),
        chromeElement(2, "section", "/html[1]/body[1]/section[1]", {
          x: 10,
          y: 20,
          width: 300,
          height: 300,
        }),
        chromeElement(3, "div", "/html[1]/body[1]/section[1]/div[1]", {
          x: 20,
          y: 30,
          width: 200,
          height: 200,
        }),
        chromeElement(4, "span", "/html[1]/body[1]/section[1]/div[1]/span[1]", {
          x: 30,
          y: 50,
          width: 100,
          height: 100,
        }),
        chromeElement(5, "p", "/html[1]/body[1]/section[1]/div[1]/span[1]/p[1]", {
          x: 40,
          y: 65,
          width: 50,
          height: 50,
        }),
        chromeElement(
          6,
          "em",
          "/html[1]/body[1]/section[1]/div[1]/span[1]/p[1]/em[1]",
          {
            x: 45,
            y: 75,
            width: 20,
            height: 10,
          },
          { own: "grandchild", inner: "grandchild" },
        ),
        chromeElement(
          7,
          "aside",
          "/html[1]/body[1]/aside[1]",
          {
            x: 10,
            y: 330,
            width: 100,
            height: 20,
          },
          { own: "independent", inner: "independent" },
        ),
      ],
    };
    const uncertainty = (properties: string[], detail: string) => ({
      status: "unverified",
      reason: `box position is unknown because ${detail}; normal-flow layout is only an unverified approximation`,
      approximation: "normal-flow",
      properties,
    });
    const boxes = [
      { id: "html", x: 0, y: 0, width: 400, height: 500 },
      { id: "body", x: 0, y: 0, width: 400, height: 500 },
      {
        id: "outer-root",
        x: 17,
        y: 31,
        width: 300,
        height: 300,
        positioning: uncertainty(["position"], "position is unresolved (outer fixture)"),
      },
      { id: "outer-child", x: 29, y: 47, width: 200, height: 200 },
      {
        id: "nested-root",
        x: 42,
        y: 69,
        width: 100,
        height: 100,
        positioning: uncertainty(["top"], "inset top is unresolved (nested fixture)"),
      },
      { id: "nested-child", x: 53, y: 86, width: 50, height: 50 },
      { id: "nested-grandchild", x: 57, y: 94, width: 20, height: 10 },
      { id: "independent", x: 10, y: 330, width: 100, height: 20 },
    ];
    const result = runGeometryCase(stage, model, chrome, boxes);
    assert.equal(result.status, 0, result.stderr);
    const report = result.report;
    assert.equal(report.summary.compared, 2, JSON.stringify(report.rows));
    assert.equal(report.summary.within4px.all.count, 2);
    assert.equal(report.summary.relative.compared, 3);
    assert.equal(report.summary.relative.within4px.all.count, 2);
    assert.equal(report.relativeRows.length, 3);
    assert.deepEqual(report.positioningSources, {
      "outer-root": {
        reason: boxes[2].positioning?.reason,
        approximation: "normal-flow",
        properties: ["position"],
        parentSourceNodeId: null,
      },
      "nested-root": {
        reason: boxes[4].positioning?.reason,
        approximation: "normal-flow",
        properties: ["top"],
        parentSourceNodeId: "outer-root",
      },
    });
    const byId = new Map<string, Record<string, any>>(
      report.relativeRows.map((row: Record<string, any>) => [row.nodeId, row]),
    );
    const outerChild = byId.get("outer-child");
    assert.equal(outerChild?.rootNodeId, "outer-root", JSON.stringify(outerChild));
    assert.match(String(outerChild?.rootReason), /outer fixture/);
    assert.deepEqual(outerChild?.renderer, { x: 12, y: 16, width: 200, height: 200 });
    assert.deepEqual(outerChild?.oracle, { x: 10, y: 10, width: 200, height: 200 });
    assert.equal(outerChild?.within4px, false);
    assert.equal(outerChild?.maxAbsDelta, 6);
    const nestedChild = byId.get("nested-child");
    assert.equal(nestedChild?.rootNodeId, "nested-root", JSON.stringify(nestedChild));
    assert.match(String(nestedChild?.rootReason), /nested fixture/);
    assert.deepEqual(nestedChild?.renderer, { x: 11, y: 17, width: 50, height: 50 });
    assert.deepEqual(nestedChild?.oracle, { x: 10, y: 15, width: 50, height: 50 });
    assert.equal(nestedChild?.within4px, true);
    const nestedGrandchild = byId.get("nested-grandchild");
    assert.equal(nestedGrandchild?.rootNodeId, "nested-root", JSON.stringify(nestedGrandchild));
    assert.equal(nestedGrandchild?.within4px, true);
    for (const id of ["outer-root", "nested-root"]) {
      assert.equal(byId.has(id), false, `${id} is itself position-uncertain`);
    }

    // Two uncertain siblings share an outer source, even when it has no alignment row.
    const branched = boxes.map((box) =>
      box.id === "html" || box.id === "independent"
        ? { ...box, positioning: uncertainty(["position"], box.id) }
        : box,
    );
    const before = runGeometryCase(stage, model, chrome, branched);
    assert.equal(before.status, 0, before.stderr);
    assert.deepEqual(positioningChains(before.report), {
      body: ["html"],
      "outer-root": ["outer-root", "html"],
      "outer-child": ["outer-root", "html"],
      "nested-root": ["nested-root", "outer-root", "html"],
      "nested-child": ["nested-root", "outer-root", "html"],
      "nested-grandchild": ["nested-root", "outer-root", "html"],
      independent: ["independent", "html"],
    });

    // Removing the nearest evidence alone leaves all three affected rows excluded.
    const after = runGeometryCase(
      stage,
      model,
      chrome,
      branched.map((box) => (box.id === "nested-root" ? { ...box, positioning: undefined } : box)),
    );
    assert.equal(after.status, 0, after.stderr);
    assert.equal(after.report.summary.unverifiedPosition, before.report.summary.unverifiedPosition);
    assert.equal(after.report.summary.compared, 0);
    const remaining = positioningChains(after.report);
    for (const id of ["nested-root", "nested-child", "nested-grandchild"]) {
      assert.deepEqual(remaining[id], ["outer-root", "html"]);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("an unpaired position-uncertain root keeps its subtree excluded with that reason", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-geometry-relative-unpaired-"));
  try {
    const model = {
      components: [
        {
          id: "test#Root",
          root: element("html", "html", [
            element("body", "body", [element("child", "section", textChildren("child text"))]),
          ]),
        },
      ],
    };
    const bodyAndChild = [
      {
        index: 1,
        tag: "body",
        xpath: "/html[1]/body[1]",
        rendered: true,
        text: { inner: "child text" },
        rect: { x: 0, y: 0, width: 400, height: 300 },
      },
      {
        index: 2,
        tag: "section",
        xpath: "/html[1]/body[1]/section[1]",
        rendered: true,
        text: { own: "child text", inner: "child text" },
        rect: { x: 20, y: 30, width: 100, height: 50 },
      },
    ];
    const boxes = [
      {
        id: "html",
        x: 100,
        y: 100,
        width: 400,
        height: 300,
        positioning: {
          status: "unverified",
          reason:
            "box position is unknown because position is unresolved (html fixture); normal-flow layout is only an unverified approximation",
          approximation: "normal-flow",
          properties: ["position"],
        },
      },
      { id: "body", x: 100, y: 100, width: 400, height: 300 },
      { id: "child", x: 120, y: 130, width: 100, height: 50 },
    ];
    const unpaired = runGeometryCase(
      stage,
      model,
      { viewport: { width: 400, height: 300 }, elements: bodyAndChild },
      boxes,
    );
    assert.equal(unpaired.status, 0, unpaired.stderr);
    assert.equal(unpaired.report.summary.relative.compared, 0);
    assert.equal(unpaired.report.relativeRows.length, 0);
    assert.equal(unpaired.report.positioningSources.html.parentSourceNodeId, null);
    assert.equal(unpaired.report.positioningSources.html.reason, boxes[0].positioning?.reason);
    assert.equal(unpaired.report.relativeExclusions.length, 2);
    for (const row of unpaired.report.relativeExclusions) {
      assert.equal(row.rootNodeId, "html", JSON.stringify(row));
      assert.match(String(row.excluded), /no paired Chrome box/);
    }
    const child = unpaired.report.rows.find((row: Record<string, any>) => row.nodeId === "child");
    assert.equal(child.unverified, "unresolved position geometry", JSON.stringify(child));
    assert.match(
      String(child.positionUncertainty.relativeExclusion),
      /no paired Chrome box/,
      JSON.stringify(child),
    );

    const pairedStage = join(stage, "paired");
    mkdirSync(pairedStage);
    const paired = runGeometryCase(
      pairedStage,
      model,
      {
        viewport: { width: 400, height: 300 },
        elements: [
          {
            index: 0,
            tag: "html",
            xpath: "/html[1]",
            rendered: true,
            text: { inner: "child text" },
            rect: { x: 0, y: 0, width: 400, height: 300 },
          },
          ...bodyAndChild,
        ],
      },
      boxes,
    );
    assert.equal(paired.status, 0, paired.stderr);
    assert.equal(paired.report.summary.relative.compared, 2);
    assert.equal(paired.report.summary.relative.within4px.all.count, 2);
    assert.equal(paired.report.relativeRows.length, 2);
    const pairedChild = paired.report.relativeRows.find(
      (row: Record<string, any>) => row.nodeId === "child",
    );
    assert.equal(pairedChild.rootNodeId, "html", JSON.stringify(pairedChild));
    assert.deepEqual(pairedChild.renderer, { x: 20, y: 30, width: 100, height: 50 });
    assert.deepEqual(pairedChild.oracle, { x: 20, y: 30, width: 100, height: 50 });
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});
