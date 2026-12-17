// Release evidence is local. The inventory comes from a review of the projects,
// independently of the maps being scored. A successful replay cannot prove pixels.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import {
  knownExecutionCause,
  recordRectangleGroup,
  recordMutationGroup,
  stylesheetProblem,
  timeLimitGroup,
  recordScriptGroup,
} from "./viewer-replay.mts";

type RecordData = Record<string, any>;
type Status = "pass" | "fail" | "unmeasured";
type Check = {
  status: Status;
  actual: number | null;
  target: number;
  rule: ">=" | "<=";
  total?: number;
  passed?: number;
  missing?: number;
};
const sizes = [
  [390, 844],
  [768, 1024],
  [1440, 920],
] as const;
const hash = (value: unknown) => createHash("sha256").update(JSON.stringify(value)).digest("hex");
const digest = (v: unknown) => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const count = (v: unknown): v is number =>
  typeof v === "number" && Number.isSafeInteger(v) && v >= 0;
const number = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0;
const nonempty = (v: unknown): v is string => typeof v === "string" && !!v.trim() && v.trim() === v;
const key = (...parts: unknown[]) => JSON.stringify(parts);

function requireValue(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Error(message);
}
function unique<T>(items: T[], identity: (item: T) => string, label: string) {
  const entries = new Map<string, T>();
  for (const item of items) {
    const id = identity(item);
    requireValue(!entries.has(id), "Duplicate " + label);
    entries.set(id, item);
  }
  return entries;
}
function limit(actual: unknown, target: number, rule: Check["rule"] = ">="): Check {
  if (!number(actual)) return { status: "unmeasured", actual: null, target, rule };
  return {
    actual,
    target,
    rule,
    status: (rule === ">=" ? actual >= target : actual <= target) ? "pass" : "fail",
  };
}
function ratio(passed: number, total: number, missing: number, target: number): Check {
  const result = limit(total ? passed / total : null, target);
  // A known failure can already breach the threshold even if all gaps later pass.
  if (missing && (passed + missing) / total >= target) result.status = "unmeasured";
  return { ...result, passed, total, missing };
}
// A screen gets one vote. Any known failure wins over an unmeasured variant.
// Viewports, states and locales can add obligations but never extra votes.
class ScreenChecks {
  statuses = new Map<string, Status>();
  record(id: string, value: boolean | undefined) {
    const previous = this.statuses.get(id);
    if (previous === "fail") return;
    if (value === false) this.statuses.set(id, "fail");
    else if (value === undefined) this.statuses.set(id, "unmeasured");
    else if (!previous) this.statuses.set(id, "pass");
  }
  score(target: number) {
    const all = [...this.statuses.values()];
    return ratio(
      all.filter((x) => x === "pass").length,
      all.length,
      all.filter((x) => x === "unmeasured").length,
      target,
    );
  }
}

function peak(samples: unknown, p = 1) {
  if (!Array.isArray(samples) || !samples.length || !samples.every(number)) return null;
  return [...samples].sort((a, b) => a - b)[Math.ceil(samples.length * p) - 1];
}
const interactions = ["lazyLoad", "scroll", "stateChange"];
function checkObservation(o: RecordData) {
  for (const field of ["rendered", "localeMatched"])
    if (field in o) requireValue(typeof o[field] === "boolean", "Invalid " + field);
  for (const field of ["falseVerified", "criticalMissing"])
    if (field in o) requireValue(count(o[field]), "Invalid " + field);
  if ("ssim" in o) requireValue(number(o.ssim) && o.ssim <= 1, "Invalid SSIM");
  if ("geometryErrorsPx" in o)
    requireValue(
      Array.isArray(o.geometryErrorsPx) &&
        o.geometryErrorsPx.every((v: unknown) => v === null || number(v)),
      "Invalid geometry error",
    );
  if ("dynamic" in o)
    requireValue(
      o.dynamic &&
        typeof o.dynamic === "object" &&
        !Array.isArray(o.dynamic) &&
        Object.entries(o.dynamic).every(
          ([k, v]) => interactions.includes(k) && typeof v === "boolean",
        ),
      "Invalid dynamic observation",
    );
}

