import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { installSourceModelProbe } from "./hooks.mjs";
import { associateRestore, judge, rescore, walkShape } from "./summarize.mjs";

const dir = path.dirname(fileURLToPath(import.meta.url));
const resultPath = path.join(dir, "evidence/result.json");
const rescorePath = path.join(dir, "evidence/rescore.json");
const resultSha = "083fa4c2426d5f492840b95f5915e166c77574b3723da4b184dbe30926f9f23e";

function ids(count) {
  return Array.from({ length: count }, (_, index) => `astro:/${index}`);
}

function patch(revision, baseRevision, at) {
  return {
    kind: "patch",
    revision,
    baseRevision,
    parsedAt: at,
    applyQueuedAt: at + 1,
    applyReturnedAt: at + 2,
    affectedCount: 3,
    lane: "full",
  };
}

test("walk shape counts sequential copies", () => {
  const roots = ids(3);
  assert.deepEqual(walkShape([...roots, ...roots]), { walks: 2, sequential: true, roots: 3, calls: 6 });
  assert.equal(walkShape(roots).walks, 1);
  assert.equal(walkShape([...roots, roots[1], roots[0], roots[2]]).sequential, false);
});

function waitChain(warmCount) {
  const roots = ids(3);
  const samples = [];
  let revision = 1;
  let armedAt = 10_000;
  for (let index = 1; index <= warmCount + 1; index += 1) {
    const restoreWriteAt = armedAt + 100;
    const gapAt = restoreWriteAt + 100;
    samples.push({
      index,
      warm: index > 1,
      visible: true,
      gapMode: "wait-restored",
      armedAt,
      restoreWriteAt,
      windowResponses: [patch(revision, revision - 1, armedAt + 50)],
      renderIds: roots,
      gapResponses: [patch(revision + 1, revision, gapAt)],
      gapRenderIds: roots,
    });
    revision += 2;
    armedAt = gapAt + 50;
  }
  return samples;
}

function pauseArm() {
  const roots = ids(3);
  const cold = {
    index: 1,
    warm: false,
    visible: true,
    gapMode: "pause-150",
    armedAt: 10,
    restoreWriteAt: 40,
    windowResponses: [patch(1, 0, 20)],
    renderIds: roots,
    gapResponses: [],
    gapRenderIds: [],
  };
  const pause = [1, 2, 3, 4, 5].map((index) => ({
    index: index + 1,
    warm: true,
    visible: true,
    gapMode: "pause-150",
    armedAt: 1000 + index * 100,
    restoreWriteAt: 1040 + index * 100,
    windowResponses: [patch(index * 2, index * 2 - 1, 1100), patch(index * 2 + 1, index * 2, 1200)],
    renderIds: [...roots, ...roots],
    gapResponses: [],
    gapRenderIds: [],
  }));
  return { arm: "pause-150", samples: [cold, ...pause] };
}

test("pause doubles and the preceding restore feeds the next wait sample", () => {
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples: waitChain(5) }]);
  assert.equal(verdict.label, "supported");
  assert.equal(verdict.pauseHit, 5);
  assert.equal(verdict.waitHit, 5);
  const warm = verdict.samples["wait-restored"].filter((row) => row.warm);
  assert.ok(warm.every((row) => row.feeds && row.predecessorReason === "ok" && row.predecessorIndex === row.index - 1));
});

test("a gap stored on the same sample does not feed that sample", () => {
  const roots = ids(3);
  const cold = {
    index: 1,
    warm: false,
    visible: true,
    gapMode: "wait-restored",
    armedAt: 1000,
    restoreWriteAt: 1100,
    windowResponses: [patch(1, 0, 1050)],
    renderIds: roots,
    gapResponses: [],
    gapRenderIds: [],
  };
  const wait = [1, 2, 3, 4, 5].map((index) => ({
    index: index + 1,
    warm: true,
    visible: true,
    gapMode: "wait-restored",
    armedAt: 2000 + index,
    restoreWriteAt: 2600 + index,
    windowResponses: [patch(index * 2 + 1, index * 2, 2100)],
    renderIds: roots,
    gapResponses: [patch(index * 2, index * 2 - 1, 1500)],
    gapRenderIds: roots,
  }));
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples: [cold, ...wait] }]);
  assert.equal(verdict.label, "mixed");
  assert.equal(verdict.waitHit, 0);
  for (const row of verdict.samples["wait-restored"].filter((row) => row.warm)) {
    assert.equal(row.gapPatches, 1);
    assert.equal(row.baseRevisions[0], row.gapRevisions[0]);
    assert.equal(row.revisions[0], row.gapRevisions[0] + 1);
    assert.equal(row.feeds, false);
    assert.equal(row.predecessorReason, "revision");
  }
});

