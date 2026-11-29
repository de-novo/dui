export const priorTimings = {
  source:
    "experiments/style-wrapper-round2/invalidation-workloads/README.md and experiments/style-wrapper-round2/invalidation-astro-cause/README.md",
  retained: true,
  recomputed: false,
  astroPaper: "217c4e3362aa481951a6e1cc8ebde4a468f1074c",
  binarySha256: "4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c",
  archiveSha256: "714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc",
  archiveBytes: 15642613,
  pauseMs: 150,
  fullLane1440: { medianMs: 974.793, p95Ms: 1199.383, within66: "0/10" },
  fullLane390: { medianMs: 400.969, p95Ms: 455.220, within66: "0/10" },
  warmExtractMs: { min: 200.871, max: 263.005 },
  fullLaneSamples: 20,
  singleWalkSamples: 2,
  twoWalkSamples: 18,
  storedRevisions: "The stored full-lane wire revisions are the odd numbers. Consecutive stored revisions differ by 2.",
};

export function walkShape(ids) {
  const unique = [];
  const seen = new Set();
  for (const id of ids) {
    if (!seen.has(id)) {
      seen.add(id);
      unique.push(id);
    }
  }
  const roots = unique.length;
  if (!roots || ids.length % roots !== 0) {
    return { walks: null, sequential: false, roots, calls: ids.length };
  }
  const walks = ids.length / roots;
  let sequential = true;
  for (let walk = 0; walk < walks; walk += 1) {
    for (let index = 0; index < roots; index += 1) {
      if (ids[walk * roots + index] !== unique[index]) sequential = false;
    }
  }
  return { walks: sequential ? walks : null, sequential, roots, calls: ids.length };
}

function meaningful(responses) {
  return (responses ?? []).filter((entry) => entry.kind === "patch" || entry.kind === "snapshot");
}

function otherKinds(responses) {
  return [...new Set((responses ?? []).filter((entry) => entry.kind !== "patch" && entry.kind !== "snapshot").map((entry) => entry.kind))];
}

export function describeSample(sample, expectedRoots) {
  const windowed = meaningful(sample.windowResponses);
  const gap = meaningful(sample.gapResponses);
  const patches = windowed.filter((entry) => entry.kind === "patch");
  const snapshots = windowed.filter((entry) => entry.kind === "snapshot");
  const shape = walkShape(sample.renderIds ?? []);
  const chained =
    patches.length === 2 &&
    patches[1].baseRevision === patches[0].revision &&
    patches[1].revision === patches[0].revision + 1;
  const gapPatches = gap.filter((entry) => entry.kind === "patch");
  const gapSnapshots = gap.filter((entry) => entry.kind === "snapshot");
  const feeds =
    gapPatches.length === 1 &&
    patches.length === 1 &&
    patches[0].baseRevision === gapPatches[0].revision &&
    patches[0].revision === gapPatches[0].revision + 1 &&
    gapPatches[0].applyReturnedAt != null &&
    gapPatches[0].applyReturnedAt < sample.armedAt;
  return {
    index: sample.index,
    warm: sample.warm,
    visible: sample.visible,
    patches: patches.length,
    snapshots: snapshots.length,
    otherKinds: otherKinds(sample.windowResponses),
    revisions: patches.map((entry) => entry.revision),
    baseRevisions: patches.map((entry) => entry.baseRevision),
    chained,
    walks: shape.walks,
    sequential: shape.sequential,
    roots: shape.roots,
    calls: shape.calls,
    expectedRoots,
    rootsMatch: expectedRoots == null || shape.roots === expectedRoots,
    affected: patches.map((entry) => entry.affectedCount),
    gapPatches: gapPatches.length,
    gapSnapshots: gapSnapshots.length,
    gapOtherKinds: otherKinds(sample.gapResponses),
    gapRevisions: gapPatches.map((entry) => entry.revision),
    gapBaseRevisions: gapPatches.map((entry) => entry.baseRevision),
    feeds,
    gapRenderWalks: walkShape(sample.gapRenderIds ?? []).walks,
    extractMs: sample.editTrace?.extractionMs ?? null,
    restoreExtractMs: sample.restoreTrace?.extractionMs ?? null,
    applyQueuedAt: patches.map((entry) => entry.applyQueuedAt),
    applyReturnedAt: patches.map((entry) => entry.applyReturnedAt),
  };
}

function pauseMatches(row) {
  return (
    row.visible &&
    row.snapshots === 0 &&
    row.patches === 2 &&
    row.chained &&
    row.walks === 2 &&
    row.sequential &&
    row.rootsMatch &&
    row.affected.every((count) => count == null || count === row.roots)
  );
}

function waitMatches(row) {
  return (
    row.visible &&
    row.snapshots === 0 &&
    row.gapSnapshots === 0 &&
    row.patches === 1 &&
    row.walks === 1 &&
    row.sequential &&
    row.rootsMatch &&
    row.feeds &&
    row.gapPatches === 1 &&
    (row.affected[0] == null || row.affected[0] === row.roots)
  );
}

export function judge(arms) {
  const notes = [];
  const described = {};
  for (const arm of arms) {
    const cold = arm.samples.find((sample) => !sample.warm);
    const expectedRoots = cold ? walkShape(cold.renderIds ?? []).roots : null;
    if (cold && walkShape(cold.renderIds ?? []).walks !== 1) {
      notes.push(`${arm.arm} cold sample walked ${walkShape(cold.renderIds ?? []).walks} time(s)`);
    }
    const rows = arm.samples.map((sample) => describeSample(sample, expectedRoots));
    described[arm.arm] = rows;
  }
  const pause = (described["pause-150"] ?? []).filter((row) => row.warm);
  const wait = (described["wait-restored"] ?? []).filter((row) => row.warm);
  const enough = pause.length >= 4 && wait.length >= 4;
  if (!enough) notes.push("fewer than 4 warm samples in an arm");
  const pauseHit = pause.filter(pauseMatches).length;
  const waitHit = wait.filter(waitMatches).length;
  const pauseSnapshot = pause.some((row) => row.snapshots > 0);
  const waitSnapshot = wait.some((row) => row.snapshots > 0 || row.gapSnapshots > 0);
  const pauseOnePatchTwoWalks = pause.some((row) => row.patches === 1 && row.walks === 2);
  const waitStillDouble = wait.filter((row) => row.walks === 2).length;
  let label = "mixed";
  if (!enough) label = "incomplete";
  else if (pauseSnapshot || waitSnapshot || pauseOnePatchTwoWalks) label = "rejected";
  else if (pauseHit === pause.length && waitHit === wait.length) label = "supported";
  else if (waitStillDouble === wait.length && pauseHit === pause.length) label = "rejected";
  else if (pause.every((row) => row.walks === 1 && row.patches <= 1)) label = "not-reproduced";
  else label = "mixed";
  return {
    label,
    pauseWarm: pause.length,
    waitWarm: wait.length,
    pauseHit,
    waitHit,
    pauseSnapshot,
    waitSnapshot,
    pauseOnePatchTwoWalks,
    waitStillDouble,
    notes,
    samples: described,
  };
}
