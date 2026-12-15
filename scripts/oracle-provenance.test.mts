import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { comparisonProvenance } from "./oracle-provenance.mts";

const component = "test#Root";
const build = createHash("sha256").update("<body>fixture</body>").digest("hex");
const options = {
  "model-build-sha256": build,
  "chrome-build-sha256": build,
  "model-width": "390",
  "model-height": "844",
};
const screen = { id: "screen", component, route: "/items" };
const executedDocument = {
  url: "https://model.invalid/items",
  time: {
    selection: {
      kind: "settle",
      id: "settle",
      timeMs: 500,
      afterSettleMs: 0,
      provenance: "time:settle",
    },
  },
};
const model = { screens: [screen], executedDocument };
const chrome = {
  url: "https://reference.invalid/items",
  viewport: { width: 390, height: 844 },
  settle: { settled: true },
};

test("compare independent evidence and retain every conflict alongside missing fields", () => {
  const initial = {
    screens: [screen],
    documentStyle: { styleEvidence: [{ screen: screen.id, observed: ["unproven-script"] }] },
  };
  const result = comparisonProvenance(initial, component, chrome, options);
  assert.equal(result.status, "inconsistent");
  assert.equal(result.exploratory, true);
  assert.deepEqual(result.conflicts, ["phase"]);
  assert.equal(result.model.phase, "initial");
  assert.equal(result.chrome.phase, "settled");

  const redirected = comparisonProvenance(
    model,
    component,
    {
      ...chrome,
      url: "https://reference.invalid/login",
      viewport: { width: 1440 },
    },
    options,
  );
  assert.deepEqual(redirected.conflicts, ["route", "width"]);
  assert.deepEqual(redirected.missing, ["chrome.height"]);
  assert.equal(redirected.status, "inconsistent");
  const render = comparisonProvenance(model, component, chrome, options, {
    width: 390,
    height: 920,
  });
  assert.deepEqual(render.conflicts, ["render.height"]);
  const fragment = comparisonProvenance(
    model,
    component,
    {
      ...chrome,
      url: chrome.url + "#private-value",
    },
    options,
  );
  assert.deepEqual(fragment.conflicts, ["route"]);
  assert.ok(!JSON.stringify(fragment).includes("private-value"));
});

test("ambiguous routes, malformed evidence and combined executions cannot certify a match", () => {
  const incomplete = comparisonProvenance(
    {
      screens: [screen, { ...screen, route: "/other" }],
      files: [{ path: "same.html", sha256: build }],
    },
    component,
    { ...chrome, url: "same.html", settle: { settled: false } },
    { ...options, "model-build-sha256": "same.html", "model-width": "0" },
  );
  assert.equal(incomplete.status, "insufficient");
  assert.deepEqual(incomplete.missing, [
    "model.buildSha256",
    "model.route",
    "chrome.route",
    "model.width",
    "model.phase",
  ]);
  assert.equal(incomplete.chrome.phase, "unsettled");
  const combined = comparisonProvenance(
    {
      ...model,
      executedDocument: { ...executedDocument, time: {} },
      diagnostics: [{ code: "browserless-execution" }],
    },
    component,
    chrome,
    options,
  );
  assert.deepEqual(combined.missing, ["model.phase"]);
  const failed = comparisonProvenance(
    model,
    component,
    { ...chrome, settle: { settled: false } },
    options,
  );
  assert.deepEqual(failed.conflicts, ["phase"]);
});

test("unsettled, post-settle and HTML document evidence stay distinct", () => {
  const failed = comparisonProvenance(
    { ...model, diagnostics: [{ code: "never-settled-time-dependent" }] },
    component,
    { ...chrome, settle: { settled: false } },
    options,
  );
  assert.equal(failed.status, "insufficient");
  assert.equal(failed.exploratory, true);
  const later = comparisonProvenance(
    {
      executedDocument: {
        ...executedDocument,
        time: {
          selection: {
            kind: "time",
            timeMs: 600,
            afterSettleMs: 100,
            provenance: "time:t600",
          },
        },
      },
    },
    component,
    chrome,
    options,
  );
  assert.equal(later.model.phase, "post-settle");
  assert.deepEqual(later.conflicts, ["phase"]);
  const html = comparisonProvenance(
    {
      screens: [screen],
      files: [{ path: "document", language: "html" }],
      components: [{ id: component, root: { tag: "html", location: { file: "document" } } }],
    },
    component,
    chrome,
    options,
  );
  assert.equal(html.model.phase, "initial");
  assert.deepEqual(html.conflicts, ["phase"]);
});

