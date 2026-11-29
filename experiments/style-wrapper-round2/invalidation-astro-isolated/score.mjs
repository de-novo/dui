import crypto from "node:crypto";

// Cited timings. This module does not recompute them and does not score a duration.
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

export const rendererEntryBinarySha256 =
  "e99f2134b802270d2aec069b55cabb53c6900f0e108934f8e306df3baefe8fd0";

export const lanes = ["full", "route", "neutral"];
export const widths = [
  { width: 1440, height: 920 },
  { width: 390, height: 844 },
];
export const editsPerPage = 7;
export const changedInstance = "route:/";

export function editSchedule(width, index) {
  return {
    index,
    warm: index > 1,
    marker: `Trace ${width} ${String(index).padStart(2, "0")}`,
    needle: "Mingalaba",
    file: "src/pages/index.astro",
    screen: changedInstance,
  };
}

export function scheduleRows() {
  const rows = [];
  for (const lane of lanes) {
    for (const spec of widths) {
      for (let index = 1; index <= editsPerPage; index += 1) {
        rows.push({ lane, width: spec.width, height: spec.height, ...editSchedule(spec.width, index) });
      }
    }
  }
  return rows;
}

export function walkShape(ids) {
  const list = Array.isArray(ids) ? ids : [];
  const unique = [];
  const seen = new Set();
  for (const id of list) {
    if (!seen.has(id)) {
      seen.add(id);
      unique.push(id);
    }
  }
  const roots = unique.length;
  if (!roots || list.length % roots !== 0) {
    return { walks: null, sequential: false, roots, calls: list.length, ids: unique };
  }
  const walks = list.length / roots;
  let sequential = true;
  for (let walk = 0; walk < walks; walk += 1) {
    for (let index = 0; index < roots; index += 1) {
      if (list[walk * roots + index] !== unique[index]) sequential = false;
    }
  }
  return { walks: sequential ? walks : null, sequential, roots, calls: list.length, ids: unique };
}

export function compactOverlay(ids) {
  const shape = walkShape(ids);
  const compact = {
    walks: shape.walks,
    sequential: shape.sequential,
    roots: shape.roots,
    calls: shape.calls,
  };
  if (shape.roots <= 3) compact.ids = shape.ids;
  else compact.idsHash = crypto.createHash("sha256").update(shape.ids.join("\n")).digest("hex");
  return compact;
}

export function compactWire(responses) {
  if (!Array.isArray(responses)) return null;
  const patches = responses.filter((entry) => entry.kind === "patch");
  const snapshots = responses.filter((entry) => entry.kind === "snapshot");
  const otherKinds = [
    ...new Set(responses.map((entry) => entry.kind).filter((kind) => kind !== "patch" && kind !== "snapshot")),
  ];
  return {
    count: responses.length,
    patchCount: patches.length,
    snapshotCount: snapshots.length,
    otherKinds,
    revisions: patches.map((entry) => entry.revision),
    baseRevisions: patches.map((entry) => entry.baseRevision),
    statusRevisions: patches.map((entry) => entry.statusRevision),
    lanes: patches.map((entry) => entry.lane),
    affectedCounts: patches.map((entry) => entry.affectedCount),
  };
}

export function compactInvocations(records) {
  if (!Array.isArray(records)) return { missing: true, entries: 0, returns: 0, errors: 0, blankInstance: 0, instances: [] };
  const byInstance = new Map();
  let entries = 0;
  let returns = 0;
  let errors = 0;
  let blankInstance = 0;
  for (const record of records) {
    if (!record || typeof record !== "object") continue;
    if (record.phase === "entry") entries += 1;
    if (record.phase === "error") errors += 1;
    if (record.phase !== "return") continue;
    returns += 1;
    const id = typeof record.instance === "string" ? record.instance : "";
    if (!id) blankInstance += 1;
    const row = byInstance.get(id) ?? {
      instance: id,
      componentId: "",
      returns: 0,
      staleReturns: 0,
      stampCount: 0,
      stamps: new Set(),
    };
    row.returns += 1;
    if (record.stale) row.staleReturns += 1;
    if (typeof record.componentId === "string" && record.componentId) row.componentId = record.componentId;
    if (typeof record.outputStamp === "string" && record.outputStamp) row.stamps.add(record.outputStamp);
    byInstance.set(id, row);
  }
  const instances = [...byInstance.values()]
    .map((row) => ({
      instance: row.instance,
      componentId: row.componentId,
      returns: row.returns,
      staleReturns: row.staleReturns,
      stampCount: row.stamps.size,
    }))
    .sort((left, right) => left.instance.localeCompare(right.instance));
  return { missing: false, entries, returns, errors, blankInstance, instances };
}