// Pixel comparison, independent observation and load measurement are
// collected separately. Never let the order of files select a winner.
export function combineProofs(parts: RecordData[]): RecordData {
  const campaign = parts[0]?.campaign;
  requireValue(digest(campaign), "Missing proof campaign");
  const cases = new Map<string, RecordData>();
  const result: RecordData = { version: 1, campaign };
  for (const part of parts) {
    requireValue(
      part?.version === 1 && part.campaign === campaign && Array.isArray(part.cases),
      "Evidence does not match this campaign",
    );
    // Timing samples and safety counts describe a single workload. A CPU
    // model and platform string cannot establish that two runs were one.
    if ("benchmark" in part || "workload" in part) {
      requireValue(!("benchmark" in result), "Multiple benchmark runs");
      requireValue(
        part.benchmark && typeof part.benchmark === "object" && !Array.isArray(part.benchmark),
        "Missing benchmark",
      );
      result.benchmark = part.benchmark;
      if ("workload" in part) result.workload = part.workload;
    }
    const rows = unique<RecordData>(part.cases, (row) => row.evidenceKey, "measurement");
    for (const [id, row] of rows) {
      requireValue(digest(id), "Invalid measurement key");
      checkObservation(row);
      requireValue("geometryErrorsPx" in row === "probes" in row, "Incomplete geometry evidence");
      const merged = cases.get(id) ?? Object.create(null);
      merged.evidenceKey = id;
      for (const [field, value] of Object.entries(row)) {
        if (field === "evidenceKey") continue;
        if (field === "dynamic") {
          const dynamic = (merged.dynamic ??= Object.create(null));
          for (const [name, observed] of Object.entries(row.dynamic)) {
            requireValue(
              !Object.hasOwn(dynamic, name),
              "Duplicate interaction observation " + name,
            );
            dynamic[name] = observed;
          }
        } else {
          requireValue(!Object.hasOwn(merged, field), "Duplicate measurement field " + field);
          merged[field] = value;
        }
      }
      cases.set(id, merged);
    }
  }
  return { ...result, cases: [...cases.values()] };
}

function stress(checks: Record<string, Check>, run: RecordData) {
  requireValue(typeof run === "object" && !Array.isArray(run), "Invalid benchmark");
  for (const [name, value] of Object.entries(run)) {
    if (["firstMapMs", "hundredScreensMs", "switchMs", "reloadMs"].includes(name))
      requireValue(peak(value) !== null, "Invalid benchmark " + name);
    else if (
      [
        "largeProjectScreens",
        "elementsOnScreen",
        "runs",
        "missedUpdates",
        "crashes",
        "sourceWrites",
        "unauthorizedRequests",
        "sensitiveDataLeaks",
        "defaultBrowserLaunches",
      ].includes(name)
    )
      requireValue(count(value), "Invalid benchmark " + name);
    else if (["normalPeakBytes", "largePeakBytes"].includes(name))
      requireValue(count(value) && value > 0, "Invalid benchmark " + name);
    else if (name === "panZoomFps") requireValue(number(value), "Invalid benchmark " + name);
    else if (name === "platform" || name === "machine")
      requireValue(nonempty(value), "Invalid benchmark " + name);
  }
  const valid = nonempty(run.machine) && nonempty(run.platform);
  const b = valid ? run : {};
  checks.firstMapMs = limit(peak(b.firstMapMs), 3000, "<=");
  checks.hundredScreensMs = limit(peak(b.hundredScreensMs), 30000, "<=");
  checks.switchMs = limit(peak(b.switchMs), 100, "<=");
  checks.reloadP95Ms = limit(peak(b.reloadMs, 0.95), 500, "<=");
  checks.missedUpdates = limit(count(b.missedUpdates) ? b.missedUpdates : null, 0, "<=");
  checks.panZoomFps = limit(b.panZoomFps, 60);
  checks.normalPeakBytes = limit(
    b.normalPeakBytes > 0 ? b.normalPeakBytes : null,
    1_000_000_000,
    "<=",
  );
  checks.largePeakBytes = limit(
    b.largePeakBytes > 0 ? b.largePeakBytes : null,
    3_000_000_000,
    "<=",
  );
  for (const [name, min] of [
    ["largeProjectScreens", 1000],
    ["elementsOnScreen", 10000],
    ["runs", 1000],
  ] as const)
    checks[name] = limit(count(b[name]) ? b[name] : null, min);
  for (const name of [
    "crashes",
    "sourceWrites",
    "unauthorizedRequests",
    "sensitiveDataLeaks",
    "defaultBrowserLaunches",
  ])
    checks[name] = limit(count(b[name]) && count(b.runs) && b.runs > 0 ? b[name] : null, 0, "<=");
}

