import assert from "node:assert/strict";
import { createHash } from "node:crypto";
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
