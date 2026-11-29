import assert from "node:assert/strict";
import test from "node:test";
import {
  ABSENT_MESSAGE,
  DEPENDENCY_FILE,
  HISTORICAL_BASE,
  HISTORICAL_FRESH,
  HISTORICAL_UNRESOLVED,
  HISTORICAL_WATCHER,
  TITLE_FILE,
  canonicalText,
  duplicateCount,
  judge,
} from "./score.mjs";

function located(spec, extra = {}) {
  return {
    code: "unresolved-import",
    message: spec.message,
    location: { file: spec.file, line: spec.line, column: spec.column, ...extra },
  };
}

function hits(diagnostics) {
  return HISTORICAL_UNRESOLVED.map((expected) => {
    const found = diagnostics.filter((item) => item.message === expected.message);
    const locatedHit = found.filter((item) => item.file === expected.file && item.line === expected.line && item.column === expected.column);
    return { message: expected.message, count: found.length, located: locatedHit.length };
  });
}

function view(items) {
  return items.map((item) => ({
    code: item.code,
    message: item.message,
    file: item.location.file,
    line: item.location.line,
    column: item.location.column,
  }));
}

function obs(overrides) {
  const fresh = view(HISTORICAL_UNRESOLVED.map((item) => located(item)));
  const base = {
    equal: true,
    withoutDiagnosticsEqual: true,
    watcherHash: HISTORICAL_BASE,
    freshHash: HISTORICAL_BASE,
    watcherDiagnostics: 20,
    freshDiagnostics: 20,
    watcherHistorical: hits(fresh),
    freshHistorical: hits(fresh),
    watcherDuplicates: 0,
    freshDuplicates: 0,
    reusedFiles: 207,
    parsedFiles: [TITLE_FILE],
    changedFiles: [TITLE_FILE],
    absentWatcher: 0,
    absentFresh: 0,
    dependencyPresent: false,
    forbiddenMatches: true,
  };
  return { ...base, ...overrides };
}

test("canonical text keeps diagnostic order and drops empty values", () => {
  const left = canonicalText({ diagnostics: [{ code: "a", message: "", location: null }], extra: [], note: {} });
  const right = canonicalText({ note: {}, extra: [], diagnostics: [{ message: "", code: "a" }] });
  assert.equal(left, right);
  const ordered = canonicalText({ diagnostics: [{ code: "a" }, { code: "b" }] });
  const reversed = canonicalText({ diagnostics: [{ code: "b" }, { code: "a" }] });
  assert.notEqual(ordered, reversed);
});

test("duplicate records are counted once per extra copy", () => {
  const item = located(HISTORICAL_UNRESOLVED[0]);
  assert.equal(duplicateCount([item, item, located(HISTORICAL_UNRESOLVED[1])]), 1);
});

test("stock title edit passes only for the recorded 16-versus-20 gap", () => {
  const dropped = HISTORICAL_UNRESOLVED.map((item) => ({
    code: "unresolved-import",
    message: item.message,
    file: item.file,
    line: item.line,
    column: item.column,
  }));
  const stock = obs({
    equal: false,
    watcherHash: HISTORICAL_WATCHER,
    freshHash: HISTORICAL_FRESH,
    watcherDiagnostics: 16,
    freshDiagnostics: 20,
    watcherHistorical: hits([]),
    freshHistorical: hits(dropped),
  });
  assert.equal(judge("stock", "title", stock).pass, true);
  assert.equal(judge("replay", "title", stock).pass, false);
  stock.equal = true;
  stock.watcherDiagnostics = 20;
  stock.watcherHash = HISTORICAL_FRESH;
  stock.watcherHistorical = hits(dropped);
  assert.equal(judge("replay", "title", stock).pass, true);
});

test("a stale or duplicate dependency result fails", () => {
  const present = obs({
    equal: false,
    absentWatcher: 1,
    absentFresh: 0,
    watcherDiagnostics: 21,
    freshDiagnostics: 20,
    changedFiles: [DEPENDENCY_FILE],
    parsedFiles: [DEPENDENCY_FILE],
    reusedFiles: 207,
  });
  const stale = judge("replay", "dependencyAppears", present);
  assert.equal(stale.pass, false);
  assert.match(stale.reasons.join("\n"), /differed|remained/);
  const duplicated = obs({
    equal: false,
    absentWatcher: 2,
    absentFresh: 0,
    watcherDiagnostics: 22,
    watcherDuplicates: 1,
    changedFiles: [DEPENDENCY_FILE],
    parsedFiles: [DEPENDENCY_FILE],
  });
  assert.equal(judge("replay", "dependencyAppears", duplicated).pass, false);
  const cleared = obs({
    equal: true,
    absentWatcher: 0,
    absentFresh: 0,
    changedFiles: [DEPENDENCY_FILE],
    parsedFiles: [DEPENDENCY_FILE],
    reusedFiles: 207,
  });
  assert.equal(judge("replay", "dependencyAppears", cleared).pass, true);
  assert.equal(judge("stock", "dependencyAppears", cleared).pass, true);
});

test("repeat, restoration, and the added import keep the two arms apart", () => {
  const freshViews = HISTORICAL_UNRESOLVED.map((item) => ({
    code: "unresolved-import",
    message: item.message,
    file: item.file,
    line: item.line,
    column: item.column,
  }));
  const replayRepeat = obs({
    equal: true,
    freshHash: "b".repeat(64),
    watcherHash: "b".repeat(64),
  });
  assert.equal(judge("replay", "repeat", replayRepeat).pass, true);
  const stockRepeat = obs({
    equal: false,
    freshHash: "b".repeat(64),
    watcherHash: "c".repeat(64),
    watcherDiagnostics: 16,
    freshDiagnostics: 20,
    watcherHistorical: hits([]),
    freshHistorical: hits(freshViews),
  });
  assert.equal(judge("stock", "repeat", stockRepeat).pass, true);
  const replayAdded = obs({
    equal: true,
    watcherDiagnostics: 21,
    freshDiagnostics: 21,
    absentWatcher: 1,
    absentFresh: 1,
  });
  assert.equal(judge("replay", "unresolvedAdded", replayAdded).pass, true);
  assert.equal(ABSENT_MESSAGE.startsWith("./"), true);
});