export function invocationOnce(lane, invocations) {
  if (!invocations || invocations.missing || invocations.errors || invocations.blankInstance) return false;
  const rows = invocations.instances ?? [];
  if (lane === "full") {
    return rows.length > 1 && rows.every((row) => row.returns === 1) && rows.some((row) => row.instance === changedInstance);
  }
  if (lane === "route" || lane === "neutral") {
    return rows.length === 1 && rows[0].instance === changedInstance && rows[0].returns === 1;
  }
  return false;
}

export function chainLink(sample, previous) {
  if (!sample?.warm) return { applies: false, reason: "cold", adjacent: false, armedAfter: false };
  const missing = [];
  if (!previous) missing.push("predecessor");
  else if (previous.index + 1 !== sample.index) missing.push("order");
  if (!previous?.restoreGate) missing.push("restore-gate");
  else {
    if (typeof previous.restoreGate.confirmed !== "boolean") missing.push("restore-gate");
    if (typeof previous.restoreGate.model !== "boolean") missing.push("restore-model");
    if (typeof previous.restoreGate.dom !== "boolean") missing.push("restore-dom");
  }
  if (!Array.isArray(sample.window?.revisions) || !Array.isArray(sample.window?.baseRevisions)) missing.push("revision");
  if (!Array.isArray(previous?.gap?.revisions)) missing.push("gap-revision");
  const gapRevision = previous?.gap?.revisions?.length === 1 ? previous.gap.revisions[0] : null;
  const windowRevision = sample.window?.revisions?.length === 1 ? sample.window.revisions[0] : null;
  const baseRevision = sample.window?.baseRevisions?.length === 1 ? sample.window.baseRevisions[0] : null;
  const adjacent =
    typeof gapRevision === "number" && windowRevision === gapRevision + 1 && baseRevision === gapRevision;
  const armedAfter =
    typeof sample.armedAt === "number" &&
    typeof previous?.restoreGate?.applyReturnedAt === "number" &&
    sample.armedAt > previous.restoreGate.applyReturnedAt;
  const confirmed = previous?.restoreGate?.confirmed === true && previous.restoreGate.model === true && previous.restoreGate.dom === true;
  return {
    applies: missing.length === 0 && adjacent && armedAfter && confirmed,
    reason: missing.length ? missing.join(",") : confirmed ? (adjacent && armedAfter ? "adjacent" : "not-adjacent") : "restore-unconfirmed",
    missing,
    adjacent,
    armedAfter,
    confirmed,
    gapRevision,
    windowRevision,
    baseRevision,
  };
}

function assessSample(arm, sample, previous) {
  const missing = [];
  if (!sample?.window) missing.push("window");
  if (typeof sample?.visible !== "boolean") missing.push("visible");
  if (typeof sample?.twoFrame !== "boolean") missing.push("two-frame");
  if (!sample?.oracle || sample.oracle.missing || typeof sample.oracle.agrees !== "boolean") missing.push("oracle");
  const chain = chainLink(sample, previous);
  if (sample?.warm) missing.push(...chain.missing);
  const overlayOneWalk = sample?.overlay?.walks === 1;
  if (!sample?.invocations || sample.invocations.missing) missing.push("renderer-invocations");
  else if (!sample.invocations.returns && arm.pageInstrumented === false) missing.push("renderer-invocations");
  return {
    index: sample?.index ?? null,
    warm: Boolean(sample?.warm),
    visible: sample?.visible === true,
    twoFrame: sample?.twoFrame === true,
    onePatch: sample?.window?.patchCount === 1 && sample?.window?.snapshotCount === 0,
    overlayOneWalk,
    oracleAgrees: sample?.oracle?.agrees === true,
    invocationsPresent: Boolean(sample?.invocations && !sample.invocations.missing && sample.invocations.returns > 0),
    directOnce: invocationOnce(arm.lane, sample?.invocations),
    chain: chain.applies === true,
    chainReason: chain.reason,
    missing: [...new Set(missing)],
  };
}

function tally(rows) {
  const count = (key) => rows.filter((row) => row[key]).length;
  return {
    n: rows.length,
    visible: count("visible"),
    twoFrame: count("twoFrame"),
    onePatch: count("onePatch"),
    overlayOneWalk: count("overlayOneWalk"),
    oracleAgrees: count("oracleAgrees"),
    invocationsPresent: count("invocationsPresent"),
    directOnce: count("directOnce"),
    chain: count("chain"),
    missingSamples: rows.filter((row) => row.missing.length).length,
  };
}