test("a missing predecessor does not feed", () => {
  const samples = waitChain(4).slice(1);
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples }]);
  assert.equal(verdict.samples["wait-restored"][0].predecessorReason, "missing");
  assert.equal(verdict.samples["wait-restored"][0].feeds, false);
  assert.equal(verdict.waitHit, 3);
  assert.equal(verdict.label, "mixed");
});

test("a reordered predecessor does not feed", () => {
  const samples = waitChain(4);
  [samples[2], samples[3]] = [samples[3], samples[2]];
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples }]);
  const reasons = verdict.samples["wait-restored"].filter((row) => row.warm).map((row) => row.predecessorReason);
  assert.deepEqual(reasons, ["ok", "reordered", "reordered", "reordered"]);
  assert.equal(verdict.waitHit, 1);
  assert.equal(verdict.label, "mixed");
});

test("a predecessor from another arm does not feed", () => {
  const samples = waitChain(4);
  samples[2].gapMode = "pause-150";
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples }]);
  const warm = verdict.samples["wait-restored"].filter((row) => row.warm);
  assert.equal(warm[1].predecessorReason, "arm");
  assert.equal(warm[2].predecessorReason, "arm");
  assert.equal(verdict.waitHit, 2);
  assert.equal(verdict.label, "mixed");
});

test("a skipped revision does not feed", () => {
  const samples = waitChain(4);
  const broken = samples[2];
  broken.windowResponses = [patch(99, 98, broken.armedAt + 50)];
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples }]);
  assert.equal(verdict.samples["wait-restored"][2].predecessorReason, "revision");
  assert.equal(verdict.waitHit, 2);
  assert.equal(verdict.label, "mixed");
});

test("a restore applied after the next arm does not feed", () => {
  const samples = waitChain(4);
  const applied = samples[1].gapResponses[0].applyReturnedAt;
  samples[2].armedAt = applied;
  const verdict = judge([pauseArm(), { arm: "wait-restored", samples }]);
  assert.equal(verdict.samples["wait-restored"][2].predecessorReason, "timestamp");
  assert.equal(verdict.samples["wait-restored"][2].feeds, false);
  assert.equal(verdict.waitHit, 3);
  assert.equal(verdict.label, "mixed");
});

test("the recorded trace rescores supported and leaves result.json bytes unchanged", () => {
  const before = fs.readFileSync(resultPath);
  assert.equal(crypto.createHash("sha256").update(before).digest("hex"), resultSha);
  assert.equal(before.length, 134944);
  const report = JSON.parse(before.toString("utf8"));
  assert.equal(report.verdict.label, "mixed");
  const verdict = judge(report.arms);
  assert.equal(verdict.label, "supported");
  assert.equal(verdict.pauseHit, 6);
  assert.equal(verdict.waitHit, 6);
  assert.deepEqual(verdict.notes, []);
  const waitArm = report.arms.find((arm) => arm.arm === "wait-restored");
  assert.equal(associateRestore(null, waitArm.samples[0], waitArm.arm).reason, "missing");
  assert.equal(associateRestore(waitArm.samples[0], waitArm.samples[1], waitArm.arm).reason, "ok");
  const warm = verdict.samples["wait-restored"].filter((row) => row.warm);
  assert.ok(warm.every((row) => row.predecessorReason === "ok"));
  assert.ok(warm.every((row) => row.revisions[0] === row.predecessorGapRevisions[0] + 1));
  assert.ok(warm.every((row) => row.predecessorApplyReturnedAt < row.armedAt));
  const live = rescore(report, { bytes: before.length, sha256: resultSha });
  assert.equal(live.storedLabel, "mixed");
  assert.equal(live.label, "supported");
  assert.deepEqual(JSON.parse(fs.readFileSync(rescorePath, "utf8")), live);
  const after = fs.readFileSync(resultPath);
  assert.equal(crypto.createHash("sha256").update(after).digest("hex"), resultSha);
});

test("reordered recorded wait samples do not score as supported", () => {
  const report = JSON.parse(fs.readFileSync(resultPath, "utf8"));
  const arms = report.arms.map((arm) =>
    arm.arm === "wait-restored" ? { ...arm, samples: [...arm.samples].reverse() } : arm,
  );
  const verdict = judge(arms);
  assert.equal(verdict.waitHit, 0);
  assert.notEqual(verdict.label, "supported");
  const reasons = verdict.samples["wait-restored"].map((row) => row.predecessorReason);
  assert.equal(reasons[0], "missing");
  assert.ok(reasons.slice(1).every((reason) => reason === "reordered"));
});