// A case is the same build, route, locale, state and viewport. Link independently
// captured measurements to the particular replay, including its model and inputs.
function identity(row: RecordData) {
  return key(row.app, row.route, row.locale, row.state, row.width, row.height);
}
function intact(row: RecordData) {
  const { evidenceKey, checksum, reused, ...payload } = row;
  return reused === false && digest(evidenceKey) && checksum === hash([evidenceKey, payload]);
}
// Use exactly the same identity rules before and after a costly replay.
function inputDifferences(binaryHash: string, p: RecordData, source: RecordData) {
  const expected: RecordData = {
    binaryHash,
    build: p.build,
    revision: p.revision,
    modelHash: p.modelHash,
    inputEvidenceVersion: p.stylesheetCacheHash ? 2 : 1,
    inputsHash: p.inputsHash ?? null,
    inputAssetsHash: p.inputAssetsHash ?? null,
  };
  const fields = Object.keys(expected).filter((k) => source[k] !== expected[k]);
  for (const k of ["stylesheetCacheHash", "originHash", "assetPrefixHash", "sitePrefixHash"])
    if ((source[k] ?? null) !== (p[k] ?? null)) fields.push(k);
  return fields;
}

export function evaluate(plan: RecordData, reports: RecordData[], proof?: RecordData) {
  requireValue(
    plan.version === 1 &&
      digest(plan.binaryHash) &&
      Array.isArray(plan.projects) &&
      plan.projects.length,
    "Expected a pinned viewer inventory v1",
  );
  const projects: RecordData[] = plan.projects;
  unique(projects, (p) => p.app, "application");
  unique(projects, (p) => String(p.repository).toLowerCase(), "repository");
  unique(projects, (p) => p.build, "build");
  const sources = new Map<string, RecordData>();
  const recorded: RecordData[] = [];
  for (const report of reports) {
    requireValue(
      report.version === 1 && Array.isArray(report.projects) && Array.isArray(report.rows),
      "Expected viewer coverage v1",
    );
    for (const project of report.projects) {
      requireValue(!sources.has(project.app), "Duplicate project report");
      sources.set(project.app, { ...project, binaryHash: report.binaryHash });
    }
    const included = new Set(report.projects.map((project: RecordData) => project.app));
    for (const row of report.rows) {
      requireValue(included.has(row.app), "Case outside its project report");
      recorded.push(row);
    }
  }
  const rows = unique(recorded, identity, "replay case");
  const campaign = hash([plan, reports.map((report) => hash(report))]);
  if (proof)
    requireValue(
      proof.version === 1 && proof.campaign === campaign && Array.isArray(proof.cases),
      "Evidence does not match this campaign",
    );
  if (proof && "workload" in proof)
    requireValue(
      proof.workload?.binaryHash === plan.binaryHash && proof.benchmark != null,
      "Workload does not match the campaign binary and benchmark",
    );
  const measured = unique<RecordData>(proof?.cases ?? [], (r) => r.evidenceKey, "measurement");
  const checks: Record<string, Check> = {};
  const causes = new Map<string, number>();
  const groupsByScript = new Map<string, number>();
  const groupsByTime = new Map<string, number>();
  const groupsByRectangle = new Map<string, number>();
  const groupsByMutation = new Map<string, number>();
  const impact = new Map<string, { apps: Set<string>; screens: Set<string>; cases: number }>();
  const cases: RecordData[] = [];
  const byProject = [];
  const observations = {
    rendered: 0,
    notRendered: 0,
    comparedImages: 0,
    belowSsimTarget: 0,
    checkedLocales: 0,
    mismatchedLocales: 0,
  };
  const discovery = new ScreenChecks(),
    render = new ScreenChecks(),
    visual = new ScreenChecks(),
    localeChecks = new ScreenChecks();
  const languages = new Map<string, ScreenChecks>();
  const used = new Set<string>();
  const dynamics = new Map(interactions.map((name) => [name, new ScreenChecks()]));
  let executed = 0,
    unknown = 0,
    withDiagnostics = 0,
    issueCount = 0,
    criticalMissing = 0;
  let geometry = 0,
    near = 0,
    missingGeometry = 0,
    unsafe = 0,
    unknownSafety = 0;
  for (const p of projects) {
    requireValue(
      nonempty(p.app) &&
        nonempty(p.repository) &&
        /^[\w.-]+\/[\w.-]+$/.test(p.repository) &&
        digest(p.build) &&
        digest(p.modelHash) &&
        (p.stylesheetCacheHash == null || digest(p.stylesheetCacheHash)) &&
        (p.inputsHash == null || digest(p.inputsHash)) &&
        (p.inputAssetsHash == null || (digest(p.inputsHash) && digest(p.inputAssetsHash))) &&
        (p.originHash == null || digest(p.originHash)) &&
        (p.assetPrefixHash == null || digest(p.assetPrefixHash)) &&
        (p.sitePrefixHash == null || (p.assetPrefixHash == null && digest(p.sitePrefixHash))) &&
        typeof p.revision === "string" &&
        /^[a-f0-9]{40}$/.test(p.revision) &&
        Array.isArray(p.screens) &&
        p.screens.length,
      "Expected project repository, revision, build, model hash and expected screens",
    );
    const source = sources.get(p.app);
    const bound = source && inputDifferences(plan.binaryHash, p, source).length === 0;
    const inventory = new Map<string, RecordData[]>();
    if (bound)
      for (const entry of source.inventory) {
        if (!inventory.has(entry.route)) inventory.set(entry.route, []);
        inventory.get(entry.route)!.push(entry);
      }
    const projectSummary = {
      app: p.app,
      planned: 0,
      executed: 0,
      clean: 0,
      blocked: 0,
      unmeasured: 0,
    };
    byProject.push(projectSummary);
    const planned = new Set<string>();
    const mappedIds = new Map<string, string>();
    for (const screen of p.screens) {
      const { route, locale, id, probes } = screen;
      if (screen.dynamic !== undefined)
        requireValue(
          Array.isArray(screen.dynamic) &&
            screen.dynamic.every((name: string) => interactions.includes(name)) &&
            new Set(screen.dynamic).size === screen.dynamic.length,
          "Invalid dynamic scope",
        );
      if (probes !== undefined)
        requireValue(
          Array.isArray(probes) &&
            probes.length > 0 &&
            probes.every(nonempty) &&
            new Set(probes).size === probes.length,
          "Expected unique geometry probes",
        );
      requireValue(
        nonempty(id) &&
          nonempty(route) &&
          route.startsWith("/") &&
          !route.startsWith("//") &&
          nonempty(locale),
        "Expected screen ID, route and locale",
      );
      const sid = key(p.app, id);
      const language = new Intl.Locale(locale).language;
      if (!languages.has(language)) languages.set(language, new ScreenChecks());
      const matches = inventory.get(route) ?? [];
      const found =
        matches.length === 1 && nonempty(matches[0].screen) && nonempty(matches[0].component);
      discovery.record(sid, bound ? found : undefined);
      if (found) {
        const screenId = matches[0].screen;
        requireValue(
          !mappedIds.has(screenId) || mappedIds.get(screenId) === sid,
          "Mapped screen counted as multiple screens",
        );
        mappedIds.set(screenId, sid);
      }
      const times = screen.times ?? [];
      requireValue(Array.isArray(times) && times.every(count), "Invalid time states");
      for (const state of ["combined", ...times.map((t: number) => "time:" + t)])
        for (const [width, height] of sizes) {
          const labels = { app: p.app, route, locale, state, width, height };
          const k = identity(labels);
          requireValue(!planned.has(k), "Duplicate planned case");
          planned.add(k);
          const r = rows.get(k);
          const problems = new Set<string>();
          let detail: string | undefined;
          if (!bound) problems.add(source ? "unbound-project" : "missing-project");
          else if (!found) problems.add(matches.length ? "ambiguous-screen" : "missing-screen");
          else if (!r || r.execution === "untested") problems.add("untested");
          else if (
            r.build !== p.build ||
            r.screen !== matches[0].screen ||
            r.component !== matches[0].component
          )
            problems.add("mismatched-case");
          else if (r.execution !== "executed") {
            problems.add(r.reason ?? r.execution);
            if (r.execution === "blocked") {
              detail = knownExecutionCause(r.executionCause);
              recordMutationGroup(groupsByMutation, r);
              recordRectangleGroup(groupsByRectangle, r);
              if (r.reason === "execution-input-missing")
                recordScriptGroup(groupsByScript, detail, r.scriptBlockers);
            }
          } else if (!intact(r)) problems.add(r.reused ? "reused" : "unbound-case");
          const eligible = r && problems.size === 0;
          const missing =
            !bound ||
            (found &&
              (!r ||
                r.execution === "untested" ||
                problems.has("mismatched-case") ||
                (r.execution === "executed" && !eligible)));
          if (missing) unknown++;
          if (eligible) {
            executed++;
            if (
              r.expectationMatch !== "matched" ||
              !r.expectations?.some((v: string) =>
                ["heading", "headings", "links", "controls"].includes(v),
              )
            )
              problems.add("missing-screen-proof");
            if (
              r.localeMatch !== "matched" ||
              r.stateMatch !== "matched" ||
              r.content !== "observed"
            )
              problems.add("unverified-content");
            if (!Array.isArray(r.blockers)) problems.add("missing-diagnostics");
            else for (const reason of r.blockers) problems.add(reason);
            const styleProblem = stylesheetProblem(r.unknownSheetCount);
            if (styleProblem) problems.add(styleProblem);
            if (r.mockedResources !== false)
              problems.add(
                r.mockedResources === true ? "mocked-resource" : "resource-evidence-missing",
              );
            const timeGroup = timeLimitGroup(r);
            if (timeGroup) groupsByTime.set(timeGroup, (groupsByTime.get(timeGroup) ?? 0) + 1);
            if (timeGroup === "missing") problems.add("time-evidence-missing");
            if (r.truncatedStates === true) problems.add("truncated-states");
          }
          if (eligible && problems.size) withDiagnostics++;
          const observation = eligible ? measured.get(r.evidenceKey) : undefined;
          const clean = Boolean(eligible) && !problems.size;
          if (eligible) {
            requireValue(!used.has(r.evidenceKey), "Duplicate replay evidence");
            used.add(r.evidenceKey);
          }
          const o = observation ?? {};
          checkObservation(o);
          projectSummary.planned++;
          if (eligible) projectSummary.executed++;
          else if (missing) projectSummary.unmeasured++;
          else projectSummary.blocked++;
          if (clean) projectSummary.clean++;
          // These are independent observations, never inferred from a
          // blocked execution, a language tag in the plan or a missing pair.
          if (o.rendered === false) observations.notRendered++;
          if (o.rendered === true) {
            observations.rendered++;
            if (number(o.ssim)) {
              observations.comparedImages++;
              if (o.ssim < 0.95) observations.belowSsimTarget++;
            }
            if (typeof o.localeMatched === "boolean") {
              observations.checkedLocales++;
              if (!o.localeMatched) observations.mismatchedLocales++;
            }
          }
          // A replay diagnostic is not evidence of a missing pixel. Keep
          // uncertain cases unmeasured unless an independent check failed.
          const failedCase = (!missing && !eligible) || o.rendered === false;
          const observed = o.rendered === true;
          render.record(sid, failedCase ? false : observed && clean ? true : undefined);
          visual.record(
            sid,
            failedCase
              ? false
              : observed && number(o.ssim) && o.ssim <= 1
                ? o.ssim >= 0.95
                : undefined,
          );
          const matched =
            failedCase || o.localeMatched === false || (eligible && r.localeMatch === "mismatch")
              ? false
              : observed && o.localeMatched === true && clean
                ? true
                : undefined;
          localeChecks.record(sid, matched);
          languages.get(language)!.record(sid, matched);
          if (count(o.criticalMissing)) issueCount += o.criticalMissing;
          else criticalMissing++;
          if (count(o.falseVerified)) unsafe += o.falseVerified;
          else unknownSafety++;
          if (probes && (o.geometryErrorsPx !== undefined || o.probes !== undefined))
            requireValue(
              Array.isArray(o.geometryErrorsPx) &&
                o.geometryErrorsPx.length === probes.length &&
                JSON.stringify(o.probes) === JSON.stringify(probes),
              "Geometry probes differ from the inventory",
            );
          // The inventory fixes the denominator before measurements exist.
          // A measured missing element is a failure. An absent measurement is unknown.
          geometry += probes?.length ?? 1;
          if (!probes) missingGeometry++;
          else if (!failedCase) {
            if (!o.geometryErrorsPx) missingGeometry += probes.length;
            else
              for (const error of o.geometryErrorsPx) {
                if (error === null || error > 4) continue;
                if (observed) near++;
                else missingGeometry++;
              }
          }
          for (const [name, results] of dynamics) {
            if (screen.dynamic === undefined) results.record(k, undefined);
            else if (screen.dynamic.includes(name)) {
              const ok = o.dynamic?.[name];
              results.record(
                k,
                failedCase || ok === false
                  ? false
                  : clean && observed && ok === true
                    ? true
                    : undefined,
              );
            }
          }
          // Keep the original case totals. Only refine the diagnosis for a bound
          // blocked replay, never for a stale row or an unrecognized payload.
          for (const reason of problems) {
            causes.set(reason, (causes.get(reason) ?? 0) + 1);
            const label = detail ? "execution:" + detail : reason;
            const group = impact.get(label) ?? {
              apps: new Set<string>(),
              screens: new Set<string>(),
              cases: 0,
            };
            group.apps.add(p.app);
            group.screens.add(sid);
            group.cases++;
            impact.set(label, group);
          }
          cases.push({
            ...labels,
            ...(probes ? { probes } : {}),
            ...(screen.dynamic ? { dynamic: screen.dynamic } : {}),
            problems: [...problems].sort(),
            evidenceKey: eligible ? r.evidenceKey : null,
          });
        }
    }
  }
  for (const id of measured.keys()) requireValue(used.has(id), "Unbound measurement");
  const n = cases.length;
  checks.projects = limit(projects.length, 30);
  checks.discovery = discovery.score(0.99);
  checks.rendering = render.score(0.99);
  checks.geometry = ratio(near, geometry, missingGeometry, 0.98);
  checks.visual = visual.score(0.95);
  checks.localization = localeChecks.score(0.99);
  const languageScores = [...languages.values()].map((v) => v.score(0.99));
  const verified = languageScores.filter((v) => v.status === "pass").length;
  checks.locales = limit(verified, 2);
  if (verified < 2 && languageScores.filter((v) => v.status !== "fail").length >= 2)
    checks.locales.status = "unmeasured";
  checks.criticalMissing = limit(criticalMissing && !issueCount ? null : issueCount, 0, "<=");
  checks.falseVerified = limit(unknownSafety && !unsafe ? null : unsafe, 0, "<=");
  for (const [name, results] of dynamics) checks[name] = results.score(1);
  stress(checks, proof?.benchmark ?? {});
  const failed = Object.keys(checks).filter((k) => checks[k].status === "fail");
  const unmeasured = Object.keys(checks).filter((k) => checks[k].status === "unmeasured");
  return {
    version: 1,
    campaign,
    ready: !failed.length && !unmeasured.length && !unknown,
    failed,
    unmeasured,
    checks,
    observations,
    replay: {
      byProject,
      screens: discovery.statuses.size,
      scriptGroups: Object.fromEntries([...groupsByScript].sort()),
      mutationGroups: Object.fromEntries([...groupsByMutation].sort()),
      timeGroups: Object.fromEntries([...groupsByTime].sort()),
      rectangleGroups: Object.fromEntries([...groupsByRectangle].sort()),
      impact: [...impact]
        .map(([reason, group]) => ({
          reason,
          apps: [...group.apps].sort(),
          screens: group.screens.size,
          cases: group.cases,
        }))
        .sort(
          (a, b) =>
            b.apps.length - a.apps.length ||
            b.screens - a.screens ||
            b.cases - a.cases ||
            (a.reason < b.reason ? -1 : a.reason > b.reason ? 1 : 0),
        ),
      planned: n,
      executed,
      withDiagnostics,
      unmeasured: unknown,
      failed: n - executed - unknown,
      causes: Object.fromEntries([...causes].sort()),
    },
    cases,
  };
}

