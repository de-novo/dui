import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import test from "node:test";
import { combineProofs, compareInputs, evaluate, preflight } from "./viewer-readiness.mts";

type Raw = Record<string, any>;
const hash = (value: unknown) => createHash("sha256").update(JSON.stringify(value)).digest("hex");
function row(payload: Raw) {
  const evidenceKey = hash(payload);
  return { ...payload, evidenceKey, checksum: hash([evidenceKey, payload]), reused: false };
}
function example(apps = 1, screens = 1) {
  const plan: Raw = { version: 1, binaryHash: hash("binary"), projects: [] };
  const report: Raw = { version: 1, binaryHash: plan.binaryHash, projects: [], rows: [] };
  for (let i = 0; i < apps; i++) {
    const app = "app" + i;
    const project = {
      app,
      revision: hash(app).slice(0, 40),
      build: hash([app, 1]),
      modelHash: hash([app, 2]),
    };
    const inventory = [],
      targets = [];
    for (let n = 0; n < screens; n++) {
      const route = "/" + n,
        screen = "screen" + n,
        locale = n % 2 ? "ko" : "en";
      targets.push({
        id: screen,
        route,
        locale,
        probes: ["title"],
        dynamic: ["scroll", "lazyLoad", "stateChange"],
      });
      inventory.push({ screen, route, component: screen });
      for (const [width, height] of [
        [390, 844],
        [768, 1024],
        [1440, 920],
      ]) {
        report.rows.push(
          row({
            app,
            build: project.build,
            route,
            screen,
            component: screen,
            locale,
            width,
            height,
            state: "combined",
            execution: "executed",
            content: "observed",
            expectations: ["heading"],
            expectationMatch: "matched",
            stateMatch: "matched",
            mockedResources: false,
            unknownSheetCount: 0,
            timeEvidence: {
              settleMs: 500,
              capped: false,
              beyondHorizon: false,
              maxStates: 8,
              horizonMs: 10000,
            },
            truncatedStates: false,
            offeredTimes: [500],
            localeMatch: "matched",
            blockers: [],
          }),
        );
      }
    }
    plan.projects.push({ ...project, repository: "org/" + app, screens: targets });
    report.projects.push({
      ...project,
      inputEvidenceVersion: 1,
      inputsHash: null,
      inputAssetsHash: null,
      inventory,
    });
  }
  const initial = evaluate(plan, [report]);
  const proof: Raw = {
    version: 1,
    campaign: initial.campaign,
    cases: initial.cases.map(({ evidenceKey }) => ({
      evidenceKey,
      rendered: true,
      ssim: 0.95,
      localeMatched: true,
      criticalMissing: 0,
      falseVerified: 0,
      probes: ["title"],
      geometryErrorsPx: [4],
      dynamic: { scroll: true, lazyLoad: true, stateChange: true },
    })),
    benchmark: {
      machine: "test",
      platform: "test",
      firstMapMs: [3000],
      hundredScreensMs: [30000],
      switchMs: [100],
      reloadMs: [...Array(19).fill(500), 700],
      missedUpdates: 0,
      panZoomFps: 60,
      normalPeakBytes: 1e9,
      largePeakBytes: 3e9,
      largeProjectScreens: 1000,
      elementsOnScreen: 10000,
      runs: 1000,
      crashes: 0,
      sourceWrites: 0,
      unauthorizedRequests: 0,
      sensitiveDataLeaks: 0,
      defaultBrowserLaunches: 0,
    },
  };
  return { plan, report, proof, initial };
}

test("a large inventory keeps one vote per screen and exact quality boundaries", () => {
  const { plan, report, proof } = example(50, 40);
  const result = evaluate(plan, [report], proof);
  assert.equal(result.replay.executed, 6000);
  assert.equal(result.replay.screens, 2000);
  assert.equal(result.checks.reloadP95Ms.actual, 500);
  assert.equal(result.ready, true);
  proof.cases[0].criticalMissing = 1;
  proof.cases[1].falseVerified = 1;
  proof.benchmark.sourceWrites = 1;
  proof.benchmark.reloadMs[0] = 501;
  proof.benchmark.runs = 999;
  const failed = evaluate(plan, [report], proof);
  assert.equal(failed.ready, false);
  assert.deepEqual(failed.failed.sort(), [
    "criticalMissing",
    "falseVerified",
    "reloadP95Ms",
    "runs",
    "sourceWrites",
  ]);
});

