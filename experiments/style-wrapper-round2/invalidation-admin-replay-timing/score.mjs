import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// Score one shadcn-admin /403 replay cohort. Memo pushes are not renderer calls.
// A duration counts only when the marker is visible, the fresh canonical model
// matches with diagnostics included, the selected card changed, and the previous
// restore was confirmed. This module does not compare two builds.

export const PRODUCT_PIN = "0234313be1325619abf88a34d38d9b38507963cc";
export const FIXTURE_REVISION = "e16c87f213a5ba5e45964e9b67c792105ec74d26";
export const REPLAY_BINARY_SHA256 = "f540b5cfe109649c6c684f24b2f067a198076c211251379e9e4104fb67415431";
export const ARCHIVE_SHA256 = "01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd";
export const HISTORICAL_BASE = "1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4";
export const HISTORICAL_FRESH = "707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c";
export const TITLE_FILE = "src/features/errors/forbidden.tsx";
export const NEEDLE = ">Access Forbidden<";
export const SCREEN = "route:/403";
export const DISPLAY = "Access Forbidden";
export const THRESHOLD_MS = 66;
export const HISTORICAL_UNRESOLVED = [
  { message: "./data/convo.json", file: "src/features/chats/index.tsx", line: 31, column: 31 },
  { message: "./convo.json", file: "src/features/chats/data/chat-types.ts", line: 1, column: 36 },
  { message: "./assets/dashboard-dark.png", file: "src/features/auth/sign-in/sign-in-2.tsx", line: 4, column: 27 },
  { message: "./assets/dashboard-light.png", file: "src/features/auth/sign-in/sign-in-2.tsx", line: 5, column: 28 },
];