// Use the scorer's inventory validation and exact case expansion without
// opening reports. Never issue a campaign digest or decision for a plan.
export function preflight(plan: RecordData) {
  const { checks, cases, replay } = evaluate(plan, []);
  const languages = new Set<string>();
  const missing = [];
  const applicable = new Map(interactions.map((name) => [name, 0]));
  let missingProbes = 0;
  let missingDynamic = 0;
  for (const project of plan.projects) {
    for (const screen of project.screens) {
      const { id, route, locale, probes, dynamic } = screen;
      languages.add(new Intl.Locale(locale).language);
      if (!probes || !dynamic) {
        missing.push({
          app: project.app,
          id,
          route,
          locale,
          missingProbes: !probes,
          missingDynamic: !dynamic,
        });
      }
    }
  }
  for (const item of cases) {
    if (!item.probes) missingProbes++;
    if (!item.dynamic) missingDynamic++;
    for (const name of item.dynamic ?? []) {
      applicable.set(name, (applicable.get(name) ?? 0) + 1);
    }
  }
  const gaps = [];
  if (checks.projects.status !== "pass") gaps.push("projects");
  if (languages.size < checks.locales.target) gaps.push("languages");
  if (missingProbes) gaps.push("probes");
  if (missingDynamic) gaps.push("dynamic");
  for (const [name, n] of applicable) if (!n) gaps.push(name);
  return {
    version: 1,
    scopeComplete: gaps.length === 0,
    gaps,
    projects: plan.projects.length,
    minimumProjects: checks.projects.target,
    screens: replay.screens,
    languages: [...languages].sort(),
    minimumLanguages: checks.locales.target,
    plannedCases: cases.length,
    casesWithoutProbes: missingProbes,
    casesWithoutDynamicScope: missingDynamic,
    applicableCases: Object.fromEntries(applicable),
    missing,
  };
}