test("a snapshot in the edit window rejects the account", () => {
  const roots = ids(3);
  const cold = {
    index: 1,
    warm: false,
    visible: true,
    armedAt: 10,
    windowResponses: [patch(1, 0, 20)],
    renderIds: roots,
    gapResponses: [],
    gapRenderIds: [],
  };
  const warm = {
    index: 2,
    warm: true,
    visible: true,
    armedAt: 100,
    windowResponses: [{ ...patch(4, 3, 120), kind: "snapshot" }, patch(5, 4, 140)],
    renderIds: [...roots, ...roots],
    gapResponses: [],
    gapRenderIds: [],
  };
  const wait = {
    index: 2,
    warm: true,
    visible: true,
    armedAt: 2000,
    windowResponses: [patch(5, 4, 2100)],
    renderIds: roots,
    gapResponses: [patch(4, 3, 1500)],
    gapRenderIds: roots,
  };
  const verdict = judge([
    { arm: "pause-150", samples: [cold, warm, warm, warm, warm] },
    { arm: "wait-restored", samples: [cold, wait, wait, wait, wait] },
  ]);
  assert.equal(verdict.label, "rejected");
  assert.equal(verdict.pauseSnapshot, true);
});

test("wait arm that still walks twice rejects the account", () => {
  const roots = ids(3);
  const cold = {
    index: 1,
    warm: false,
    visible: true,
    armedAt: 10,
    windowResponses: [patch(1, 0, 20)],
    renderIds: roots,
    gapResponses: [],
    gapRenderIds: [],
  };
  const pause = {
    index: 2,
    warm: true,
    visible: true,
    armedAt: 500,
    windowResponses: [patch(4, 3, 600), patch(5, 4, 700)],
    renderIds: [...roots, ...roots],
    gapResponses: [],
    gapRenderIds: [],
  };
  const wait = {
    index: 2,
    warm: true,
    visible: true,
    armedAt: 2000,
    windowResponses: [patch(4, 3, 2100), patch(5, 4, 2200)],
    renderIds: [...roots, ...roots],
    gapResponses: [],
    gapRenderIds: [],
  };
  const verdict = judge([
    { arm: "pause-150", samples: [cold, pause, pause, pause, pause] },
    { arm: "wait-restored", samples: [cold, wait, wait, wait, wait] },
  ]);
  assert.equal(verdict.label, "rejected");
  assert.equal(verdict.waitStillDouble, 4);
});

test("source-model json stamps apply after the poll continuation", async () => {
  const previous = globalThis.Response;
  class Response {
    constructor(url, body) {
      this.url = url;
      this.body = body;
    }
    text() {
      return Promise.resolve(this.body);
    }
    json() {
      throw new Error("native json should not run");
    }
  }
  globalThis.Response = Response;
  installSourceModelProbe();
  const order = [];
  const native = queueMicrotask;
  globalThis.queueMicrotask = (fn) =>
    native(() => {
      order.push("returned");
      fn();
    });
  try {
    const response = new Response(
      "http://127.0.0.1:9/api/source-model?wait=1",
      JSON.stringify({
        kind: "patch",
        revision: 4,
        statusRevision: 4,
        patch: { baseRevision: 3, invalidationLane: "full", affectedComponents: ["astro:/", "astro:/404"] },
        graphPatch: { nodes: [] },
        watch: { status: "ready" },
      }),
    );
    const pending = (async () => {
      const doc = await response.json();
      order.push("apply");
      return doc;
    })();
    const doc = await pending;
    await new Promise((resolve) => native(resolve));
    assert.equal(doc.revision, 4);
    assert.deepEqual(order, ["apply", "returned"]);
    const entry = globalThis.__wire[0];
    assert.equal(entry.kind, "patch");
    assert.equal(entry.revision, 4);
    assert.equal(entry.baseRevision, 3);
    assert.equal(entry.lane, "full");
    assert.equal(entry.affectedCount, 2);
    assert.equal(entry.hasGraphPatch, true);
    assert.equal(entry.hasModel, false);
    assert.equal(entry.watch, "ready");
    assert.ok(entry.applyQueuedAt <= entry.applyReturnedAt);
    globalThis.__duiRendered.push("astro:/");
    assert.equal(globalThis.__renderEvents[0].id, "astro:/");
    assert.equal(globalThis.__duiRendered.length, 1);
  } finally {
    globalThis.queueMicrotask = native;
    globalThis.Response = previous;
  }
});
