// Expectations for the shadcn-admin import-diagnostic replay.
// Canonical text matches the earlier control: drop nulls and empty containers, then sort object keys.

export const PRODUCT_PIN = "0234313be1325619abf88a34d38d9b38507963cc";
export const FIXTURE_REVISION = "e16c87f213a5ba5e45964e9b67c792105ec74d26";
export const HISTORICAL_BASE = "1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4";
export const HISTORICAL_FRESH = "707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c";
export const HISTORICAL_WATCHER = "1eb4c93ebbdd52141d5f17c61af28560459b5200308444af6419eac247ef059a";
export const TITLE_FILE = "src/features/errors/forbidden.tsx";
export const DEPENDENCY_FILE = "src/features/errors/import-replay-absent.tsx";
export const ABSENT_MESSAGE = "./import-replay-absent";
export const HISTORICAL_UNRESOLVED = [
  { message: "./data/convo.json", file: "src/features/chats/index.tsx", line: 31, column: 31 },
  { message: "./convo.json", file: "src/features/chats/data/chat-types.ts", line: 1, column: 36 },
  { message: "./assets/dashboard-dark.png", file: "src/features/auth/sign-in/sign-in-2.tsx", line: 4, column: 27 },
  { message: "./assets/dashboard-light.png", file: "src/features/auth/sign-in/sign-in-2.tsx", line: 5, column: 28 },
];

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

export function diagnosticsOf(model) {
  return Array.isArray(model?.diagnostics) ? model.diagnostics : [];
}

export function diagnosticView(item) {
  return {
    code: item.code ?? null,
    message: item.message ?? null,
    file: item.location?.file ?? null,
    line: item.location?.line ?? null,
    column: item.location?.column ?? null,
  };
}

export function messageCount(diagnostics, message) {
  return diagnostics.filter((item) => item.code === "unresolved-import" && item.message === message).length;
}

export function historicalHits(diagnostics) {
  return HISTORICAL_UNRESOLVED.map((expected) => {
    const hits = diagnostics.filter((item) => item.code === "unresolved-import" && item.message === expected.message);
    const located = hits.filter((item) => diagnosticView(item).file === expected.file
      && diagnosticView(item).line === expected.line
      && diagnosticView(item).column === expected.column);
    return { message: expected.message, count: hits.length, located: located.length };
  });
}

export function duplicateCount(diagnostics) {
  const seen = new Map();
  for (const item of diagnostics) {
    const key = JSON.stringify(item);
    seen.set(key, (seen.get(key) ?? 0) + 1);
  }
  let duplicates = 0;
  for (const count of seen.values()) if (count > 1) duplicates += count - 1;
  return duplicates;
}

function fail(reasons, ok, message) {
  if (!ok) reasons.push(message);
}

function counts(obs, reasons, watcherCount, freshCount) {
  fail(reasons, obs.watcherDiagnostics === watcherCount, `watcher diagnostics ${obs.watcherDiagnostics} wanted ${watcherCount}`);
  fail(reasons, obs.freshDiagnostics === freshCount, `fresh diagnostics ${obs.freshDiagnostics} wanted ${freshCount}`);
}

function once(obs, reasons, side) {
  const hits = side === "watcher" ? obs.watcherHistorical : obs.freshHistorical;
  for (const hit of hits) {
    fail(reasons, hit.count === 1 && hit.located === 1, `${side} ${hit.message} count ${hit.count} located ${hit.located}`);
  }
}

function absentHistorical(obs, reasons) {
  for (const hit of obs.watcherHistorical) {
    fail(reasons, hit.count === 0, `watcher still has ${hit.message} (${hit.count})`);
  }
  once(obs, reasons, "fresh");
}

function noDuplicates(obs, reasons) {
  fail(reasons, obs.watcherDuplicates === 0, `watcher duplicate diagnostics ${obs.watcherDuplicates}`);
  fail(reasons, obs.freshDuplicates === 0, `fresh duplicate diagnostics ${obs.freshDuplicates}`);
}

function titleReuse(obs, reasons) {
  fail(reasons, obs.reusedFiles === 207, `reused ${obs.reusedFiles} wanted 207`);
  fail(reasons, JSON.stringify(obs.parsedFiles) === JSON.stringify([TITLE_FILE]), `parsed ${JSON.stringify(obs.parsedFiles)}`);
}