// Inspect local artifacts only. Never treat this as actual execution or
// consume a prior report. Unknown screens remain in the independent plan.
export function compareInputs(plan: RecordData, inventories: RecordData[]) {
  const expected = new Map<string, RecordData>(plan.projects.map((p: RecordData) => [p.app, p]));
  const actual = unique<RecordData>(
    inventories.flatMap((i) =>
      i.projects.map((p: RecordData) => ({ ...p, binaryHash: i.binaryHash })),
    ),
    (p) => p.app,
    "application",
  );
  const rows = unique<RecordData>(
    inventories.flatMap((i) => i.rows),
    identity,
    "planned input",
  );
  const mismatches = [];
  for (const app of new Set([...expected.keys(), ...actual.keys()])) {
    const p = expected.get(app),
      source = actual.get(app);
    const fields = !p
      ? ["unexpectedProject"]
      : !source
        ? ["missingProject"]
        : inputDifferences(plan.binaryHash, p, source);
    if (fields.length) mismatches.push({ app, fields });
  }
  const { cases } = evaluate(plan, []);
  const missingCases = cases
    .filter((c) => !rows.has(identity(c)))
    .map(({ app, route, locale, state, width, height }) => ({
      app,
      route,
      locale,
      state,
      width,
      height,
    }));
  return {
    inputsMatch: mismatches.length === 0 && missingCases.length === 0,
    mismatches,
    missingCases,
  };
}