test("30 independent repositories suffice without a screen quota, 29 do not", () => {
  for (const n of [29, 30, 31]) {
    const { plan, report, proof, initial } = example(n, 2);
    const result = evaluate(plan, [report], proof);
    assert.equal(result.checks.projects.target, 30);
    assert.equal(result.ready, n >= 30);
    assert.deepEqual(result.failed, n < 30 ? ["projects"] : []);
    assert.equal(result.replay.screens, n * 2);
    assert.equal("screens" in result.checks, false);
    assert.equal(initial.ready, false);
    proof.benchmark.largeProjectScreens = 999;
    assert.equal(evaluate(plan, [report], proof).checks.largeProjectScreens.status, "fail");
  }
});

test("shared causes rank by distinct repositories then screens, retaining raw case totals", () => {
  const { plan, report } = example(2, 4);
  for (const r of report.rows) {
    if (r.route === "/0" || r.app === "app0") {
      r.execution = "blocked";
      r.reason = "execution-input-missing";
      r.executionCause = r.route === "/0" ? "script-origin" : "script-file";
      if (r.route === "/0") r.scriptBlockers = ["script-origin", "script-order"];
    }
  }
  const result = evaluate(plan, [report]);
  assert.equal(result.replay.causes["execution-input-missing"], 15);
  assert.deepEqual(result.replay.scriptGroups, { "script-order+script-origin": 6 });
  assert.deepEqual(result.replay.impact, [
    { reason: "execution:script-origin", apps: ["app0", "app1"], screens: 2, cases: 6 },
    { reason: "execution:script-file", apps: ["app0"], screens: 3, cases: 9 },
  ]);
  report.rows[0].executionCause = "private/untrusted";
  report.rows[1].build = hash("stale");
  const changed = evaluate(plan, [report]).replay.impact;
  assert.equal(changed[0].cases, 4);
  assert.deepEqual(evaluate(plan, [report]).replay.scriptGroups, {
    "script-order+script-origin": 4,
  });
  assert.equal(
    changed.some((g) => g.reason.includes("private")),
    false,
  );
  assert.equal(changed.find((g) => g.reason === "mismatched-case")?.cases, 1);
  assert.equal(changed.find((g) => g.reason === "execution-input-missing")?.cases, 1);
});

test("an execution alone never proves rendering, safety or performance", () => {
  const { initial } = example();
  assert.equal(initial.checks.discovery.status, "pass");
  assert.equal(initial.checks.rendering.status, "unmeasured");
  assert.equal(initial.checks.geometry.status, "unmeasured");
  assert.equal(initial.checks.crashes.status, "unmeasured");
  assert.equal(initial.checks.criticalMissing.status, "unmeasured");
  assert.equal(initial.ready, false);
});

test("one failing viewport fails the screen, missing evidence cannot earn credit", () => {
  const { plan, report, proof } = example(1, 2);
  proof.cases[1].ssim = 0.949;
  proof.cases[2].geometryErrorsPx = [null];
  proof.cases[1].dynamic.scroll = false;
  const result = evaluate(plan, [report], proof);
  assert.equal(result.observations.belowSsimTarget, 1);
  assert.equal(result.observations.comparedImages, 6);
  assert.equal(result.checks.visual.passed, 1);
  assert.equal(result.checks.visual.total, 2);
  assert.equal(result.checks.scroll.status, "fail");
  assert.equal(result.checks.geometry.passed, 5);
  assert.equal(result.checks.geometry.total, 6);
  assert.equal(result.checks.geometry.missing, 0);
  proof.cases.pop();
  assert.equal(evaluate(plan, [report], proof).checks.rendering.status, "unmeasured");
});

