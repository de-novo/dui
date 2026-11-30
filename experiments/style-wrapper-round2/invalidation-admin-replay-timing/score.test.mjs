import assert from "node:assert/strict";
import test from "node:test";
import {
  canonicalText,
  changedCardSet,
  compareIdSets,
  historicalDiagnosticsMatch,
  median,
  nearestRankP95,
  requireOptIn,
  sampleStatus,
  scoreDocuments,
  verifierPasses,
  HISTORICAL_BASE,
  HISTORICAL_FRESH,
  REPLAY_BINARY_SHA256,
} from "./score.mjs";

test("opt-in is an explicit argv flag", () => {
  assert.equal(requireOptIn(["node", "probe.mjs"]), false);
  assert.equal(requireOptIn(["node", "probe.mjs", "--opt-in"]), true);
});

test("canonical text keeps diagnostics and drops empty values", () => {
  const withDiagnostics = canonicalText({ diagnostics: [{ code: "unresolved-import", message: "./data/convo.json" }], extra: [], note: null });
  const without = canonicalText({ note: null, extra: [] });
  assert.notEqual(withDiagnostics, without);
  assert.match(withDiagnostics, /convo\.json/);
});

test("nearest-rank p95 and median", () => {
  assert.equal(nearestRankP95([]), null);
  assert.equal(nearestRankP95([4]), 4);
  assert.equal(nearestRankP95([9, 1, 8, 2, 7, 3, 6, 4, 5]), 9);
  assert.equal(nearestRankP95([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]), 10);
  assert.equal(median([1, 2, 3]), 2);
  assert.equal(median([1, 2]), 1.5);
  assert.equal(median([]), null);
});

function sample(index, overrides = {}) {
  return {
    index,
    visible: true,
    totalMs: 40 + index,
    modelAgrees: true,
    diagnosticsIncluded: true,
    freshDiagnosticCount: 20,
    watcherDiagnosticCount: 20,
    historicalDiagnosticsMatch: true,
    screenChanged: true,
    baseRestoredBeforeWrite: true,
    restoreGate: { confirmed: true, model: true, heading: true },
    changedCardIds: ["route:/403"],
    ...overrides,
  };
}

test("a warm sample needs the previous restore, and misses stay out of the percentile", () => {
  const previous = sample(1, { restoreGate: { confirmed: false, model: true, heading: false } });
  const warm = sample(2);
  assert.equal(sampleStatus(warm, previous).verified, false);
  assert.equal(sampleStatus(warm, previous).unverified, true);
  assert.equal(sampleStatus(sample(2), sample(1)).verified, true);
  assert.equal(sampleStatus(sample(1, { visible: false, totalMs: null }), null).missed, true);
  assert.equal(sampleStatus(sample(1, { visible: false, totalMs: null }), null).unverified, false);
  const hidden = sample(1, { modelAgrees: false, totalMs: 10 });
  assert.equal(sampleStatus(hidden, null).verified, false);
  assert.equal(sampleStatus(hidden, null).within66, false);
  assert.equal(sampleStatus(hidden, null).unverified, true);
});

test("changed cards join by instance id", () => {
  const before = [
    { id: "route:/403", markupHash: "a", headingText: "Access Forbidden", headingColor: "rgb(0, 0, 0)" },
    { id: "route:/401", markupHash: "b", headingText: "401", headingColor: "rgb(0, 0, 0)" },
  ];
  const after = [
    { id: "route:/401", markupHash: "b", headingText: "401", headingColor: "rgb(0, 0, 0)" },
    { id: "route:/403", markupHash: "c", headingText: "Trace 1440 01", headingColor: "rgb(0, 0, 0)" },
  ];
  assert.deepEqual(changedCardSet(before, after), { instanceAvailable: true, ids: ["route:/403"] });
  assert.equal(changedCardSet([{ id: "" }], [{ id: "route:/403" }]).instanceAvailable, false);
  assert.equal(changedCardSet([{ id: "route:/403" }, { id: "route:/403" }], [{ id: "route:/403" }]).instanceAvailable, false);
});

test("renderer returns compare only when both arms recorded them", () => {
  const full = {
    binarySha256: REPLAY_BINARY_SHA256,
    binaryAgrees: true,
    rows: [{
      width: 1440,
      height: 920,
      samples: [sample(1, { changedCardIds: ["route:/403"], rendererReturnIds: ["route:/403"] }), sample(2, { totalMs: null, visible: false })],
    }],
  };
  const route = {
    binarySha256: REPLAY_BINARY_SHA256,
    binaryAgrees: true,
    rows: [{
      width: 1440,
      height: 920,
      samples: [
        sample(1, { changedCardIds: ["route:/403", "route:/401"], renders: ["ForbiddenError"], uniqueRenders: ["ForbiddenError"] }),
        sample(2, { totalMs: 50 }),
      ],
    }],
  };
  const report = scoreDocuments({ full, route });
  assert.equal(report.speedClaim, null);
  assert.equal(report.crossBuildSpeedup, null);
  assert.equal(report.memoPushesUsed, false);
  assert.equal(report.lanes.full.groups[0].first.verified, true);
  assert.equal(report.lanes.full.groups[0].warm.count, 0);
  assert.equal(report.lanes.full.groups[0].missed, 1);
  assert.equal(report.lanes.route.groups[0].warm.count, 1);
  assert.equal(report.lanes.route.groups[0].warm.medianMs, 50);
  assert.equal(report.pairs[0].changedCards.equal, false);
  assert.deepEqual(report.pairs[0].changedCards.onlyOther, ["route:/401"]);
  assert.equal(report.pairs[0].rendererReturns.available, false);
  assert.equal(JSON.stringify(report).includes("ForbiddenError"), false);
});

test("the verifier requires the pinned replay edit and a confirmed restore", () => {
  const sampleRow = sample(1, {
    marker: "Trace 1440 01",
    freshHash: HISTORICAL_FRESH,
    watcherHash: HISTORICAL_FRESH,
  });
  const document = {
    optIn: true,
    lane: "full",
    failure: null,
    binaryAgrees: true,
    binarySha256: REPLAY_BINARY_SHA256,
    baseModelMatchesPin: true,
    baseModelHash: HISTORICAL_BASE,
    archiveShaAgrees: true,
    rows: [{ width: 1440, height: 920, samples: [sampleRow] }],
  };
  assert.equal(verifierPasses(document), true);
  assert.equal(verifierPasses({ ...document, optIn: false }), false);
  assert.equal(verifierPasses({ ...document, rows: [{ width: 1440, samples: [{ ...sampleRow, freshHash: "nope" }] }] }), false);
  assert.equal(historicalDiagnosticsMatch(
    [{ code: "unresolved-import", message: "./data/convo.json", location: { file: "src/features/chats/index.tsx", line: 31, column: 31 } }],
    [{ code: "unresolved-import", message: "./data/convo.json", location: { file: "src/features/chats/index.tsx", line: 31, column: 31 } }],
  ), false);
});
