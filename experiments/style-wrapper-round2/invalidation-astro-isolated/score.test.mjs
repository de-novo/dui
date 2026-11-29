import assert from "node:assert/strict";
import test from "node:test";
import {
  priorTimings,
  lanes,
  widths,
  editsPerPage,
  editSchedule,
  scheduleRows,
  walkShape,
  compactInvocations,
  invocationOnce,
  chainLink,
  judge,
  modelHash,
  rendererEntryBinarySha256,
} from "./score.mjs";

const overlaySha = "abc";
const hotSha = "def";
const binarySha = rendererEntryBinarySha256;

function instance(id, returns = 1) {
  return { instance: id, componentId: "component", returns, staleReturns: 0, stampCount: 1 };
}

function sample(index, extra) {
  return {
    index,
    warm: index > 1,
    visible: true,
    twoFrame: true,
    armedAt: 1000 + index * 100,
    window: { patchCount: 1, snapshotCount: 0, revisions: [index * 2 - 1], baseRevisions: [index * 2 - 2] },
    overlay: { walks: 1, roots: 1, calls: 1 },
    invocations: { missing: false, entries: 1, returns: 1, errors: 0, blankInstance: 0, instances: [instance("route:/")] },
    oracle: { missing: false, agrees: true },
    restoreGate: { confirmed: true, model: true, dom: true, applyReturnedAt: 900 + index * 100 },
    gap: { revisions: [index * 2] },
    ...extra,
  };
}

function arm(lane, width, samples) {
  return {
    lane,
    width,
    binarySha256: binarySha,
    overlaySha256: overlaySha,
    hotReloadSha256: hotSha,
    scheduled: samples.length,
    samples,
    failure: null,
  };
}

test("one schedule is shared by every policy and both widths", () => {
  const rows = scheduleRows();
  assert.equal(rows.length, lanes.length * widths.length * editsPerPage);
  for (const width of widths) {
    const markers = new Set(
      lanes.map((lane) =>
        rows
          .filter((row) => row.lane === lane && row.width === width.width)
          .map((row) => row.marker)
          .join(","),
      ),
    );
    assert.equal(markers.size, 1);
    assert.equal([...markers][0].split(",").length, editsPerPage);
  }
  assert.equal(editSchedule(390, 2).marker, "Trace 390 02");
  assert.equal(editSchedule(1440, 1).warm, false);
});

test("walkShape counts one sequential walk and rejects a broken order", () => {
  assert.deepEqual(walkShape(["a", "b", "a", "b"]).walks, 2);
  assert.equal(walkShape(["a", "b", "b", "a"]).walks, null);
  assert.equal(walkShape(["astro:/"]).walks, 1);
});

test("direct calls are one return per full instance and one home return on selective lanes", () => {
  const full = compactInvocations([
    { phase: "return", instance: "route:/", componentId: "home", outputStamp: "1" },
    { phase: "return", instance: "route:/blog", componentId: "blog", outputStamp: "2" },
    { phase: "entry", instance: "route:/", componentId: "home" },
  ]);
  assert.equal(full.missing, false);
  assert.equal(full.returns, 2);
  assert.equal(invocationOnce("full", full), true);
  assert.equal(invocationOnce("route", full), false);
  const twice = compactInvocations([
    { phase: "return", instance: "route:/", outputStamp: "1" },
    { phase: "return", instance: "route:/", outputStamp: "1", stale: true },
  ]);
  assert.equal(invocationOnce("route", twice), false);
  assert.equal(invocationOnce("neutral", compactInvocations(null)), false);
});

test("a warm chain requires the previous restore and adjacent revisions", () => {
  const first = sample(1, { warm: false });
  const second = sample(2);
  assert.equal(chainLink(first, null).reason, "cold");
  assert.equal(chainLink(second, first).applies, true);
  const unconfirmed = sample(1, { restoreGate: { confirmed: false, model: true, dom: false, applyReturnedAt: 50 } });
  assert.equal(chainLink(second, unconfirmed).applies, false);
  assert.equal(chainLink(second, unconfirmed).confirmed, false);
});

test("judge separates cold and warm and does not make a speed claim", () => {
  const before = structuredClone(priorTimings);
  const fullSamples = [sample(1, {
    window: { patchCount: 1, snapshotCount: 0, revisions: [1], baseRevisions: [0] },
    overlay: { walks: 1 },
    invocations: {
      missing: false,
      returns: 2,
      errors: 0,
      blankInstance: 0,
      instances: [instance("route:/"), instance("route:/blog")],
    },
    gap: { revisions: [2] },
    restoreGate: { confirmed: true, model: true, dom: true, applyReturnedAt: 1100 },
  })];
  fullSamples.push(sample(2, {
    armedAt: 1200,
    window: { patchCount: 1, snapshotCount: 0, revisions: [3], baseRevisions: [2] },
    overlay: { walks: 1 },
    invocations: {
      missing: false,
      returns: 2,
      errors: 0,
      blankInstance: 0,
      instances: [instance("route:/"), instance("route:/blog")],
    },
  }));
  const routeSamples = [sample(1), sample(2, { invocations: { missing: true, instances: [] } })];
  const verdict = judge({
    arms: [arm("full", 1440, fullSamples), arm("route", 390, routeSamples)],
  });
  assert.equal(verdict.speedClaim, null);
  assert.equal(verdict.sameBinary, true);
  assert.equal(verdict.sameOverlay, true);
  assert.equal(verdict.cold.n, 2);
  assert.equal(verdict.warm.n, 2);
  assert.equal(verdict.warm.directOnce, 1);
  assert.equal(verdict.warm.chain, 2);
  assert.equal(verdict.missing.some((row) => row.missing.includes("renderer-invocations")), true);
  assert.deepEqual(priorTimings, before);
});

test("different overlay hashes are not the same policy binary", () => {
  const verdict = judge({
    arms: [
      arm("full", 1440, [sample(1)]),
      { ...arm("route", 1440, [sample(1)]), overlaySha256: "other" },
    ],
  });
  assert.equal(verdict.sameOverlay, false);
  assert.equal(verdict.sameBinary, true);
});

test("model hash drops empty containers and sorts keys", () => {
  assert.equal(modelHash({ b: 1, a: [], c: {} }), modelHash({ c: null, b: 1 }));
});