test("unmapped, blocked, untested and stale inputs remain in the denominator", () => {
  const { plan, report } = example(1, 3);
  report.projects[0].inventory.pop();
  report.rows[0].reused = true;
  report.rows[1].execution = "blocked";
  report.rows[2].execution = "untested";
  report.rows[3].localeMatch = "mismatch";
  const result = evaluate(plan, [report]);
  assert.equal(result.checks.discovery.total, 3);
  assert.equal(result.checks.discovery.passed, 2);
  assert.equal(result.replay.planned, 9);
  assert.equal(result.replay.failed, 4);
  assert.equal(result.observations.comparedImages, 0);
  assert.equal(result.observations.mismatchedLocales, 0);
  assert.equal(result.observations.notRendered, 0);
  assert.deepEqual(result.replay.byProject, [
    { app: "app0", planned: 9, executed: 2, clean: 2, blocked: 4, unmeasured: 3 },
  ]);
  assert.equal(result.replay.unmeasured, 3);
  assert.equal(result.replay.executed, 2);
  assert.equal(result.replay.causes["unbound-case"], 1);
  assert.equal(result.replay.causes["missing-screen"], 3);
  for (const field of ["revision", "build", "modelHash"]) {
    const stale = structuredClone(report);
    stale.projects[0][field] = "stale";
    assert.equal(evaluate(plan, [stale]).replay.unmeasured, 9);
  }
  delete report.binaryHash;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 9);
});

test("extra states and locale variants add checks without multiplying screens", () => {
  const { plan, report } = example();
  const original = plan.projects[0].screens[0];
  original.times = [500];
  plan.projects[0].screens.push({ ...original, route: "/ko", locale: "ko", times: [] });
  const result = evaluate(plan, [report]);
  assert.equal(result.replay.planned, 9);
  assert.equal(result.replay.screens, 1);
  assert.equal(result.checks.discovery.status, "fail");
  assert.equal(result.checks.discovery.total, 1);
});

test("reject duplicated identities, mismatched campaigns and unrelated measurements", () => {
  const { plan, report, proof } = example(2);
  const project = plan.projects[0];
  const copy = structuredClone(plan);
  copy.projects[1].repository = project.repository.toUpperCase();
  assert.throws(() => evaluate(copy, [report]), /Duplicate repository/);
  assert.throws(() => evaluate(plan, [report, report]), /Duplicate project/);
  const dup = structuredClone(report);
  dup.rows.push(dup.rows[0]);
  assert.throws(() => evaluate(plan, [dup]), /Duplicate replay/);
  const foreign = structuredClone(proof);
  foreign.cases[0].evidenceKey = "foreign";
  assert.throws(() => evaluate(plan, [report], foreign), /Unbound measurement/);
  proof.cases.push(proof.cases[0]);
  assert.throws(() => evaluate(plan, [report], proof), /Duplicate measurement/);
  report.rows.pop();
  assert.throws(() => evaluate(plan, [report], proof), /does not match/);
  project.screens.push(project.screens[0]);
  assert.throws(() => evaluate(plan, [report]), /Duplicate planned/);
});

test("default screen proof requires explicit resource evidence even with a clean blocker list", () => {
  for (const mockedResources of [true, undefined, null, "false"]) {
    const { plan, report } = example();
    const { evidenceKey: _key, checksum: _checksum, reused: _reused, ...payload } = report.rows[0];
    report.rows[0] = row({ ...payload, mockedResources });
    const result = evaluate(plan, [report]);
    assert.equal(result.replay.withDiagnostics, 1);
    assert.ok(
      result.cases[0].problems.includes(
        mockedResources === true ? "mocked-resource" : "resource-evidence-missing",
      ),
    );
  }
});

test("time evidence is checked independently for each planned fresh execution", () => {
  const { plan, report } = example();
  const { evidenceKey: _key, checksum: _checksum, reused: _reused, ...payload } = report.rows[0];
  const horizon = { ...payload.timeEvidence, beyondHorizon: true };
  for (const patch of [
    { timeEvidence: undefined },
    { truncatedStates: undefined },
    { timeEvidence: horizon },
    { offeredTimes: [500, 1000.2] },
    { offeredTimes: [500, 501, 501] },
    { offeredTimes: [500, 502, 501] },
    { offeredTimes: [500, 10501] },
  ]) {
    report.rows[0] = row({ ...payload, ...patch });
    const result = evaluate(plan, [report]);
    assert.ok(result.cases[0].problems.includes("time-evidence-missing"));
    assert.equal(result.replay.withDiagnostics, 1);
    assert.deepEqual(result.replay.timeGroups, { missing: 1 });
  }
  report.rows[0] = row({ ...payload, timeEvidence: horizon, truncatedStates: true });
  plan.projects[0].screens[0].times = [555];
  report.rows.push(
    row({ ...payload, state: "time:555" }),
    row({ ...payload, route: "/unplanned", timeEvidence: horizon, truncatedStates: true }),
  );
  const result = evaluate(plan, [report]);
  assert.deepEqual(result.replay.timeGroups, { horizon: 1, missing: 1 });
  assert.deepEqual(result.cases[0].problems, ["truncated-states"]);
  assert.ok(
    result.cases
      .find((c) => c.state === "time:555" && c.width === 390)
      ?.problems.includes("time-evidence-missing"),
  );
});

