import assert from "node:assert/strict";
import test from "node:test";
import { installSourceModelProbe } from "./hooks.mjs";
import { judge, walkShape } from "./summarize.mjs";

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

test("pause doubles and wait singles support the overlap account", () => {
  const roots = ids(3);
  const pause = [1, 2, 3, 4, 5].map((index) => ({
    index: index + 1,
    warm: true,
    visible: true,
    armedAt: 1000 + index * 100,
    windowResponses: [patch(index * 2, index * 2 - 1, 1100), patch(index * 2 + 1, index * 2, 1200)],
    renderIds: [...roots, ...roots],
    gapResponses: [],
    gapRenderIds: [],
  }));
  const wait = [1, 2, 3, 4, 5].map((index) => ({
    index: index + 1,
    warm: true,
    visible: true,
    armedAt: 2000,
    windowResponses: [patch(index * 2 + 1, index * 2, 2100)],
    renderIds: roots,
    gapResponses: [patch(index * 2, index * 2 - 1, 1500)],
    gapRenderIds: roots,
  }));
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
  const verdict = judge([
    { arm: "pause-150", samples: [cold, ...pause] },
    { arm: "wait-restored", samples: [cold, ...wait] },
  ]);
  assert.equal(verdict.label, "supported");
  assert.equal(verdict.pauseHit, 5);
  assert.equal(verdict.waitHit, 5);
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