function sameHash(arms, key) {
  const values = arms.map((arm) => arm[key] ?? null);
  return values.length > 0 && values.every((value) => typeof value === "string" && value.length > 0 && value === values[0]);
}

export function judge(report) {
  const arms = Array.isArray(report?.arms) ? report.arms : [];
  const missing = [];
  const cold = [];
  const warm = [];
  const byArm = [];
  for (const arm of arms) {
    const samples = Array.isArray(arm.samples) ? arm.samples : [];
    const armCold = [];
    const armWarm = [];
    for (let index = 0; index < samples.length; index += 1) {
      const sample = samples[index];
      const row = assessSample(arm, sample, index > 0 ? samples[index - 1] : null);
      (row.warm ? armWarm : armCold).push(row);
      (row.warm ? warm : cold).push(row);
      if (row.missing.length) {
        missing.push({ lane: arm.lane ?? null, width: arm.width ?? null, index: row.index, missing: row.missing });
      }
    }
    const scheduled = arm.scheduled ?? editsPerPage;
    if (samples.length < scheduled) {
      missing.push({
        lane: arm.lane ?? null,
        width: arm.width ?? null,
        index: null,
        missing: [`samples ${samples.length}/${scheduled}`],
      });
    }
    if (arm.failure) {
      missing.push({ lane: arm.lane ?? null, width: arm.width ?? null, index: null, missing: ["arm-failure"] });
    }
    byArm.push({
      lane: arm.lane ?? null,
      width: arm.width ?? null,
      cold: tally(armCold),
      warm: tally(armWarm),
      failure: arm.failure ?? null,
    });
  }
  return {
    speedClaim: null,
    sameBinary: sameHash(arms, "binarySha256"),
    sameOverlay: sameHash(arms, "overlaySha256") && sameHash(arms, "hotReloadSha256"),
    cold: tally(cold),
    warm: tally(warm),
    byArm,
    missing,
  };
}

export function strip(value) {
  if (Array.isArray(value)) return value.map(strip);
  if (value && typeof value === "object") {
    const out = {};
    for (const key of Object.keys(value)) {
      const next = strip(value[key]);
      const emptyObject = next && typeof next === "object" && !Array.isArray(next) && Object.keys(next).length === 0;
      if (next == null || (Array.isArray(next) && next.length === 0) || emptyObject) continue;
      out[key] = next;
    }
    return out;
  }
  return value;
}

export function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}

export function modelHash(model) {
  return crypto.createHash("sha256").update(Buffer.from(JSON.stringify(canon(strip(model))))).digest("hex");
}

export function modelDiff(left, right, prefix = "", found = []) {
  if (!left || !right || found.length >= 8) return found;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
      const label = (item) =>
        item && typeof item === "object"
          ? String(item.message || item.code || item.id || "").slice(0, 120)
          : String(item).slice(0, 80);
      const freshLabels = Array.isArray(left) ? left.map(label) : [];
      const watcherLabels = Array.isArray(right) ? right.map(label) : [];
      found.push({
        path: prefix,
        left: freshLabels.length,
        right: watcherLabels.length,
        onlyFresh: freshLabels.filter((item) => !watcherLabels.includes(item)).slice(0, 4),
        onlyWatcher: watcherLabels.filter((item) => !freshLabels.includes(item)).slice(0, 4),
      });
      return found;
    }
    left.forEach((item, index) => modelDiff(item, right[index], `${prefix}[${index}]`, found));
    return found;
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    const keys = [...new Set([...Object.keys(left), ...Object.keys(right)])].sort();
    for (const key of keys) modelDiff(left[key], right[key], `${prefix}.${key}`, found);
    return found;
  }
  if (left !== right) found.push({ path: prefix, left: String(left).slice(0, 80), right: String(right).slice(0, 80) });
  return found;
}

export function serverEvent(event) {
  if (!event || event.kind !== "hot-edit") return null;
  return {
    extractionMs: event.extractionMs ?? null,
    lane: event.lane ?? null,
    reason: event.reason ?? null,
    revision: event.revision ?? null,
    parsedFiles: Array.isArray(event.parsedFiles) ? event.parsedFiles.length : (event.parsedFiles ?? null),
    reusedFiles: event.reusedFiles ?? null,
    affectedCount: Array.isArray(event.affectedComponents) ? event.affectedComponents.length : null,
    changedFiles: Array.isArray(event.changedFiles) ? event.changedFiles.slice(0, 4) : null,
  };
}
