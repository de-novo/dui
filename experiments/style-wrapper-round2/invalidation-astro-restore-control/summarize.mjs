import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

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

function patchesOf(responses) {
  return meaningful(responses).filter((entry) => entry.kind === "patch");
}

function snapshotsOf(responses) {
  return meaningful(responses).filter((entry) => entry.kind === "snapshot");
}

// The probe stores the restore that follows a sample on that same sample.
// That restore is the document in front of the next sample, so the next sample is judged against it.
export function associateRestore(predecessor, sample, armName) {
  const gapPatches = patchesOf(predecessor?.gapResponses);
  const gapSnapshots = snapshotsOf(predecessor?.gapResponses);
  const link = {
    feeds: false,
    predecessorIndex: predecessor?.index ?? null,
    predecessorGapPatches: gapPatches.length,
    predecessorGapSnapshots: gapSnapshots.length,
    predecessorGapRevisions: gapPatches.map((entry) => entry.revision),
    predecessorGapWalks: walkShape(predecessor?.gapRenderIds ?? []).walks,
    predecessorApplyReturnedAt: gapPatches.length === 1 ? (gapPatches[0].applyReturnedAt ?? null) : null,
  };
  if (!predecessor) return { ...link, reason: "missing" };
  if (predecessor.index + 1 !== sample.index) return { ...link, reason: "reordered" };
  if (!armName || predecessor.gapMode !== armName || sample.gapMode !== armName) return { ...link, reason: "arm" };
  if (!consecutiveRevision(predecessor, sample)) return { ...link, reason: "revision" };
  if (!consecutiveTimestamps(predecessor, sample)) return { ...link, reason: "timestamp" };
  return { ...link, feeds: true, reason: "ok" };
}

function consecutiveRevision(predecessor, sample) {
  const gapPatches = patchesOf(predecessor.gapResponses);
  const gapSnapshots = snapshotsOf(predecessor.gapResponses);
  const windowPatches = patchesOf(sample.windowResponses);
  const previousPatches = patchesOf(predecessor.windowResponses);
  const previous = previousPatches[previousPatches.length - 1];
  if (gapSnapshots.length !== 0 || gapPatches.length !== 1 || windowPatches.length !== 1 || !previous) return false;
  const restore = gapPatches[0];
  const edit = windowPatches[0];
  return (
    restore.baseRevision === previous.revision &&
    restore.revision === previous.revision + 1 &&
    edit.baseRevision === restore.revision &&
    edit.revision === restore.revision + 1
  );
}

function consecutiveTimestamps(predecessor, sample) {
  const restore = patchesOf(predecessor.gapResponses)[0];
  const previousArmed = predecessor.armedAt;
  const written = predecessor.restoreWriteAt;
  const parsed = restore?.parsedAt;
  const applied = restore?.applyReturnedAt;
  const armed = sample.armedAt;
  return (
    typeof previousArmed === "number" &&
    typeof written === "number" &&
    typeof parsed === "number" &&
    typeof applied === "number" &&
    typeof armed === "number" &&
    previousArmed < written &&
    written <= parsed &&
    parsed <= applied &&
    applied < armed
  );
}

export function describeSample(sample, expectedRoots, predecessor = null, armName = null) {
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
  const link = associateRestore(predecessor, sample, armName);
  return {
    index: sample.index,
    armedAt: sample.armedAt ?? null,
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
    feeds: link.feeds,
    predecessorIndex: link.predecessorIndex,
    predecessorReason: link.reason,
    predecessorGapPatches: link.predecessorGapPatches,
    predecessorGapSnapshots: link.predecessorGapSnapshots,
    predecessorGapRevisions: link.predecessorGapRevisions,
    predecessorGapWalks: link.predecessorGapWalks,
    predecessorApplyReturnedAt: link.predecessorApplyReturnedAt,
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
    row.predecessorGapSnapshots === 0 &&
    row.patches === 1 &&
    row.walks === 1 &&
    row.sequential &&
    row.rootsMatch &&
    row.feeds &&
    row.predecessorReason === "ok" &&
    row.predecessorGapPatches === 1 &&
    row.predecessorGapWalks === 1 &&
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
    const rows = arm.samples.map((sample, index) =>
      describeSample(sample, expectedRoots, arm.samples[index - 1] ?? null, arm.arm),
    );
    described[arm.arm] = rows;
  }
  const pause = (described["pause-150"] ?? []).filter((row) => row.warm);
  const wait = (described["wait-restored"] ?? []).filter((row) => row.warm);
  const enough = pause.length >= 4 && wait.length >= 4;
  if (!enough) notes.push("fewer than 4 warm samples in an arm");
  const pauseHit = pause.filter(pauseMatches).length;
  const waitHit = wait.filter(waitMatches).length;
  const pauseSnapshot = pause.some((row) => row.snapshots > 0);
  const waitSnapshot = wait.some(
    (row) => row.snapshots > 0 || row.gapSnapshots > 0 || row.predecessorGapSnapshots > 0,
  );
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

export function rescore(report, meta = {}) {
  const verdict = judge(report.arms);
  const wait = (verdict.samples["wait-restored"] ?? []).filter((row) => row.warm);
  return {
    source: "evidence/result.json",
    sourceBytes: meta.bytes ?? null,
    sourceSha256: meta.sha256 ?? null,
    storedLabel: report.verdict?.label ?? null,
    label: verdict.label,
    pauseWarm: verdict.pauseWarm,
    waitWarm: verdict.waitWarm,
    pauseHit: verdict.pauseHit,
    waitHit: verdict.waitHit,
    pauseSnapshot: verdict.pauseSnapshot,
    waitSnapshot: verdict.waitSnapshot,
    pauseOnePatchTwoWalks: verdict.pauseOnePatchTwoWalks,
    waitStillDouble: verdict.waitStillDouble,
    notes: verdict.notes,
    waitLinks: wait.map((row) => ({
      index: row.index,
      predecessorIndex: row.predecessorIndex,
      reason: row.predecessorReason,
      feeds: row.feeds,
      windowRevision: row.revisions[0] ?? null,
      restoreRevision: row.predecessorGapRevisions[0] ?? null,
      restoreAppliedAt: row.predecessorApplyReturnedAt,
      armedAt: row.armedAt,
    })),
    command: "node summarize.mjs evidence/result.json evidence/rescore.json",
  };
}

const entry = process.argv[1] ? pathToFileURL(path.resolve(process.argv[1])).href : "";
if (import.meta.url === entry) {
  const file = process.argv[2];
  const out = process.argv[3];
  if (!file) {
    process.stderr.write("usage: node summarize.mjs evidence/result.json [evidence/rescore.json]\n");
    process.exit(1);
  }
  if (out && path.resolve(out) === path.resolve(file)) {
    process.stderr.write("refusing to overwrite the raw result\n");
    process.exit(1);
  }
  const bytes = fs.readFileSync(file);
  const report = JSON.parse(bytes.toString("utf8"));
  const body = rescore(report, {
    bytes: bytes.length,
    sha256: crypto.createHash("sha256").update(bytes).digest("hex"),
  });
  const text = `${JSON.stringify(body, null, 2)}\n`;
  if (out) fs.writeFileSync(out, text);
  process.stdout.write(`${body.label} pause ${body.pauseHit}/${body.pauseWarm} wait ${body.waitHit}/${body.waitWarm}\n`);
}