test("both CLIs retain the full scored report across matching, conflicting and legacy inputs", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-provenance-"));
  try {
    const rect = { x: 0, y: 0, width: 390, height: 100 };
    const root = {
      id: "body",
      kind: "element",
      tag: "body",
      props: {},
      children: [],
      style: [{ property: "borderRadius", value: { kind: "length", unit: "px", value: 4 } }],
    };
    writeFileSync(
      join(stage, "model.json"),
      JSON.stringify({ ...model, components: [{ id: component, root }] }),
    );
    writeFileSync(
      join(stage, "chrome.json"),
      JSON.stringify({
        ...chrome,
        elements: [
          {
            index: 0,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            rect,
            computed: { borderRadius: "9px" },
          },
        ],
      }),
    );
    writeFileSync(join(stage, "boxes.json"), JSON.stringify([{ ...rect, id: "body", x: 10 }]));
    for (const geometry of [false, true]) {
      const script = geometry ? "compare-geometry.mts" : "audit-chrome-oracle.mts";
      function replay(args: Record<string, string>) {
        const result = spawnSync(
          process.execPath,
          [
            join(import.meta.dirname, script),
            "--model",
            "model.json",
            "--component",
            component,
            "--chrome",
            "chrome.json",
            "--out",
            "report.json",
            ...(geometry ? ["--boxes", "boxes.json"] : ["--fail-on-wrong"]),
            ...Object.entries(args).flatMap(([key, value]) => ["--" + key, value]),
          ],
          { cwd: stage, encoding: "utf8" },
        );
        assert.equal(result.status, geometry ? 0 : 1, result.stderr + result.stdout);
        const { provenance, ...report } = JSON.parse(
          readFileSync(join(stage, "report.json"), "utf8"),
        );
        assert.equal(result.stdout.includes("exploratory"), provenance.exploratory);
        return { provenance, report };
      }
      const matched = replay(options);
      assert.equal(matched.provenance.status, "matched");
      assert.equal(matched.provenance.exploratory, false);
      if (geometry) {
        assert.equal(matched.report.summary.compared, 1);
        assert.equal(matched.report.summary.within4px.all.share, 0);
      } else assert.equal(matched.report.counts.wrong, 1);
      if (geometry) {
        const resized = replay({ ...options, width: "1440" });
        assert.deepEqual(resized.provenance.conflicts, ["render.width"]);
        assert.deepEqual(resized.report.rows, matched.report.rows);
      }
      const different = replay({
        ...options,
        "chrome-build-sha256": createHash("sha256").update("<body>changed</body>").digest("hex"),
      });
      assert.deepEqual(different.provenance.conflicts, ["buildSha256"]);
      assert.equal(different.provenance.exploratory, true);
      const legacy = replay({});
      assert.equal(legacy.provenance.status, "insufficient");
      assert.equal(legacy.provenance.exploratory, true);
      assert.deepEqual(legacy.provenance.missing, [
        "model.buildSha256",
        "chrome.buildSha256",
        "model.width",
        "model.height",
      ]);
      assert.deepEqual(different.report, matched.report);
      assert.deepEqual(legacy.report, matched.report);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("record reference animation timing without copying names or changing scores", () => {
  const metrics = {
    mode: "finish-finite-hold-infinite-at-zero",
    finishedTransitions: 1,
    finishedAnimations: 2,
    heldAtStart: 3,
    failed: 0,
    running: 0,
  };
  const read = (styleAnimations: unknown) =>
    comparisonProvenance(
      model,
      component,
      {
        ...chrome,
        settle: { ...chrome.settle, styleAnimations },
      },
      options,
    );
  const legacy = comparisonProvenance(model, component, chrome, options);
  assert.deepEqual(read({ ...metrics, unresolved: [{ animationName: "private" }] }), {
    ...legacy,
    chrome: { ...legacy.chrome, styleAnimations: metrics },
  });
  for (const bad of [
    null,
    {},
    { ...metrics, mode: "other" },
    { ...metrics, running: -1 },
    { ...metrics, failed: 0.5 },
  ])
    assert.deepEqual(read(bad), legacy);
  assert.equal(read({ ...metrics, failed: 1 }).chrome.styleAnimations?.failed, 1);
});