test("observer and time diagnostics keep the screen uncertain without inventing missing pixels", () => {
  const { plan, report, proof } = example();
  const { evidenceKey: _key, checksum: _checksum, reused: _reused, ...payload } = report.rows[0];
  const changed = row({ ...payload, blockers: ["intersection-unknown"], truncatedStates: true });
  report.rows[0] = changed;
  const initial = evaluate(plan, [report]);
  assert.equal(initial.replay.withDiagnostics, 1);
  assert.equal(initial.checks.rendering.status, "unmeasured");
  proof.campaign = initial.campaign;
  proof.cases[0].evidenceKey = changed.evidenceKey;
  const result = evaluate(plan, [report], proof);
  assert.equal(result.checks.rendering.status, "unmeasured");
  assert.equal(result.checks.visual.status, "pass");
  assert.equal(result.checks.criticalMissing.actual, 0);
  proof.cases[0].criticalMissing = 6;
  assert.equal(evaluate(plan, [report], proof).checks.criticalMissing.status, "fail");
});

test("release cases require exact effective input and file-backed asset identities", () => {
  const { plan, report } = example();
  const actual = report.projects[0];
  const expected = plan.projects[0];
  delete actual.inputEvidenceVersion;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  actual.inputEvidenceVersion = 1;
  actual.assetPrefixHash = hash("/site/v1/");
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.assetPrefixHash = actual.assetPrefixHash;
  assert.equal(evaluate(plan, [report]).replay.executed, 3);
  actual.sitePrefixHash = actual.assetPrefixHash;
  delete actual.assetPrefixHash;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.sitePrefixHash = actual.sitePrefixHash;
  assert.throws(() => evaluate(plan, [report]), /Expected project/);
  delete expected.assetPrefixHash;
  assert.equal(evaluate(plan, [report]).replay.executed, 3);
  actual.inputsHash = hash("sibling");
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.inputsHash = actual.inputsHash;
  assert.equal(evaluate(plan, [report]).replay.executed, 3);
  actual.inputAssetsHash = hash("data");
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.inputAssetsHash = actual.inputAssetsHash;
  assert.equal(evaluate(plan, [report]).replay.executed, 3);
  expected.inputAssetsHash = hash("other");
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  delete expected.inputsHash;
  assert.throws(() => evaluate(plan, [report]), /Expected project/);
});

test("a checked heading sequence supplies content evidence only", () => {
  const { plan, report } = example();
  report.rows = report.rows.map(
    ({ checksum: _checksum, evidenceKey: _key, reused: _reused, ...payload }: Raw) =>
      row({ ...payload, expectations: ["headings"] }),
  );
  const checked = evaluate(plan, [report]);
  assert.ok(checked.cases.every((c) => !c.problems.includes("missing-screen-proof")));
  assert.equal(checked.checks.visual.status, "unmeasured");
  assert.equal(checked.checks.rendering.status, "unmeasured");
});

test("preselected geometry probes bind the exact order, count and absent cases", () => {
  const { plan, report, proof } = example();
  const screen = plan.projects[0].screens[0];
  screen.probes = ["title", "toolbar", "title"];
  assert.throws(() => evaluate(plan, [report]), /unique geometry/);
  screen.probes.pop();
  const fresh = evaluate(plan, [report]);
  assert.equal(fresh.checks.geometry.missing, 6);
  assert.deepEqual(fresh.cases[0].probes, screen.probes);
  proof.campaign = fresh.campaign;
  assert.throws(() => evaluate(plan, [report], proof), /Geometry probes/);
  for (const item of proof.cases) {
    item.probes = ["toolbar", "title"];
    item.geometryErrorsPx = [0, 4];
  }
  assert.throws(() => evaluate(plan, [report], proof), /Geometry probes/);
  for (const item of proof.cases) item.probes = screen.probes;
  assert.equal(evaluate(plan, [report], proof).checks.geometry.passed, 6);
  proof.cases[1].geometryErrorsPx.pop();
  assert.throws(() => evaluate(plan, [report], proof), /Geometry probes/);
});