export function requireOptIn(argv) {
  return Array.isArray(argv) && argv.includes("--opt-in");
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

export function canonicalText(model) {
  return JSON.stringify(canon(strip(model)));
}

export function diagnosticView(item) {
  return {
    code: item?.code ?? null,
    message: item?.message ?? null,
    file: item?.location?.file ?? null,
    line: item?.location?.line ?? null,
    column: item?.location?.column ?? null,
  };
}

export function historicalHits(diagnostics) {
  const list = Array.isArray(diagnostics) ? diagnostics : [];
  return HISTORICAL_UNRESOLVED.map((expected) => {
    const hits = list.filter((item) => item?.code === "unresolved-import" && item?.message === expected.message);
    const located = hits.filter((item) => {
      const view = diagnosticView(item);
      return view.file === expected.file && view.line === expected.line && view.column === expected.column;
    });
    return { message: expected.message, count: hits.length, located: located.length };
  });
}

export function historicalDiagnosticsMatch(freshDiagnostics, watcherDiagnostics) {
  const fresh = historicalHits(freshDiagnostics);
  const watcher = historicalHits(watcherDiagnostics);
  return fresh.every((hit, index) => hit.count === 1 && hit.located === 1 && watcher[index].count === 1 && watcher[index].located === 1);
}

export function nearestRankP95(values) {
  if (!values.length) return null;
  const ordered = [...values].sort((left, right) => left - right);
  return ordered[Math.ceil(0.95 * ordered.length) - 1];
}

export function median(values) {
  if (!values.length) return null;
  const ordered = [...values].sort((left, right) => left - right);
  const mid = Math.floor(ordered.length / 2);
  if (ordered.length % 2) return ordered[mid];
  return (ordered[mid - 1] + ordered[mid]) / 2;
}

function restoreConfirmed(sample) {
  const gate = sample?.restoreGate;
  return gate?.confirmed === true && gate?.model === true && gate?.heading === true;
}

export function sampleStatus(sample, previous) {
  const missed = sample?.visible !== true;
  const hasClock = typeof sample?.totalMs === "number" && Number.isFinite(sample.totalMs) && sample.totalMs >= 0;
  const diagnosticsIncluded = sample?.diagnosticsIncluded === true
    && sample?.freshDiagnosticCount === sample?.watcherDiagnosticCount
    && sample?.historicalDiagnosticsMatch === true;
  const modelOk = sample?.modelAgrees === true && diagnosticsIncluded;
  const screenOk = sample?.screenChanged === true;
  const restoreOk = sample?.index === 1
    ? sample?.baseRestoredBeforeWrite === true
    : restoreConfirmed(previous);
  const verified = !missed && hasClock && modelOk && screenOk && restoreOk;
  return {
    missed,
    unverified: !missed && !verified,
    verified,
    within66: verified && sample.totalMs <= THRESHOLD_MS,
  };
}

function cardId(card) {
  return card && typeof card.id === "string" ? card.id : "";
}

export function changedCardSet(before, after) {
  const left = Array.isArray(before) ? before : null;
  const right = Array.isArray(after) ? after : null;
  if (!left || !right) return { instanceAvailable: false, ids: [] };
  const index = new Map();
  for (const card of left) {
    const id = cardId(card);
    if (!id || index.has(id)) return { instanceAvailable: false, ids: [] };
    index.set(id, card);
  }
  const seen = new Set();
  for (const card of right) {
    const id = cardId(card);
    if (!id || seen.has(id)) return { instanceAvailable: false, ids: [] };
    seen.add(id);
  }
  const ids = [];
  for (const [id, card] of index) {
    const next = right.find((item) => cardId(item) === id);
    if (!next
      || card.markupHash !== next.markupHash
      || card.headingText !== next.headingText
      || card.headingColor !== next.headingColor) {
      ids.push(id);
    }
  }
  for (const id of seen) if (!index.has(id)) ids.push(id);
  return { instanceAvailable: true, ids };
}

function uniqueIds(ids) {
  return Array.isArray(ids) && ids.every((id) => typeof id === "string" && id !== "") && new Set(ids).size === ids.length;
}

export function compareIdSets(control, other) {
  if (!uniqueIds(control) || !uniqueIds(other)) {
    return { instanceAvailable: false, equal: null, onlyControl: [], onlyOther: [] };
  }
  const onlyControl = control.filter((id) => !other.includes(id));
  const onlyOther = other.filter((id) => !control.includes(id));
  return {
    instanceAvailable: true,
    equal: onlyControl.length === 0 && onlyOther.length === 0,
    onlyControl,
    onlyOther,
  };
}

function groupSamples(samples) {
  const statuses = samples.map((sample, index) => sampleStatus(sample, index === 0 ? null : samples[index - 1]));
  const warm = [];
  let missed = 0;
  let unverified = 0;
  let verifiedWithin66 = 0;
  let restoreUnconfirmed = 0;
  statuses.forEach((status, index) => {
    if (status.missed) missed += 1;
    if (status.unverified) unverified += 1;
    if (status.within66) verifiedWithin66 += 1;
    if (samples[index]?.restoreGate?.confirmed !== true) restoreUnconfirmed += 1;
    if (index > 0 && status.verified) warm.push(samples[index].totalMs);
  });
  const first = samples[0] ?? null;
  const firstStatus = statuses[0] ?? null;
  return {
    attempts: samples.length,
    missed,
    unverified,
    verified: statuses.filter((status) => status.verified).length,
    verifiedWithin66,
    restoreUnconfirmed,
    first: first
      ? {
          index: first.index,
          totalMs: firstStatus.verified ? first.totalMs : null,
          verified: firstStatus.verified,
          missed: firstStatus.missed,
          unverified: firstStatus.unverified,
          within66: firstStatus.within66,
        }
      : null,
    warm: {
      count: warm.length,
      medianMs: median(warm),
      p95Ms: nearestRankP95(warm),
      within66: warm.filter((value) => value <= THRESHOLD_MS).length,
    },
  };
}

function indexRows(document) {
  const found = new Map();
  for (const row of document?.rows ?? []) {
    for (const sample of row.samples ?? []) found.set(`${row.width}:${sample.index}`, sample);
  }
  return found;
}

export function scoreDocuments(documents) {
  const lanes = {};
  for (const name of ["full", "route", "neutral"]) {
    const document = documents[name];
    if (!document) continue;
    lanes[name] = {
      binarySha256: document.binarySha256 ?? null,
      binaryAgrees: document.binaryAgrees === true,
      baseModelHash: document.baseModelHash ?? null,
      groups: (document.rows ?? []).map((row) => ({
        width: row.width,
        height: row.height,
        ...groupSamples(row.samples ?? []),
      })),
    };
  }
  const pairs = [];
  const full = documents.full ? indexRows(documents.full) : new Map();
  for (const name of ["route", "neutral"]) {
    const document = documents[name];
    if (!document) continue;
    for (const row of document.rows ?? []) {
      for (const sample of row.samples ?? []) {
        const control = full.get(`${row.width}:${sample.index}`);
        const cards = compareIdSets(control?.changedCardIds, sample.changedCardIds);
        const returnsAvailable = Array.isArray(control?.rendererReturnIds) && Array.isArray(sample.rendererReturnIds);
        const returns = returnsAvailable ? compareIdSets(control.rendererReturnIds, sample.rendererReturnIds) : null;
        pairs.push({
          lane: name,
          width: row.width,
          index: sample.index,
          first: sample.index === 1,
          changedCards: cards.instanceAvailable
            ? { ...cards, control: control.changedCardIds, laneCards: sample.changedCardIds }
            : { instanceAvailable: false, equal: null, onlyControl: [], onlyOther: [] },
          rendererReturns: returns
            ? { available: true, ...returns, control: control.rendererReturnIds, laneCards: sample.rendererReturnIds }
            : { available: false, equal: null },
        });
      }
    }
  }
  return {
    role: "invalidation-admin-replay-timing-score",
    thresholdMs: THRESHOLD_MS,
    speedClaim: null,
    crossBuildSpeedup: null,
    memoPushesUsed: false,
    lanes,
    pairs,
  };
}

export function verifierPasses(document) {
  if (!document || document.failure || document.optIn !== true || document.lane !== "full") return false;
  if (document.binaryAgrees !== true || document.binarySha256 !== REPLAY_BINARY_SHA256) return false;
  if (document.baseModelMatchesPin !== true || document.baseModelHash !== HISTORICAL_BASE) return false;
  if (document.archiveShaAgrees !== true) return false;
  const samples = (document.rows ?? []).flatMap((row) => row.samples ?? []);
  if (samples.length !== 1 || document.rows[0].width !== 1440) return false;
  const sample = samples[0];
  if (sample.marker !== "Trace 1440 01" || sample.freshHash !== HISTORICAL_FRESH || sample.watcherHash !== HISTORICAL_FRESH) return false;
  if (!sampleStatus(sample, null).verified) return false;
  return sample.restoreGate?.confirmed === true && sample.restoreGate.model === true && sample.restoreGate.heading === true;
}

const direct = process.argv[1] && process.argv[1].endsWith(`${process.platform === "win32" ? "\\" : "/"}score.mjs`);
if (direct && process.argv.includes("--write")) {
  const root = process.argv[process.argv.indexOf("--write") + 1];
  const documents = {};
  for (const name of ["full", "route", "neutral"]) {
    const file = join(root, name, "result.json");
    if (existsSync(file)) documents[name] = JSON.parse(readFileSync(file, "utf8"));
  }
  const report = scoreDocuments(documents);
  writeFileSync(join(root, "summary.json"), `${JSON.stringify(report, null, 2)}\n`);
  console.log(join(root, "summary.json"));
}