export function judge(arm, phase, obs) {
  const reasons = [];
  noDuplicates(obs, reasons);
  if (arm === "stock" && phase === "base") {
    fail(reasons, obs.equal, "base watcher differed from the fresh model");
    fail(reasons, obs.freshHash === HISTORICAL_BASE, "base hash drifted from the recorded archive");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "fresh");
    once(obs, reasons, "watcher");
  } else if (arm === "replay" && phase === "base") {
    fail(reasons, obs.equal, "base watcher differed from the fresh model");
    fail(reasons, obs.freshHash === HISTORICAL_BASE && obs.watcherHash === HISTORICAL_BASE, "base hash drifted");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "fresh");
    once(obs, reasons, "watcher");
  } else if (arm === "stock" && phase === "title") {
    fail(reasons, obs.equal === false, "stock title edit matched; the missing diagnostics were not reproduced");
    fail(reasons, obs.withoutDiagnosticsEqual, "title edit changed more than diagnostics");
    fail(reasons, obs.watcherHash === HISTORICAL_WATCHER, "watcher hash drifted from the recorded text-edit outcome");
    fail(reasons, obs.freshHash === HISTORICAL_FRESH, "fresh hash drifted from the recorded text-edit outcome");
    counts(obs, reasons, 16, 20);
    absentHistorical(obs, reasons);
    titleReuse(obs, reasons);
  } else if (arm === "replay" && phase === "title") {
    fail(reasons, obs.equal, "replayed watcher differed from the fresh model");
    fail(reasons, obs.watcherHash === HISTORICAL_FRESH && obs.freshHash === HISTORICAL_FRESH, "title hash is not the recorded fresh outcome");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
    once(obs, reasons, "fresh");
    titleReuse(obs, reasons);
  } else if (arm === "stock" && phase === "repeat") {
    fail(reasons, obs.equal === false && obs.withoutDiagnosticsEqual, "repeat edit was not the same diagnostic gap");
    fail(reasons, obs.freshHash !== HISTORICAL_FRESH, "repeat edit did not change the fresh model");
    counts(obs, reasons, 16, 20);
    absentHistorical(obs, reasons);
    titleReuse(obs, reasons);
  } else if (arm === "replay" && phase === "repeat") {
    fail(reasons, obs.equal, "repeat edit watcher differed from the fresh model");
    fail(reasons, obs.freshHash !== HISTORICAL_FRESH && obs.watcherHash === obs.freshHash, "repeat edit did not move both arms together");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
    titleReuse(obs, reasons);
  } else if (arm === "stock" && phase === "restoreTitle") {
    fail(reasons, obs.equal === false && obs.withoutDiagnosticsEqual, "restoring the title repaired diagnostics without a structure change");
    fail(reasons, obs.freshHash === HISTORICAL_BASE, "restored fresh model is not the recorded base");
    counts(obs, reasons, 16, 20);
    absentHistorical(obs, reasons);
    titleReuse(obs, reasons);
  } else if (arm === "replay" && phase === "restoreTitle") {
    fail(reasons, obs.equal, "restored watcher differed from the fresh model");
    fail(reasons, obs.freshHash === HISTORICAL_BASE && obs.watcherHash === HISTORICAL_BASE, "restored hash is not the recorded base");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
    titleReuse(obs, reasons);
  } else if (arm === "stock" && phase === "unresolvedAdded") {
    fail(reasons, obs.equal === false && obs.withoutDiagnosticsEqual, "adding the import changed more than diagnostics");
    fail(reasons, obs.absentWatcher === 1 && obs.absentFresh === 1, `new diagnostic watcher ${obs.absentWatcher} fresh ${obs.absentFresh}`);
    counts(obs, reasons, 17, 21);
    absentHistorical(obs, reasons);
    titleReuse(obs, reasons);
  } else if (arm === "replay" && phase === "unresolvedAdded") {
    fail(reasons, obs.equal, "new unresolved diagnostic was not replayed with the others");
    fail(reasons, obs.absentWatcher === 1 && obs.absentFresh === 1, `new diagnostic watcher ${obs.absentWatcher} fresh ${obs.absentFresh}`);
    counts(obs, reasons, 21, 21);
    once(obs, reasons, "watcher");
    titleReuse(obs, reasons);
  } else if (phase === "dependencyAppears") {
    fail(reasons, obs.equal, "dependency change left the watcher off the fresh model");
    fail(reasons, obs.absentWatcher === 0 && obs.absentFresh === 0, `unresolved diagnostic remained watcher ${obs.absentWatcher} fresh ${obs.absentFresh}`);
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
    once(obs, reasons, "fresh");
    fail(reasons, Array.isArray(obs.changedFiles) && obs.changedFiles.includes(DEPENDENCY_FILE), "watcher did not observe the new dependency file");
    fail(reasons, Array.isArray(obs.parsedFiles) && obs.parsedFiles.includes(DEPENDENCY_FILE), "new dependency file was not parsed");
    fail(reasons, obs.reusedFiles >= 200, `reused ${obs.reusedFiles} after the dependency appeared`);
  } else if (arm === "stock" && phase === "importRemoved") {
    fail(reasons, obs.equal === false && obs.withoutDiagnosticsEqual, "removing the import changed more than diagnostics");
    fail(reasons, obs.freshHash === HISTORICAL_BASE, "fresh model after removing the import is not the base");
    fail(reasons, obs.absentWatcher === 0 && obs.absentFresh === 0, "removed import still reported");
    counts(obs, reasons, 16, 20);
    absentHistorical(obs, reasons);
  } else if (arm === "replay" && phase === "importRemoved") {
    fail(reasons, obs.equal, "watcher did not return to the fresh base when the import was removed");
    fail(reasons, obs.freshHash === HISTORICAL_BASE && obs.watcherHash === HISTORICAL_BASE, "import removal did not restore the base hash");
    fail(reasons, obs.absentWatcher === 0 && obs.absentFresh === 0, "removed import still reported");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
  } else if (phase === "fixtureRestored") {
    fail(reasons, obs.equal, "restored fixture watcher differed from the fresh base");
    fail(reasons, obs.freshHash === HISTORICAL_BASE && obs.watcherHash === HISTORICAL_BASE, "restored fixture hash drifted");
    fail(reasons, obs.absentWatcher === 0 && obs.absentFresh === 0, "scratch import still reported");
    fail(reasons, obs.dependencyPresent === false, "scratch dependency file still present");
    fail(reasons, obs.forbiddenMatches === true, "forbidden.tsx bytes were not restored");
    counts(obs, reasons, 20, 20);
    once(obs, reasons, "watcher");
    once(obs, reasons, "fresh");
  } else {
    reasons.push(`no expectation for ${arm} ${phase}`);
  }
  return { pass: reasons.length === 0, reasons };
}