test("a stylesheet snapshot requires exact independent plan and version evidence", () => {
  const { plan, report } = example();
  const expected = plan.projects[0],
    actual = report.projects[0];
  actual.stylesheetCacheHash = hash("sheet");
  actual.inputEvidenceVersion = 2;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.stylesheetCacheHash = hash("other");
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.stylesheetCacheHash = actual.stylesheetCacheHash;
  assert.equal(evaluate(plan, [report]).replay.executed, 3);
  actual.inputEvidenceVersion = 1;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  delete actual.stylesheetCacheHash;
  assert.equal(evaluate(plan, [report]).replay.unmeasured, 3);
  expected.stylesheetCacheHash = "bad";
  assert.throws(() => evaluate(plan, [report]), /Expected project/);
});

test("interaction success must cover the declared scope across variants", () => {
  const { plan, report, proof } = example(30, 2);
  for (const o of proof.cases.slice(1)) delete o.dynamic;
  const result = evaluate(plan, [report], proof);
  assert.equal(result.ready, false);
  assert.equal(result.checks.scroll.passed, 1);
  assert.equal(result.checks.scroll.missing, 179);
  assert.equal(result.checks.scroll.status, "unmeasured");
  for (const p of plan.projects) for (const screen of p.screens) screen.dynamic = [];
  proof.campaign = evaluate(plan, [report]).campaign;
  assert.equal(evaluate(plan, [report], proof).checks.scroll.status, "unmeasured");
  plan.projects[0].screens[0].dynamic = ["scroll"];
  for (const o of proof.cases.slice(0, 3)) o.dynamic = { scroll: true };
  proof.campaign = evaluate(plan, [report]).campaign;
  assert.equal(evaluate(plan, [report], proof).checks.scroll.status, "pass");
  delete plan.projects[1].screens[0].dynamic;
  proof.campaign = evaluate(plan, [report]).campaign;
  assert.equal(evaluate(plan, [report], proof).checks.scroll.status, "unmeasured");
});

test("unplanned geometry never earns credit and missing elements are known failures", () => {
  const { plan, report, proof } = example();
  for (const o of proof.cases) o.geometryErrorsPx = [null];
  assert.equal(evaluate(plan, [report], proof).checks.geometry.status, "fail");
  delete plan.projects[0].screens[0].probes;
  for (const o of proof.cases) o.geometryErrorsPx = Array(1000).fill(0);
  proof.campaign = evaluate(plan, [report]).campaign;
  const g = evaluate(plan, [report], proof).checks.geometry;
  assert.equal(g.status, "unmeasured");
  assert.equal(g.total, 3);
  assert.equal(g.passed, 0);
});

test("planned languages and malformed observations cannot certify a release", () => {
  const { plan, report, proof } = example(1, 2);
  assert.equal(evaluate(plan, [report]).checks.locales.status, "unmeasured");
  proof.cases[3].localeMatched = false;
  assert.equal(evaluate(plan, [report], proof).checks.locales.actual, 1);
  proof.cases[3].ssim = 2;
  assert.throws(() => evaluate(plan, [report], proof), /SSIM/);
  delete proof.cases[3].ssim;
  proof.benchmark.runs = "1000";
  assert.throws(() => evaluate(plan, [report], proof), /benchmark runs/);
});

test("preflight checks plan scope without reports or a release decision", () => {
  const { plan } = example(30, 2);
  const before = structuredClone(plan);
  const result = preflight(plan);
  assert.deepEqual(plan, before);
  assert.equal(result.scopeComplete, true);
  assert.deepEqual(result.gaps, []);
  assert.equal(result.screens, 60);
  assert.equal(result.plannedCases, 180);
  assert.deepEqual(result.languages, ["en", "ko"]);
  for (const field of ["ready", "campaign", "evidenceKey"]) assert.ok(!(field in result));
});