// Limit execution to independently planned cases. Retain every discovered
// screen and dependency for route, link and build checks. A blocked case is
// still a row and never gets replaced by a runnable neighbour.
export async function collectPlanned(
  plan: RecordData,
  specs: string[],
  jobs = 1,
  execute?: typeof import("./viewer-replay.mts").replay,
) {
  const { collect, summarize } = await import("./viewer-coverage.mts");
  const { cases } = evaluate(plan, []);
  const selected = new Set(cases.map(identity));
  const match = (inventories: RecordData[]) => {
    const check = compareInputs(plan, inventories);
    if (!check.inputsMatch)
      throw Error("Coverage does not match inventory. Run --preflight for mismatches.");
  };
  const inputs = [];
  for (const spec of specs) inputs.push(await collect(spec, { jobs, planOnly: true }));
  match(inputs);
  inputs.length = 0;
  const projects = [],
    rows = [];
  for (const spec of specs) {
    const report = await collect(
      spec,
      { jobs, selectedCase: (r) => selected.has(identity(r)) },
      execute,
    );
    if (report.binaryHash !== plan.binaryHash) throw Error("Viewer binary changed after preflight");
    projects.push(...report.projects);
    rows.push(...report.rows);
  }
  const report = { version: 1, binaryHash: plan.binaryHash, projects, rows };
  match([report]);
  return { ...report, summary: summarize(rows, projects) };
}