test("preflight distinguishes unplanned interactions, no applicability and timed variants", () => {
  const { plan } = example(30, 1);
  for (const p of plan.projects) p.screens[0].dynamic = [];
  const first = plan.projects[0].screens[0];
  first.times = [0, 200];
  delete first.dynamic;
  delete first.probes;
  plan.projects[1].screens[0].locale = "en-US";
  plan.projects[1].screens[0].dynamic = ["scroll"];
  const result = preflight(plan);
  assert.deepEqual(result.gaps, ["languages", "probes", "dynamic", "lazyLoad", "stateChange"]);
  assert.equal(result.scopeComplete, false);
  assert.deepEqual(result.languages, ["en"]);
  assert.deepEqual(result.applicableCases, { lazyLoad: 0, scroll: 3, stateChange: 0 });
  assert.equal(result.plannedCases, 96);
  assert.equal(result.casesWithoutProbes, 9);
  assert.equal(result.casesWithoutDynamicScope, 9);
  assert.deepEqual(result.missing, [
    {
      app: "app0",
      id: "screen0",
      route: "/0",
      locale: "en",
      missingProbes: true,
      missingDynamic: true,
    },
  ]);
  first.times = [0, 0];
  assert.throws(() => preflight(plan), /Duplicate planned case/);
});

test("preflight uses the scorer's project threshold and screen identity across locales", () => {
  const { plan } = example(29, 1);
  const p = plan.projects[0];
  p.screens.push({ ...p.screens[0], route: "/ko", locale: "ko" });
  assert.deepEqual(preflight(plan).gaps, ["projects"]);
  assert.equal(preflight(plan).screens, 29);
  plan.projects[1].repository = p.repository.toUpperCase();
  assert.throws(() => preflight(plan), /Duplicate repository/);
});

test("preflight CLI reads only the inventory and cannot consume release proof", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-scope-"));
  try {
    const file = join(dir, "inventory.json");
    const run = (...args: string[]) =>
      spawnSync(
        process.execPath,
        [join(import.meta.dirname, "viewer-readiness.mts"), file, "--preflight", ...args],
        { encoding: "utf8" },
      );
    const { plan } = example(30, 2);
    plan.reports = ["absent-report.json"];
    writeFileSync(file, JSON.stringify(plan));
    const full = run();
    assert.equal(full.status, 0, full.stderr);
    assert.deepEqual(JSON.parse(full.stdout), preflight(plan));
    delete plan.projects[0].screens[0].probes;
    writeFileSync(file, JSON.stringify(plan));
    const partial = run();
    assert.equal(partial.status, 1);
    assert.deepEqual(JSON.parse(partial.stdout).gaps, ["probes"]);
    const bad = run("--proof=absent-proof.json");
    assert.notEqual(bad.status, 0);
    assert.match(bad.stderr, /Invalid arguments/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("local input preflight binds the same artifacts as the release scorer", () => {
  const { plan, report } = example(2);
  assert.deepEqual(compareInputs(plan, [report]), {
    inputsMatch: true,
    mismatches: [],
    missingCases: [],
  });
  for (const key of [
    "binaryHash",
    "build",
    "revision",
    "modelHash",
    "inputsHash",
    "inputAssetsHash",
    "inputEvidenceVersion",
    "stylesheetCacheHash",
    "originHash",
    "assetPrefixHash",
    "sitePrefixHash",
  ]) {
    const changed = structuredClone(report);
    (key === "binaryHash" ? changed : changed.projects[0])[key] = hash("new");
    const result = compareInputs(plan, [changed]);
    assert.equal(result.inputsMatch, false, key);
    assert.deepEqual(result.mismatches[0], { app: "app0", fields: [key] });
    assert.equal(evaluate(plan, [changed]).cases[0].evidenceKey, null);
  }
  delete report.projects[0].inputsHash;
  assert.deepEqual(compareInputs(plan, [report]).mismatches[0].fields, ["inputsHash"]);
});

test("input checks distinguish missing, unexpected and duplicate projects and cases", () => {
  const { plan, report } = example(2);
  assert.throws(() => compareInputs(plan, [report, report]), /Duplicate application/);
  const changed = structuredClone(report);
  changed.projects[0].app = "other";
  assert.deepEqual(compareInputs(plan, [changed]).mismatches, [
    { app: "app0", fields: ["missingProject"] },
    { app: "other", fields: ["unexpectedProject"] },
  ]);
  for (const key of ["locale", "state", "width", "height", "route"] as const) {
    const change = structuredClone(report);
    change.rows[0][key] = "changed";
    const result = compareInputs(plan, [change]);
    assert.equal(result.inputsMatch, false);
    assert.equal(result.missingCases.length, 1);
    assert.equal(result.missingCases[0][key], report.rows[0][key]);
    assert.ok(!("ready" in result));
  }
});

test("group failed live lookups once per matching planned script failure without changing scores", () => {
  const { plan, report } = example(2, 2);
  for (const row of report.rows) {
    row.execution = "blocked";
    row.reason = "execution-input-missing";
    row.executionCause = "script-execution";
  }
  const before = evaluate(plan, [report]);
  for (const row of report.rows)
    row.rectangleRetry = {
      requestedSites: 1,
      snapshots: 6,
      replies: 6,
      confirmedSites: 1,
      nonFiniteAnswers: 16,
      unresolvedSiteSnapshots: 0,
      unresolvedDependentSnapshots: 4,
      traceTruncated: false,
      probeSucceeded: true,
      layoutIssues: ["intrinsic-size"],
      rectangleMisses: { layoutLimit: 12, missingBox: 4, noReply: 0, private: 1 },
    };
  const after = evaluate(plan, [report]);
  assert.deepEqual(after.replay.rectangleGroups, { "layoutLimit+missingBox": report.rows.length });
  assert.deepEqual(after.checks, before.checks);
  assert.deepEqual(after.replay.impact, before.replay.impact);
  report.rows[0].rectangleRetry.rectangleMisses.noReply = 128;
  report.rows[1].build = hash("stale");
  report.rows[2].executionCause = "script-origin";
  report.rows[3].rectangleRetry.rectangleMisses = null;
  assert.deepEqual(evaluate(plan, [report]).replay.rectangleGroups, {
    "layoutLimit+missingBox": report.rows.length - 4,
  });
});

test("mutation combinations count only matching planned failures and never confer eligibility", () => {
  const { plan, report } = example(2, 2);
  for (const row of report.rows) {
    row.execution = "blocked";
    row.reason = "execution-proof-missing";
    row.executionCause = "unproven-document-mutation";
  }
  const before = evaluate(plan, [report]);
  for (const row of report.rows) row.mutationPattern = ["script", "clone"];
  const after = evaluate(plan, [report]);
  assert.deepEqual(after.replay.mutationGroups, { "clone+script": report.rows.length });
  assert.deepEqual(after.checks, before.checks);
  assert.deepEqual(after.replay.impact, before.replay.impact);
  report.rows[0].mutationPattern = ["private-tag"];
  report.rows[1].build = hash("stale");
  report.rows[2].reason = "execution-input-missing";
  assert.deepEqual(evaluate(plan, [report]).replay.mutationGroups, {
    "clone+script": report.rows.length - 3,
  });
});

test("independent observations, pixels and one benchmark give the same decision in any order", () => {
  const { plan, report, proof } = example(30, 2);
  const { campaign, version, benchmark } = proof;
  const load = {
    version,
    campaign,
    cases: [],
    benchmark,
    workload: { binaryHash: plan.binaryHash },
  };
  const pixels = {
    version,
    campaign,
    cases: proof.cases
      .map(({ evidenceKey, ssim, geometryErrorsPx, probes }: Raw) => ({
        evidenceKey,
        ssim,
        geometryErrorsPx,
        probes,
      }))
      .reverse(),
  };
  const observations = {
    version,
    campaign,
    cases: proof.cases.map(
      ({ evidenceKey, rendered, localeMatched, criticalMissing, falseVerified, dynamic }: Raw) => ({
        evidenceKey,
        rendered,
        localeMatched,
        criticalMissing,
        falseVerified,
        dynamic: { scroll: dynamic.scroll },
      }),
    ),
  };
  const interactions = {
    version,
    campaign,
    cases: proof.cases.map(({ evidenceKey, dynamic }: Raw) => ({
      evidenceKey,
      dynamic: { stateChange: dynamic.stateChange, lazyLoad: dynamic.lazyLoad },
    })),
  };
  const all = [load, pixels, observations, interactions];
  const before = structuredClone(all);
  const expected = evaluate(plan, [report], proof);
  assert.equal(expected.ready, true);
  for (const parts of [all, [...all].reverse()]) {
    const joined = combineProofs(parts);
    assert.deepEqual(joined.workload, load.workload);
    assert.deepEqual(evaluate(plan, [report], joined), expected);
  }
  assert.deepEqual(all, before);
  const partial = evaluate(plan, [report], combineProofs([pixels, load]));
  assert.equal(partial.ready, false);
  assert.equal(partial.observations.rendered, 0);
  assert.equal(partial.checks.geometry.status, "unmeasured");
  observations.cases[0].criticalMissing = 1;
  assert.deepEqual(evaluate(plan, [report], combineProofs(all)).failed, ["criticalMissing"]);
});

test("partial proofs cannot overwrite failures or assemble evidence from incompatible runs", () => {
  const { plan, report, proof } = example();
  const evidenceKey = proof.cases[0].evidenceKey;
  const part = (fields: Raw) => ({
    version: 1,
    campaign: proof.campaign,
    cases: [{ evidenceKey, ...fields }],
  });
  const first = part({ rendered: false, dynamic: { scroll: false } });
  assert.throws(
    () => combineProofs([first, part({ rendered: true })]),
    /Duplicate measurement field/,
  );
  assert.throws(
    () => combineProofs([first, part({ dynamic: { scroll: true } })]),
    /Duplicate interaction/,
  );
  assert.throws(
    () => combineProofs([first, { ...first, cases: [], campaign: hash("other") }]),
    /campaign/,
  );
  assert.throws(
    () => combineProofs([first, { ...first, cases: [...first.cases, ...first.cases] }]),
    /Duplicate measurement/,
  );
  assert.throws(
    () => combineProofs([part({ probes: ["title"] }), part({ geometryErrorsPx: [1] })]),
    /Incomplete geometry/,
  );
  assert.throws(() => combineProofs([proof, { ...proof, cases: [] }]), /Multiple benchmark/);
  assert.throws(() => combineProofs([first, part({ criticalMissing: -1 })]), /criticalMissing/);
  assert.throws(
    () => evaluate(plan, [report], combineProofs([first, part({ evidenceKey: hash("foreign") })])),
    /Unbound measurement/,
  );
});

test("readiness CLI binds load and observation files to the reports and binary", () => {
  const dir = mkdtempSync(join(tmpdir(), "dui-proof-"));
  try {
    const { plan, report, proof } = example(30, 2);
    plan.reports = ["report.json"];
    const { campaign } = evaluate(plan, [report]);
    const put = (name: string, data: Raw) => writeFileSync(join(dir, name), JSON.stringify(data));
    const run = (...files: string[]) =>
      spawnSync(
        process.execPath,
        [
          join(import.meta.dirname, "viewer-readiness.mts"),
          join(dir, "inventory.json"),
          ...files.map((file) => "--proof=" + join(dir, file)),
        ],
        { encoding: "utf8" },
      );
    put("inventory.json", plan);
    put("report.json", report);
    const workload = { binaryHash: plan.binaryHash };
    const load = { version: 1, campaign, benchmark: proof.benchmark, workload, cases: [] };
    put("load.json", load);
    put("review.json", { version: 1, campaign, cases: proof.cases });
    const combined = run("load.json", "review.json");
    assert.equal(combined.status, 0, combined.stderr);
    assert.deepEqual(JSON.parse(combined.stdout), evaluate(plan, [report], { ...proof, campaign }));
    const partial = run("load.json");
    assert.equal(partial.status, 1);
    assert.equal(JSON.parse(partial.stdout).ready, false);
    workload.binaryHash = hash("stale");
    put("load.json", load);
    for (const files of [["load.json"], ["load.json", "review.json"]]) {
      const invalid = run(...files);
      assert.notEqual(invalid.status, 0);
      assert.match(invalid.stderr, /Workload does not match/);
      assert.equal(invalid.stdout, "");
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("legacy and incomplete cascade evidence cannot count as a clean rendering", () => {
  for (const unknownSheetCount of [undefined, null, -1, 0.5, "0", {}, 2]) {
    const { plan, report } = example();
    const { evidenceKey: _key, checksum: _checksum, reused: _reused, ...payload } = report.rows[0];
    report.rows[0] = row({ ...payload, unknownSheetCount });
    const result = evaluate(plan, [report]);
    assert.equal(result.replay.executed, 3);
    assert.equal(result.replay.withDiagnostics, 1);
    assert.deepEqual(result.cases[0].problems, [
      unknownSheetCount === 2 ? "unreadable-stylesheet" : "stylesheet-evidence-missing",
    ]);
  }
});