if (import.meta.main) {
  const [spec, ...args] = process.argv.slice(2);
  if (!spec)
    throw new Error(
      "Usage: node scripts/viewer-readiness.mts INVENTORY.json [--preflight [--coverage=SPEC.json ...] | --collect --coverage=SPEC.json ... [--jobs=1|2|3] | --proof=MEASUREMENTS.json ...]",
    );
  const read = (p: string) => JSON.parse(readFileSync(p, "utf8"));
  const plan = read(spec);
  if (args[0] === "--collect") {
    const jobs = args.filter((a) => a.startsWith("--jobs="));
    const specs = args
      .filter((a) => /^--coverage=.+/.test(a))
      .map((a) => resolve(a.slice("--coverage=".length)));
    requireValue(
      jobs.length <= 1 &&
        jobs.every((arg) => /^--jobs=[123]$/.test(arg)) &&
        specs.length > 0 &&
        args.length === 1 + jobs.length + specs.length,
      "Expected --collect --coverage=SPEC.json ... [--jobs=1|2|3]",
    );
    const result = await collectPlanned(plan, specs, Number(jobs[0]?.slice(7) ?? 1));
    console.log(JSON.stringify(result));
  } else if (
    args[0] === "--preflight" &&
    args.slice(1).every((arg) => /^--coverage=.+/.test(arg))
  ) {
    const scope = preflight(plan);
    let inputs;
    if (args.length > 1) {
      const { collect } = await import("./viewer-coverage.mts");
      const inventories = [];
      for (const option of args.slice(1))
        inventories.push(
          await collect(resolve(option.slice("--coverage=".length)), { planOnly: true }),
        );
      inputs = compareInputs(plan, inventories);
    }
    console.log(JSON.stringify({ ...scope, ...inputs }, null, 2));
    if (!scope.scopeComplete || inputs?.inputsMatch === false) process.exitCode = 1;
  } else {
    requireValue(
      args.every((a) => /^--proof=.+/.test(a)),
      "Invalid arguments",
    );
    const reports = plan.reports.map((p: string) => read(resolve(dirname(spec), p)));
    const parts = args.map((arg) => read(arg.slice("--proof=".length)));
    const proof = parts.length > 1 ? combineProofs(parts) : parts[0];
    const result = evaluate(plan, reports, proof);
    console.log(JSON.stringify(result, null, 2));
    if (!result.ready) process.exitCode = 1;
  }
}
