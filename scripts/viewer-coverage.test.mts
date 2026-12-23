import { collectPlanned, evaluate } from "./viewer-readiness.mts";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  symlinkSync,
  realpathSync,
  mkdtempSync,
  mkdirSync,
  writeFileSync,
  rmSync,
  readFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { assess, collect, inputEvidence, plan, summarize } from "./viewer-coverage.mts";
import {
  digest,
  executionCause,
  scriptBlockers,
  replay,
  replayArgs,
  runtimeResourceBudget,
  stylesheetSnapshot,
} from "./viewer-replay.mts";

const app = { id: "sample", map: "map.json", language: "en" };
const page = {
  id: "a",
  component: "root",
  route: "/ko/start",
  location: { file: "src/a", line: 1 },
};
const cells = [{ path: page.route, locale: "ko" }];
const [item] = plan(
  {
    ...app,
    expect: {
      [page.route]: {
        locale: "ko",
        heading: "시작",
        links: ["/en/next"],
        controls: ["button"],
        source: "src/a",
      },
    },
  },
  [page],
  cells,
  [[390, 844]],
);
const paths = new Set([page.route, "/en/next"]);
const start = "https://dui.local/ko/start";
const details = {
  input: { baseUrl: start, width: 390, height: 844, root: "build" },
  location: { href: start },
  settled: true,
  completedWithoutFatalError: true,
  settle: { virtualTime: 500 },
  timeStates: {
    selection: null,
    selectionError: null,
    offered: [{ timeMs: 500 }],
    bounds: { maxStates: 8, horizonMs: 10000 },
    capped: false,
    beyondHorizon: false,
  },
  tree: {
    kind: "element",
    tag: "html",
    attributes: { lang: "ko" },
    children: [
      { tag: "h1", children: [{ kind: "text", value: "시작" }] },
      { tag: "a", attributes: { href: "../en/next" } },
      { tag: "a", attributes: { href: "https://other.invalid/en/next" } },
      { tag: "button" },
    ],
  },
  network: { answered: [], failed: [], pending: [] },
  stylesheets: [],
  measurementReads: { count: 0, nonFiniteAnswers: { count: 0 }, pendingResizes: 0 },
};
const raw = {
  job: item.job,
  component: "root",
  status: "executed",
  expanded: true,
  unknownSheetCount: 0,
  details,
};
function row(change: Record<string, unknown> = {}, config = item): Record<string, any> {
  return assess(
    config,
    { ...raw, job: config.job, details: { ...details, ...change } },
    paths,
    "build",
  );
}

test("declared network and stylesheet answers cannot verify the unmodified screen", () => {
  const local = { source: "local-file", type: "fetch" };
  const sheet = { kind: "link", source: "local-file" };
  const network = { ...details.network, answered: [local] };
  const direct = row({ network, stylesheets: [sheet] });
  assert.equal(direct.mockedResources, false);
  assert.equal(direct.stateMatch, "matched");
  for (const input of [
    {
      network: { ...network, answered: [{ ...local, provenance: "mock", url: "private-marker" }] },
    },
    {
      network: {
        ...network,
        answered: [{ source: "declared", type: "img", body: "private-marker" }],
      },
    },
    { stylesheets: [{ ...sheet, source: "declared-resource", cssText: "private-marker" }] },
  ]) {
    const result = row(input);
    assert.equal(result.mockedResources, true);
    assert.equal(result.stateMatch, "unverified");
    assert.ok(result.blockers.includes("mocked-resource"));
    assert.ok(!JSON.stringify(result).includes("private-marker"));
  }
  for (const answered of [undefined, {}, [null], [{}]]) {
    const result = row({ network: { ...network, answered } });
    assert.equal(result.mockedResources, null);
    assert.ok(result.blockers.includes("resource-evidence-missing"));
  }
});

test("session retries retain only aggregate evidence and never prove the default state", () => {
  const session = {
    state: "private-profile",
    source: "declared",
    keys: { storage: ["private-key"] },
    mockValues: [{ value: "private-value" }],
  };
  for (const fields of [
    { authenticatedSession: session },
    { metrics: { authenticatedSession: session } },
  ]) {
    const result = row(fields);
    assert.equal(result.execution, "executed");
    assert.equal(result.authentication, "untested");
    assert.equal(result.stateMatch, "unverified");
    assert.deepEqual(result.sessionEvidence, { source: "declared", mocked: true });
    assert.ok(result.blockers.includes("mocked-session"));
    assert.doesNotMatch(JSON.stringify(result), /private-/);
  }
  const unknown = row({ authenticatedSession: { source: "private-profile" } });
  assert.deepEqual(unknown.sessionEvidence, { source: "unknown", mocked: null });
  assert.ok(unknown.blockers.includes("session-unverified"));
  assert.equal(row().stateMatch, "matched");
  assert.equal(row().sessionEvidence, undefined);
});

test("route inventory distinguishes missing, dynamic and conflicting evidence", () => {
  const cases = plan(
    { ...app, expect: { "/absent": {} } },
    [
      page,
      page,
      { ...page, route: "/:id" },
      { ...page, route: undefined, routeTemplate: "/*other" },
    ],
    cells,
    [[390, 844]],
  );
  assert.deepEqual(
    cases.map((c) => c.blocked),
    ["ambiguous-route", "unbound-route", "unbound-route", "missing-route"],
  );
  assert.equal(cases[0].source, undefined);
  assert.equal(
    plan(app, [page], [...cells, { path: page.route, locale: "en" }], [[390, 844]])[0].blocked,
    "ambiguous-locale",
  );
  assert.equal(assess(item, undefined, paths, "build").execution, "untested");
});

test("exact replay locale inputs never create routes or derive from expectations", () => {
  const selected = {
    ...app,
    routeLocales: { "/ko/": "ko-KR", "/absent": "fr" },
    expect: { "/ko/": { locale: "ja" }, "/ko": { locale: "de" } },
  };
  const pages = [
    { ...page, route: "/ko/" },
    { ...page, id: "b", route: "/ko" },
  ];
  const run = (tags: string[]) =>
    plan(
      selected,
      pages,
      tags.map((locale) => ({ path: "/ko/", locale })),
      [[390, 844]],
    );
  const jobs = run([]);
  assert.deepEqual(
    jobs.map((c) => [c.job.route, c.job.locale]),
    [
      ["/ko/", "ko-KR"],
      ["/ko", "en"],
    ],
  );
  assert.equal(jobs[0].expected.locale, "ja");
  assert.equal(run(["ko-kr"])[0].blocked, undefined);
  assert.equal(run(["en"])[0].blocked, "ambiguous-locale");
  assert.equal(run(["ko-KR", "en"])[0].blocked, "ambiguous-locale");
});

test("replay language bindings reject malformed paths and tags", () => {
  for (const routeLocales of [
    null,
    [],
    "en",
    { "/": 3 },
    { "/": "ko_KR" },
    { "/": "" },
    ...[
      "",
      "x",
      "//host",
      "/x//",
      "/./x",
      "/a/../b",
      "/:id",
      "/[id]",
      "/a?b",
      "/x#y",
      "/a%2Fb",
      "/" + "x".repeat(2048),
    ].map((x) => ({ [x]: "en" })),
  ]) {
    assert.throws(
      () =>
        plan(
          { ...app, routeLocales: routeLocales as Record<string, string> },
          [page],
          [],
          [[390, 844]],
        ),
      /routeLocales/,
    );
  }
});

test("read-only replay binds language, source, navigation and visible DOM evidence independently", () => {
  const observed = row();
  assert.equal(observed.expectationMatch, "matched");
  assert.equal(row({}, { ...item, source: "different" }).expectationMatch, "unmet");
  assert.equal(row({ settled: false }).expectationMatch, "unknown");
  assert.equal(row({}, { ...item, expected: {} }).expectationMatch, "unspecified");
  assert.deepEqual(observed.links, ["/en/next"]);
  assert.equal(observed.unmappedLinks, 1);
  assert.equal(observed.sourceMatch, "matched");
  assert.equal(observed.localeMatch, "matched");
  assert.deepEqual(observed.blockers, []);
  for (const k of ["interaction", "authentication", "pixels"])
    assert.equal(observed[k], "untested");
  assert.ok(!JSON.stringify(observed).includes("시작"));
  assert.ok(!JSON.stringify(observed).includes("other.invalid"));
  assert.equal(row({}, { ...item, source: "different" }).sourceMatch, "mismatch");
  assert.equal(row({ tree: { ...details.tree, attributes: {} } }).localeMatch, "unknown");
  assert.equal(
    row({ tree: { ...details.tree, attributes: { lang: "en" } } }).localeMatch,
    "mismatch",
  );
});

test("static fallbacks, wrong builds, redirects and missing dependencies never pass", () => {
  for (const status of ["execution-failed", "unsupported", "timeout", "missing-dependency"]) {
    const result = assess(item, { ...raw, status }, paths, "build");
    assert.notEqual(result.execution, "executed");
    assert.equal(result.content, "unknown");
  }
  assert.equal(assess(item, raw, paths, "other").execution, "blocked");
  assert.equal(
    assess(item, { ...raw, job: { ...item.job, width: 1440 } }, paths, "build").execution,
    "blocked",
  );
  for (const href of [
    start + "?next=1",
    start + "#account",
    "https://other.invalid/ko/start",
    "https://dui.local/login",
  ]) {
    assert.equal(row({ location: { href } }).reason, "different-destination");
  }
  assert.equal(row({ uncaughtErrors: [{}] }).execution, "blocked");
  assert.equal(row({ settled: false }).execution, "blocked");
  const resource = row({ network: { failed: [{ type: "fetch", url: "private" }], pending: [] } });
  assert.ok(resource.blockers.includes("resource-unavailable:fetch"));
  assert.ok(!JSON.stringify(resource).includes("private"));
});

test("hash routes require observed router mode and an unchanged destination", () => {
  const href = "https://dui.local/#/ko/start";
  const data = { location: { href }, input: { ...details.input, baseUrl: href } };
  assert.equal(row(data).execution, "blocked");
  assert.equal(row({ ...data, routing: { observedMode: "hash" } }).execution, "executed");
  assert.equal(
    row({ ...data, routing: { observedMode: "hash" }, location: { href: href + "/other" } })
      .execution,
    "blocked",
  );
});

test("hidden text, script, fallback image and hidden controls cannot prove page content", () => {
  const text = { kind: "text", value: "private" };
  const empty = row({
    tree: {
      children: [
        { tag: "img" },
        { tag: "script", children: [text] },
        { tag: "input", attributes: { type: "hidden" } },
        { tag: "section", attributes: { hidden: "" }, children: [text] },
      ],
    },
  });
  assert.equal(empty.content, "unknown");
  for (const reason of ["heading-mismatch", "missing-link", "missing-control"])
    assert.ok(empty.blockers.includes(reason));
});

test("distinguish time limits and refuse missing or contradictory schedule evidence", () => {
  const time = details.timeStates;
  const full = Array.from({ length: 8 }, (_, i) => ({ timeMs: 500 + i }));
  const rows = [
    row(),
    row({ timeStates: { ...time, beyondHorizon: true } }),
    row({ timeStates: { ...time, offered: full, capped: true } }),
    row({ timeStates: { ...time, offered: full, capped: true, beyondHorizon: true } }),
  ];
  assert.deepEqual(summarize(rows).timeGroups, { count: 1, horizon: 1, "count+horizon": 1 });
  for (const patch of [
    { offered: [] },
    { offered: {} },
    { offered: [null] },
    { capped: undefined },
    { beyondHorizon: 0 },
    { bounds: { maxStates: 9, horizonMs: 10000 } },
    { offered: [{ timeMs: 501 }] },
    { offered: [{ timeMs: 500 }, { timeMs: 10501 }] },
    { offered: [...full, { timeMs: 508 }] },
    { offered: [...full, { timeMs: 507 }] },
    { capped: true },
  ]) {
    const result = row({ timeStates: { ...time, ...patch } });
    assert.ok(result.blockers.includes("time-evidence-missing"));
    assert.equal(result.stateMatch, "unverified");
  }
  const selected = { ...item, job: { ...item.job, timeMs: 10500 } };
  const selection = { timeMs: 10500 };
  assert.equal(row({ timeStates: { ...time, selection } }, selected).stateMatch, "unverified");
  assert.equal(
    row({ timeStates: { ...time, selection, offered: [...time.offered, selection] } }, selected)
      .stateMatch,
    "matched",
  );
});

test("explicit time is not interchangeable with combined evidence", () => {
  const selected = { ...item, job: { ...item.job, timeMs: 500 } };
  assert.equal(row({}, selected).reason, "state-mismatch");
  const timeStates = { selection: { timeMs: 500 }, offered: [{ timeMs: 500 }], capped: true };
  assert.equal(row({ timeStates }).reason, "state-mismatch");
  assert.equal(row({ timeStates }, selected).truncatedStates, true);
  const args = replayArgs("source-model.json", selected.job);
  assert.deepEqual(args.slice(-2), ["--execute-time-ms", "500"]);
  assert.ok(!args.includes("--capture"));
});

test("first invalid sizing write uses the preceding settled target, never an invented cause", () => {
  const reads = {
    count: 2,
    reads: [
      { api: "offsetWidth", xpath: "wrong" },
      {
        api: "offsetHeight",
        xpath: "other",
        settledXpath: "target",
        xpathAbsentFromSettledModel: true,
      },
    ],
    nonFiniteDimensions: {
      writes: [{ afterRead: 2, precedingNonFiniteRead: 2, property: "--height" }],
    },
    nonFiniteAnswers: { count: 1 },
  };
  const layoutBridge = {
    converged: true,
    rounds: [
      {
        unresolvedMeasurementEvidence: [
          { xpath: "target", blockingBoxes: [{ reason: "display" }, { reason: "display" }] },
        ],
      },
    ],
  };
  const a = row({ measurementReads: reads, layoutBridge });
  assert.deepEqual(a.layout.causes, ["display"]);
  assert.equal(a.layout.precedingRead.api, "offsetHeight");
  assert.equal(a.layout.precedingRead.moved, true);
  assert.equal(a.layout.precedingRead.missingAtSettle, false);
  assert.ok(a.blockers.includes("layout-read-unknown"));
  const b = row({ measurementReads: { ...reads, reads: [] }, layoutBridge });
  assert.deepEqual(b.layout.causes, []);
  assert.equal(b.layout.precedingRead, null);
  const summary = summarize([
    { ...a, app: "a" },
    { ...a, app: "a", width: 1440 },
    { ...a, app: "b" },
  ]);
  assert.deepEqual(
    summary.blockers.find((x) => x.reason === "display"),
    { reason: "display", apps: ["a", "b"], flows: 2, cases: 3 },
  );
});

test("matching content is a lead only for different routes in the same build, state, language and viewport", () => {
  const a = { ...row(), app: "one", build: "first" };
  const b = { ...a, route: "/b" };
  assert.equal(summarize([a, b]).repeatedContent.length, 1);
  for (const diff of [
    { build: "other" },
    { width: 1440 },
    { state: "time:50" },
    { locale: "en" },
    { app: "two" },
    { route: page.route },
  ]) {
    assert.equal(summarize([a, { ...b, ...diff }]).repeatedContent.length, 0);
  }
});

test("a focused replay keeps the other view untested and preserves the input archive", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-read-only-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const build = join(root, "browserless-next");
  mkdirSync(build);
  writeFileSync(join(build, "index.html"), "fixture");
  const put = (name: string, data: unknown) =>
    writeFileSync(join(root, name), JSON.stringify(data));
  put("map.json", { output: root, cells });
  put("source-model.json", {
    screens: [page, { ...page, id: "b", route: "/other" }],
    components: [
      {
        id: "root",
        root: { kind: "instance", component: "child" },
        slots: [{ kind: "local", id: "toggle" }],
      },
    ],
  });
  put("spec.json", { apps: [{ ...app, build: digest(build) }], viewports: [[390, 844]] });
  const before = digest(root);
  let calls = 0;
  const result = await collect(
    join(root, "spec.json"),
    { route: page.route },
    async (_, model, job) => {
      calls++;
      assert.equal(job.locale, "ko");
      assert.ok(readFileSync(model).length);
      return {
        ...raw,
        job,
        failure: undefined,
        verification: undefined,
        elapsedMs: 1,
        details: { ...details, input: { ...details.input, root: build } },
      };
    },
  );
  assert.equal(calls, 1);
  assert.equal(result.summary.counts.untested, 1);
  assert.deepEqual(result.projects[0].inventory[0].instances, ["child"]);
  assert.equal(digest(root), before);
  writeFileSync(join(build, "index.html"), "changed");
  await assert.rejects(collect(join(root, "spec.json")), /digest mismatch/);
  rmSync(build, { recursive: true, force: true });
  await assert.rejects(collect(join(root, "spec.json")), /digest mismatch/);
});

test("document scroll counters preserve repeated unknowns beyond the selected sample", () => {
  const viewportScrollReads = { width: 36, height: 36, unknownWidth: 36, unknownHeight: 0 };
  const measurementReads = {
    count: 72,
    truncated: 71,
    reads: [{ api: "scrollHeight", status: "known" }],
    nonFiniteAnswers: { count: 36 },
    viewportScrollReads,
  };
  const result = row({ measurementReads });
  assert.deepEqual(result.layout.viewportScrollReads, viewportScrollReads);
  assert.ok(result.blockers.includes("layout-read-unknown"));
  assert.equal(row({ measurementReads: { count: 0 } }).layout.viewportScrollReads, null);
});

test("an earlier write cannot inherit a later read or a stale settled box", () => {
  const first = {
    nonFiniteDimensions: { writes: [{ property: "--width", afterRead: 0 }] },
    nonFiniteAnswers: { first: { readIndex: 1 } },
    reads: [{ api: "offsetWidth", xpath: "same" }],
  };
  const last = {
    ...first,
    nonFiniteDimensions: {
      writes: [{ property: "--width", afterRead: 1, precedingNonFiniteRead: 1 }],
    },
    reads: [{ api: "offsetWidth", xpath: "same", xpathAbsentFromSettledModel: true }],
  };
  const evidence = [{ xpath: "same", reasons: ["stale"] }];
  const rounds = [first, last].map((measurementReads, i) => ({
    round: i + 1,
    measurementReads,
    unresolvedMeasurementEvidence: evidence,
  }));
  const result = row({ measurementReads: last, layoutBridge: { rounds } });
  assert.equal(result.layout.writeHistory[0].precedingRead, null);
  assert.equal(result.layout.writeHistory[1].precedingRead.missingAtSettle, true);
  assert.deepEqual(result.layout.causes, []);
});

test("an incomplete resource and a missing method stay distinct from a route mismatch", () => {
  const failed = assess(
    item,
    { ...raw, status: "execution-failed", failure: "cpu-time" },
    paths,
    "build",
  );
  assert.equal("reason" in failed && failed.reason, "cpu-time");
  const missing = assess(
    item,
    {
      ...raw,
      status: "execution-failed",
      details: { failure: { error: { message: "node.scrollTo is not a function" } } },
    },
    paths,
    "build",
  );
  assert.equal("reason" in missing && missing.reason, "missing-method:scrollTo");
});

test("CLI execution causes stay bounded, independent of untrusted script paths", () => {
  const prefix = "execution-input-missing: static document script evidence is unsupported: ";
  const reason =
    prefix +
    "script src is outside the document origin: https://example.invalid/private; " +
    prefix +
    "an import map makes the module graph unproven";
  const ordered = {
    primaryScriptBlocker: "script-order",
    scriptBlockers: ["script-file", "script-order"],
  };
  assert.equal(executionCause(prefix + "updated diagnostic", ordered), "script-order");
  assert.equal(executionCause("unrelated " + reason, ordered), undefined);
  for (const invalid of [
    { ...ordered, primaryScriptBlocker: "script-origin" },
    { ...ordered, primaryScriptBlocker: "unsafe", scriptBlockers: ["unsafe"] },
    { ...ordered, scriptBlockers: ["script-order", "script-order"] },
    { primaryScriptBlocker: "script-order" },
  ]) {
    assert.equal(executionCause(reason, invalid), undefined);
  }
  assert.equal(executionCause(reason), "script-origin");
  assert.equal(
    executionCause(
      "execution-input-missing: the offline document script package could not be verified",
    ),
    "script-origin",
  );
  for (const scope of ["same-origin document", "document"]) {
    assert.equal(
      executionCause(`execution-input-missing: a ${scope} script could not be executed`),
      "script-execution",
    );
  }
  assert.equal(executionCause("unrelated " + reason), undefined);
  assert.equal(executionCause(null), undefined);
  assert.equal(
    executionCause(
      "execution-input-missing: static document script evidence is unavailable: cannot parse HTML document completely",
    ),
    "incomplete-html",
  );
  assert.equal(executionCause(prefix + "script src /private: missing"), "script-file");
  assert.equal(
    executionCause(
      prefix + "an asynchronous or deferred classic script has no proven execution order",
    ),
    "script-order",
  );
  assert.equal(
    executionCause(
      "execution-input-missing: the server-rendered shell has no serialized boot-data contract",
    ),
    "missing-boot-data",
  );
  assert.equal(
    executionCause(
      "execution-proof-missing: document scripts did not only mutate the shipped markup",
    ),
    "unproven-document-mutation",
  );
  assert.equal(
    executionCause("execution-proof-missing: shadow tree omitted from the selected document"),
    "shadow-tree-omitted",
  );
  assert.equal(
    executionCause("execution-input-missing: runtime document additions have unresolved resources"),
    "runtime-leaf-resources",
  );
  const result = assess(
    item,
    {
      ...raw,
      status: "execution-failed",
      failure: "execution-input-missing",
      executionCause: executionCause(reason),
      scriptBlockers: ["script-origin", "script-file"],
    },
    paths,
    "build",
  );
  assert.equal(result.execution, "blocked");
  assert.equal("reason" in result && result.reason, "execution-input-missing");
  const rows = [390, 768, 1440].map((width) => ({ ...result, app: "sample", width }));
  const summary = summarize([...rows, { ...rows[0], executionCause: "private" }]);
  assert.deepEqual(
    summary.blockers.find((b) => b.reason === "execution:script-origin"),
    { reason: "execution:script-origin", apps: ["sample"], flows: 1, cases: 3 },
  );
  assert.deepEqual(summary.scriptGroups, { "script-file+script-origin": 3 });
  for (const invalid of [
    undefined,
    "script-origin",
    ["script-file"],
    ["script-origin", "script-origin"],
    ["script-origin", "private"],
  ]) {
    assert.equal(scriptBlockers("script-origin", invalid), undefined);
  }
  assert.ok(!JSON.stringify([result, summary]).includes("private"));
});

test("only structured loader evidence distinguishes missing entries and imports", () => {
  const reason = "execution-module-error: Error: module not found: /private (from entry)";
  const code = "execution-module-error";
  const phase = "module-load";
  const evidence = { code, error: { phase, missingModule: "entry", message: reason } };
  assert.equal(executionCause(reason), undefined);
  for (const bad of [
    null,
    {},
    { code, error: null },
    { code, error: { phase } },
    { code, error: { missingModule: "entry" } },
    { code, error: { phase, missingModule: "private" } },
    { ...evidence, code: "execution-runtime-error" },
  ])
    assert.equal(executionCause(reason, bad), undefined);
  assert.equal(executionCause("execution-runtime-error: " + reason, evidence), undefined);
  const runtime = "execution-runtime-error";
  assert.equal(
    executionCause(runtime + ": rejected import", {
      code: runtime,
      error: { phase, missingModule: "dependency" },
    }),
    "missing-module-dependency",
  );
  assert.equal(executionCause(runtime + ": failed", { ...evidence, code: runtime }), undefined);
  const rows = (["entry", "dependency"] as const).map((role) => {
    const cause = executionCause(reason, {
      code,
      error: { ...evidence.error, missingModule: role },
    });
    assert.equal(cause, "missing-module-" + role);
    const result = assess(
      item,
      { ...raw, status: "execution-failed", failure: code, executionCause: cause },
      paths,
      "build",
    );
    assert.equal(result.execution, "blocked");
    assert.equal("reason" in result && result.reason, code);
    return result;
  });
  const summary = summarize(rows);
  for (const role of ["entry", "dependency"]) {
    assert.equal(
      summary.blockers.find((b) => b.reason === "execution:missing-module-" + role)?.cases,
      1,
    );
  }
  assert.ok(!JSON.stringify([rows, summary]).includes("private"));
});

test("only declared expectations count, independently of execution and layout", () => {
  const wrong = row(
    {},
    { ...item, expected: { heading: "Other", controls: ["form"], links: ["/unseen"] } },
  );
  assert.equal(wrong.execution, "executed");
  assert.equal(wrong.expectationMatch, "unmet");
  assert.deepEqual(wrong.blockers, ["heading-mismatch", "missing-control", "missing-link"]);
  const uncertain = row({ measurementReads: { count: 1, nonFiniteAnswers: { count: 1 } } });
  assert.equal(uncertain.expectationMatch, "matched");
  assert.ok(uncertain.blockers.includes("layout-read-unknown"));
  const rows = [wrong, uncertain, row({ settled: false }), row({}, { ...item, expected: {} })];
  assert.deepEqual(summarize(rows).expectations, {
    matched: 1,
    unmet: 1,
    unknown: 1,
    unspecified: 1,
  });
});

test("a separate build is explicitly selected and misspelled expectations fail before replay", async (t) => {
  const args = replayArgs("model", item.job, "/build");
  assert.deepEqual(args.slice(args.indexOf("--execute-root"), args.indexOf("--execute-root") + 2), [
    "--execute-root",
    "/build",
  ]);
  assert.ok(!replayArgs("model", item.job).includes("--execute-root"));
  const dir = mkdtempSync(join(tmpdir(), "viewer-spec-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = join(dir, "spec.json");
  for (const bad of [
    { headings: "Title" },
    { headings: [] },
    { headings: ["A", "  "] },
    { headings: ["A", 4] },
    { heading: "A", headings: ["A"] },
    { controls: [] },
    { controlsByViewport: {} },
    { controlsByViewport: { "390x884": ["button"] } },
    { controlsByViewport: { "390x844": [] } },
    { controlsByViewport: { "390x844": "input" } },
    { controlsByViewport: { "390x844": [" "] } },
    { controlsByViewport: { "390x844": [23] } },
    { links: "/start" },
    { locale: " " },
  ]) {
    writeFileSync(file, JSON.stringify({ apps: [{ ...app, expect: { "/start": bad } }] }));
    await assert.rejects(collect(file), /Invalid viewer expectation/);
  }
});

test("unresolved scroll requests and unverified movement independently exclude geometry", () => {
  for (const [signal, reason] of [
    [{ unresolvedScrolls: 1 }, "unresolved-scroll"],
    [{ elementScrollMoved: true }, "unverified-scroll-offset"],
  ] as const) {
    const result = row({ measurementReads: { ...details.measurementReads, ...signal } });
    assert.equal(result.execution, "executed");
    assert.ok(result.blockers.includes(reason));
    assert.ok(result.blockers.includes("layout-read-unknown"));
  }
});

test("selected intersection gaps count once even beyond the read sample", () => {
  const intersections = {
    checks: 2048,
    targets: 24,
    unknownChecks: 512,
    unknownTargets: 12,
    mixedTargets: 10,
    unknownByReason: { root: 2, target: 509, margin: 1 },
    liveLayout: { attemptLimit: 5, layoutLimit: 30, skippedSerialization: 3 },
  };
  const observed = row({
    measurementReads: {
      ...details.measurementReads,
      count: 2048,
      truncated: 1024,
      reads: [{ api: "IntersectionObserver", status: "known" }],
      intersections,
    },
  });
  assert.equal(observed.execution, "executed");
  assert.equal(observed.expectationMatch, "matched");
  assert.equal(observed.pixels, "untested");
  assert.deepEqual(observed.layout.intersections, intersections);
  assert.deepEqual(observed.blockers, [
    "intersection-attempt-limit",
    "intersection-layout-limit",
    "intersection-unknown",
  ]);
  const summary = summarize([observed]);
  assert.equal(summary.projects[0].withBlockers, 1);
  assert.ok(summary.blockers.every((b) => b.cases === 1));
});

test("earlier intersection gaps do not override selected evidence or invent a budget failure", () => {
  const layoutBridge = {
    converged: true,
    rounds: [{ measurementReads: { intersections: { unknownChecks: 2 } } }],
  };
  const selected = (unknownChecks: number) =>
    row({
      layoutBridge,
      measurementReads: { ...details.measurementReads, intersections: { unknownChecks } },
    });
  assert.deepEqual(selected(1).blockers, ["intersection-unknown"]);
  assert.deepEqual(selected(0).blockers, []);
  assert.equal(row({ layoutBridge }).layout.intersections, null);
  assert.deepEqual(row({ layoutBridge }).blockers, []);
});

test("pending resizes keep first proof failures separate from numeric reads and live invalidation", () => {
  const pending = { api: "ResizeObserver", status: "unknown", xpath: "old" };
  const moved = { ...pending, settledXpath: "new", xpathAbsentFromSettledModel: true };
  const layoutBridge = {
    converged: true,
    rounds: [
      { unresolvedMeasurementEvidence: [{ xpath: "old", reasons: ["stale"] }] },
      {
        unresolvedMeasurementEvidence: [
          {
            xpath: "new",
            reasons: ["container-type"],
            blockingBoxes: [{ reason: "alphabetical" }],
          },
          { xpath: "old", reasons: ["display is unresolved"] },
        ],
      },
    ],
  };
  const a = row({
    layoutBridge,
    measurementReads: {
      pendingResizes: 9,
      nonFiniteAnswers: { count: 0 },
      reads: [
        moved,
        moved,
        pending,
        { ...pending, settledXpath: null },
        { ...pending, deliveryTime: true, pendingReason: "delivery-invalidated" },
        { ...pending, deliveryTime: true },
        { ...pending, xpath: "absent" },
        { ...pending, status: "known" },
        { ...pending, api: "offsetWidth" },
      ],
    },
  });
  assert.deepEqual(a.layout.pendingResizeGroups, [
    { reason: "container-type", count: 2 },
    { reason: "display is unresolved", count: 1 },
    { reason: "missing-target", count: 1 },
    { reason: "delivery-invalidated", count: 1 },
    { reason: "delivery-unproven", count: 1 },
    { reason: "geometry-unproven", count: 1 },
    { reason: "unrecorded", count: 2 },
  ]);
  assert.equal(a.layout.precedingRead, null);
  assert.deepEqual(a.layout.causes, []);
  assert.ok(a.blockers.includes("layout-read-unknown"));
  assert.equal(summarize([a]).blockers.find((b) => b.reason === "resize:container-type")?.cases, 1);
});

test("live resize limits stay distinct from stale, missing and unknown evidence", () => {
  const pending = { api: "ResizeObserver", status: "unknown", xpath: "box", deliveryTime: true };
  const limits = [
    "delivery-registration-limit",
    "delivery-element-limit",
    "delivery-html-limit",
    "delivery-byte-limit",
  ];
  const reads = [
    ...limits.map((pendingReason) => ({ ...pending, pendingReason })),
    { ...pending, settledXpath: null, pendingReason: limits[0] },
    { ...pending, pendingReason: "future-reason" },
    { ...pending, deliveryTime: false, pendingReason: limits[1] },
  ];
  const result = row({ measurementReads: { pendingResizes: reads.length, reads } });
  assert.deepEqual(result.layout.pendingResizeGroups, [
    ...limits.map((reason) => ({ reason, count: 1 })),
    { reason: "missing-target", count: 1 },
    { reason: "delivery-unproven", count: 1 },
    { reason: "geometry-unproven", count: 1 },
  ]);
});

test("per-project evidence keeps successful exits, source-only checks and missed screens separate", () => {
  const sourceOnly = row({}, { ...item, expected: { source: "src/a" } });
  const failing = row({}, { ...item, expected: { heading: "Missing" } });
  const rows = [
    { ...sourceOnly, app: "a", elapsedMs: 9 },
    { ...failing, app: "a", reused: true, elapsedMs: 15 },
    { ...row(), app: "b", elapsedMs: 2 },
    { ...assess(item, undefined, paths, "build"), app: "b" },
  ];
  const summary = summarize(rows);
  assert.equal(summary.freshElapsedMs, 11);
  assert.deepEqual(summary.projects[0], {
    app: "a",
    routes: 1,
    planned: 2,
    executed: 2,
    untested: 0,
    blocked: 0,
    unsupported: 0,
    reused: 1,
    missingScreenChecks: 1,
    matchedScreenChecks: 0,
    withBlockers: 1,
    truncatedStates: 0,
  });
  assert.equal(summary.projects[1].untested, 1);
  assert.equal(summary.projects[1].matchedScreenChecks, 1);
  assert.equal(summarize([], [{ app: "empty" }]).projects[0].planned, 0);
});

test("a mounted site must run in the mapped application directory, even for identical builds", async (t) => {
  const base = mkdtempSync(join(tmpdir(), "mounted-site-"));
  t.after(() => rmSync(base, { recursive: true, force: true }));
  const put = (file: string, data: unknown) =>
    writeFileSync(join(base, file), JSON.stringify(data));
  const spec = join(base, "spec.json");
  const site = { ...app, root: "project/site", sitePrefix: "/manual/" };
  const snapshot = { projectRoot: join(base, "project"), app: "site" };
  for (const dir of ["project/site", "copy"]) {
    mkdirSync(join(base, dir), { recursive: true });
    put(dir + "/index.html", "same bytes");
  }
  put("map.json", { output: base, cells, snapshot });
  put("source-model.json", { screens: [page], components: [{ id: "root", root: {} }] });
  put("spec.json", { apps: [site] });
  let calls = 0;
  const execute: Parameters<typeof collect>[2] = async (_, _model, job) => {
    calls++;
    put("snapshot.json", { projectRoot: join(base, "copy") });
    return { ...raw, job, elapsedMs: 1, verification: undefined, failure: undefined };
  };
  const mismatch = /^Error: Site prefix requires the mapped application root: sample$/;
  await assert.rejects(collect(spec, { planOnly: true }), mismatch);
  symlinkSync(join(base, "copy"), join(base, "project/alias"), "dir");
  for (const app of ["../copy", "alias", 42, "/site", "site\\child"]) {
    put("snapshot.json", { ...snapshot, app });
    put("spec.json", { apps: [{ ...site, root: "copy" }] });
    await assert.rejects(collect(spec, {}, execute), mismatch);
  }
  put("snapshot.json", snapshot);
  await assert.rejects(collect(spec, { planOnly: true }), mismatch);
  await assert.rejects(collect(spec, {}, execute), mismatch);
  assert.equal(calls, 0);
  put("spec.json", { apps: [{ ...app, root: "copy", assetPrefix: "/assets/" }] });
  await collect(spec, { planOnly: true });
  put("spec.json", { apps: [site] });
  put("snapshot.json", { ...snapshot, app: "site/" });
  const planned = await collect(spec, { planOnly: true });
  assert.equal(planned.rows.length, 2);
  assert.ok(!JSON.stringify(planned).includes(base));
  put("snapshot.json", { projectRoot: join(base, "project/site"), app: "." });
  await collect(spec, { planOnly: true });
  await assert.rejects(collect(spec, {}, execute), mismatch);
  assert.ok(calls > 0);
});

test("bounded workers retain plan order, invalidate changed evidence and never fill filtered cases", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-reuse-"));
  const original = process.env.DUI_BIN;
  t.after(() => {
    if (original === undefined) delete process.env.DUI_BIN;
    else process.env.DUI_BIN = original;
    rmSync(root, { recursive: true, force: true });
  });
  const file = join(root, "spec.json"),
    reuse = join(root, "previous.json"),
    binary = join(root, "bin");
  process.env.DUI_BIN = binary;
  const put = (name: string, data: unknown) =>
    writeFileSync(join(root, name), JSON.stringify(data));
  const build = join(root, "browserless-next");
  mkdirSync(build);
  put("bin", 1);
  put("browserless-next/index.html", "build");
  put("asset-a.ttf", "font");
  put("snapshot.json", {});
  put("photo.bin", "image");
  put("inputs.json", { privateValue: "never serialize", assets: { photo: { file: "photo.bin" } } });
  put("map.json", { output: root, cells });
  put("source-model.json", { screens: [page], components: [{ id: "root", root: {} }] });
  const project = {
    ...app,
    inputs: "inputs.json",
    origin: "https://dui.local",
    expect: { [page.route]: { heading: "시작" } },
  };
  put("spec.json", { apps: [project] });
  let calls = 0,
    busy = 0,
    peak = 0;
  const execute: Parameters<typeof collect>[2] = async (_, model, job, _root, environment) => {
    assert.equal(model, join(root, "source-model.json"));
    assert.equal(environment?.inputs, join(realpathSync(root), "inputs.json"));
    const args = replayArgs(model, job, undefined, environment);
    assert.equal(args[args.indexOf("--execute-base-url") + 1], start);
    assert.equal(args[args.indexOf("--inputs") + 1], environment?.inputs);
    calls++;
    peak = Math.max(peak, ++busy);
    if (job.width === 390) await new Promise((done) => setTimeout(done, 15));
    busy--;
    return {
      ...raw,
      job,
      elapsedMs: 7,
      verification: undefined,
      failure: undefined,
      details: {
        ...details,
        input: { ...details.input, root: build, width: job.width, height: job.height },
      },
    };
  };
  const planned = await collect(file, { planOnly: true }, execute);
  assert.equal(calls, 0);
  assert.ok(
    planned.rows.length > 0 &&
      planned.rows.every((r) => r.execution === "untested" && !r.evidenceKey),
  );
  const first = await collect(file, { jobs: 2 }, execute);
  assert.deepEqual(planned.projects, first.projects);
  assert.equal(planned.binaryHash, first.binaryHash);
  assert.equal(peak, 2);
  assert.deepEqual(
    first.rows.map((r) => r.width),
    [390, 1440],
  );
  assert.equal(first.summary.projects[0].matchedScreenChecks, 2);
  assert.ok(!JSON.stringify(first).includes("never serialize"));
  put("previous.json", first);
  const second = await collect(file, { reuse }, execute);
  assert.equal(calls, 2);
  assert.equal(second.summary.projects[0].reused, 2);
  assert.equal(second.summary.freshElapsedMs, 0);
  const { entry, cache, metadata } = cssFixture(root);
  put("spec.json", { apps: [{ ...project, stylesheetCache: "private-sheets" }] });
  const pinned = await collect(file, { reuse }, execute);
  assert.equal(pinned.projects[0].inputEvidenceVersion, 2);
  assert.equal(pinned.projects[0].stylesheetCacheHash, digest(cache));
  assert.doesNotMatch(JSON.stringify(pinned), /private-sheets|private-selector|styles.invalid/);
  assert.equal(pinned.summary.projects[0].reused, 0);
  put("previous.json", pinned);
  assert.equal((await collect(file, { reuse }, execute)).summary.projects[0].reused, 2);
  writeFileSync(entry, JSON.stringify({ ...metadata, fetchedAt: "2026-12-01T00:00:00Z" }));
  assert.equal((await collect(file, { reuse }, execute)).summary.projects[0].reused, 0);
  await assert.rejects(
    collect(file, {}, async (...args) => {
      writeFileSync(entry, JSON.stringify(metadata));
      return execute(...args);
    }),
    /Replay inputs changed/,
  );
  put("spec.json", { apps: [project] });
  first.rows[0].textNodes = 123;
  put("previous.json", first);
  assert.equal((await collect(file, { reuse }, execute)).summary.projects[0].reused, 1);
  put("previous.json", second);
  put("spec.json", { apps: [project, { ...project, id: "another" }] });
  const focused = await collect(file, { reuse, app: "another" }, execute);
  assert.equal(focused.summary.projects[0].untested, 2);
  assert.equal(focused.summary.projects[0].reused, 0);
  put("spec.json", { apps: [project] });
  for (const name of [
    "bin",
    "asset-a.ttf",
    "inputs.json",
    "photo.bin",
    "browserless-next/index.html",
    "snapshot.json",
    "source-model.json",
    "spec.json",
  ]) {
    const path = join(root, name);
    const before = readFileSync(path);
    if (name === "spec.json")
      put(name, { apps: [{ ...project, expect: { [page.route]: { heading: "New" } } }] });
    else writeFileSync(path, Buffer.concat([before, Buffer.from(" ")]));
    const changed = await collect(file, { reuse }, execute);
    assert.equal(changed.summary.projects[0].reused, 0, name);
    writeFileSync(path, before);
  }
  await assert.rejects(collect(file, { jobs: 4 }, execute), /jobs/);
  put("spec.json", { apps: [{ ...project, assetPrefix: "/site/v1/" }] });
  const mismatch = await collect(file, { reuse }, execute);
  assert.equal(mismatch.summary.projects[0].reused, 0);
  assert.ok(mismatch.rows.every((row) => row.reason === "asset-prefix-mismatch"));
  const mounted = await collect(file, { reuse }, async (...args) => {
    const result = await execute(...args);
    const prefix = args[4]?.assetPrefix;
    assert.equal(prefix, "/site/v1/");
    const argv = replayArgs(args[1], args[2], args[3], args[4]);
    assert.equal(argv[argv.indexOf("--execute-asset-prefix") + 1], prefix);
    result.details.input.assetPrefix = prefix;
    return result;
  });
  assert.equal(mounted.summary.projects[0].matchedScreenChecks, 2);
  assert.match(mounted.projects[0].assetPrefixHash, /^[a-f0-9]{64}$/);
  assert.ok(!JSON.stringify(mounted).includes("/site/v1/"));
  put("spec.json", { apps: [{ ...project, assetPrefix: "/site/../" }] });
  await assert.rejects(collect(file, {}, execute), /asset prefix/);
  put("spec.json", { apps: [{ ...project, origin: "https://user:pass@dui.local" }] });
  await assert.rejects(collect(file, {}, execute), /origin/);
});

test("real replay isolates writes next to the model and omits inherited app secrets", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "dui-isolation-"));
  const original = process.env.VIEWER_TEST_SECRET;
  t.after(() => {
    rmSync(root, { recursive: true, force: true });
    if (original === undefined) delete process.env.VIEWER_TEST_SECRET;
    else process.env.VIEWER_TEST_SECRET = original;
  });
  process.env.VIEWER_TEST_SECRET = "must not reach the subprocess";
  const model = join(root, "source-model.json");
  const binary = join(root, "probe");
  const build = join(root, "browserless-next");
  mkdirSync(build);
  writeFileSync(join(build, "shell.html"), "fixture");
  writeFileSync(model, "{}");
  writeFileSync(join(root, "snapshot.json"), "{}");
  writeFileSync(join(root, "asset-a.ttf"), "font");
  writeFileSync(
    binary,
    `#!/bin/sh
set -eu
if printenv VIEWER_TEST_SECRET >/dev/null; then exit 1; fi
test "$DUI_OFFLINE" = 1
test "$2" = "$HOME/source-model.json"
test -f "$HOME/snapshot.json"
test -f "$HOME/browserless-next/shell.html"
test -f "$HOME/asset-a.ttf"
echo changed > "$HOME/asset-a.ttf"
echo derived > "$HOME/asset-derived.ttf"
echo '{"execution":{"status":"executed"}}'
`,
    { mode: 0o755 },
  );
  const before = digest(root);
  const result = await replay(binary, model, item.job);
  assert.equal(result.status, "executed");
  assert.equal(digest(root), before);
});

test("published input digests follow automatic selection and explicit precedence", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-input-proof-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const put = (name: string, data: unknown) =>
    writeFileSync(join(root, name), JSON.stringify(data));
  mkdirSync(join(root, "browserless-next"));
  put("browserless-next/index.html", "app");
  put("map.json", { output: root, cells });
  put("source-model.json", { screens: [page], components: [{ id: "root", root: {} }] });
  put("spec.json", { apps: [app] });
  const file = join(root, "spec.json");
  const sibling = join(root, "source-inputs.json");
  const seen = new Set<string | undefined>();
  const skip: Parameters<typeof collect>[2] = async (_, _model, job, _root, environment) => {
    seen.add(environment?.inputs);
    return { job, elapsedMs: 0, status: "failed", details: null };
  };
  const absent = await collect(file, {}, skip);
  assert.equal(absent.projects[0].inputsHash, null);
  assert.deepEqual([...seen], [undefined]);
  put("private-photo.bin", "private-content");
  put("source-inputs.json", {
    assets: {
      photo: { file: "private-photo.bin" },
      inline: { value: "not a file", file: "absent" },
    },
  });
  seen.clear();
  const implicit = await collect(file, {}, skip);
  assert.deepEqual([...seen], [sibling]);
  assert.equal(implicit.projects[0].inputEvidenceVersion, 1);
  const before = inputEvidence(sibling);
  assert.match(before.inputsHash!, /^[a-f0-9]{64}$/);
  assert.match(before.inputAssetsHash!, /^[a-f0-9]{64}$/);
  assert.equal(implicit.projects[0].inputsHash, before.inputsHash);
  assert.equal(implicit.projects[0].inputAssetsHash, before.inputAssetsHash);
  assert.doesNotMatch(JSON.stringify(implicit), /private-photo|private-content/);
  put("private-photo.bin", "replaced");
  const changed = await collect(file, {}, skip);
  assert.equal(changed.projects[0].inputsHash, before.inputsHash);
  assert.notEqual(changed.projects[0].inputAssetsHash, before.inputAssetsHash);
  await assert.rejects(
    collect(file, {}, async (_, _model, job) => {
      put("private-photo.bin", "during replay");
      return { job, elapsedMs: 0, status: "failed", details: null };
    }),
    /inputs changed/,
  );
  put("override.json", { assets: {} });
  put("spec.json", { apps: [{ ...app, inputs: "override.json" }] });
  seen.clear();
  const explicit = await collect(file, {}, skip);
  const override = realpathSync(join(root, "override.json"));
  assert.deepEqual([...seen], [override]);
  assert.equal(explicit.projects[0].inputsHash, inputEvidence(override).inputsHash);
  assert.equal(explicit.projects[0].inputAssetsHash, null);
  put("spec.json", { apps: [app] });
  rmSync(sibling);
  await assert.rejects(
    collect(file, {}, async (_, _model, job) => {
      put("source-inputs.json", {});
      return { job, elapsedMs: 0, status: "failed", details: null };
    }),
    /inputs changed/,
  );
});

test("input bundles have portable content identities and reject links escaping the bundle", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-asset-proof-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const bundle = (name: string) => {
    const path = join(root, name);
    mkdirSync(path);
    writeFileSync(join(path, "blob"), "same");
    const input = join(path, "inputs.json");
    writeFileSync(input, JSON.stringify({ assets: { a: { file: "blob" } } }));
    return input;
  };
  const a = bundle("one"),
    b = bundle("two");
  assert.deepEqual(inputEvidence(a), inputEvidence(b));
  const blob = join(root, "two", "blob");
  rmSync(blob);
  symlinkSync(join(root, "one", "blob"), blob);
  assert.throws(() => inputEvidence(b), /inside its archive/);
});

test("ordered headings preserve inline boundaries, order and duplicates without leaking text", () => {
  const text = (value: string) => ({ kind: "text", value });
  const first = {
    tag: "h1",
    children: [text("Re"), { tag: "em", children: [text("play")] }, text("  now")],
  };
  const next = { tag: "h1", children: [text("Next")] };
  const hidden = { ...next, attributes: { hidden: "" } };
  const tree = { ...details.tree, children: [first, hidden, next, next] };
  const check = (headings: string[]) => row({ tree }, { ...item, expected: { headings } });
  const matched = check(["Replay now", "Next", "Next"]);
  assert.equal(matched.expectationMatch, "matched");
  assert.equal(summarize([matched]).projects[0].matchedScreenChecks, 1);
  assert.ok(!JSON.stringify(matched).includes("Replay now"));
  assert.equal(
    row({ tree }, { ...item, expected: { heading: "Next" } }).expectationMatch,
    "matched",
  );
  for (const expected of [
    ["Replay nowNextNext"],
    ["Replay now", "Next"],
    ["Next", "Replay now", "Next"],
    ["Replay now", "Next", "Next", "Next"],
  ]) {
    assert.deepEqual(check(expected).blockers, ["heading-mismatch"]);
  }
});

test("a mounted document requires a proven public route and scopes same-origin links", () => {
  const sitePrefix = "/app/v1/";
  const baseUrl = "https://dui.local/app/v1/ko/start";
  const routing = {
    retainedMappedRoute: page.route,
    documentBinding: { matched: true },
    observedMode: "path",
  };
  const deployed = {
    input: { ...details.input, baseUrl, sitePrefix, assetPrefix: sitePrefix },
    location: { href: baseUrl },
    settledUrl: baseUrl,
    routing,
  };
  assert.equal(row(deployed).expectationMatch, "matched");
  for (const patch of [
    { routing: {} },
    { routing: { ...routing, retainedMappedRoute: "/other" } },
    { routing: { ...routing, observedMode: "hash" } },
    { location: { href: start } },
    { settledUrl: start },
    { input: { ...deployed.input, assetPrefix: "/other/" } },
  ])
    assert.equal(row({ ...deployed, ...patch }).reason, "different-destination");
  const args = replayArgs("model", item.job, "/build", { sitePrefix });
  assert.equal(args[args.indexOf("--execute-site-prefix") + 1], sitePrefix);
  assert.ok(!args.includes("--execute-asset-prefix"));
});

function cssFixture(root: string) {
  const cache = join(root, "private-sheets");
  mkdirSync(cache);
  mkdirSync(join(cache, "blobs"));
  mkdirSync(join(cache, "entries"));
  const hash = (value: string) => createHash("sha256").update(value).digest("hex");
  const url = "https://styles.invalid/private.css";
  const entry = join(cache, "entries", hash("remote-resource-v1\n" + url) + ".json");
  const css = ".private-selector { display: flex; }";
  const sha256 = hash(css);
  const blob = join(cache, "blobs", sha256);
  const metadata = { url, version: 1, status: 200, contentType: "text/css; charset=utf-8", sha256 };
  writeFileSync(entry, JSON.stringify(metadata));
  writeFileSync(blob, css);
  return { cache, metadata, entry, css, blob };
}

test("offline stylesheet evidence is private, byte-bound and isolated per replay", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-css-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache, blob, metadata, css } = cssFixture(root);
  const stylesheetCache = stylesheetSnapshot(cache);
  assert.equal(stylesheetCache.hash, digest(cache));
  const binary = join(root, "probe");
  const model = join(root, "source-model.json");
  writeFileSync(model, "{}");
  writeFileSync(
    binary,
    `#!/bin/sh
set -eu
test "$DUI_OFFLINE" = 1
test "$DUI_REMOTE_CACHE" = "$HOME/stylesheet-cache"
file="$DUI_REMOTE_CACHE/blobs/${metadata.sha256}"
test "$(cat "$file")" = '${css}'
echo changed > "$file"
echo '{"execution":{"status":"executed"}}'
`,
    { mode: 0o755 },
  );
  writeFileSync(blob, "new input");
  for (const result of await Promise.all(
    [1, 2].map(() => replay(binary, model, item.job, root, { stylesheetCache })),
  ))
    assert.equal(result.status, "executed");
  assert.equal(readFileSync(blob, "utf8"), "new input");
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
});

function archivedFont(cache: string, url: string, data: Buffer, changes = {}) {
  const sha256 = createHash("sha256").update(data).digest("hex");
  const blob = join(cache, "blobs", sha256);
  const name = createHash("sha256")
    .update("remote-resource-v1\n" + url)
    .digest("hex");
  const entry = join(cache, "entries", name + ".json");
  writeFileSync(blob, data);
  writeFileSync(
    entry,
    JSON.stringify({
      version: 1,
      url,
      finalUrl: url,
      status: 200,
      accessControlAllowOrigin: "*",
      bytes: data.length,
      sha256,
      contentType: "font/woff2",
      ...changes,
    }),
  );
  return { blob, entry };
}

test("offline fonts bind the campaign and each staged copy retains the reviewed bytes", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-font-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache, entry, blob } = cssFixture(root);
  const before = stylesheetSnapshot(cache);
  const data = Buffer.alloc(48);
  data.write("wOF2");
  const font = archivedFont(cache, "https://static.invalid/type.woff2", data);
  const snapshot = stylesheetSnapshot(cache);
  assert.notEqual(before.hash, snapshot.hash);
  assert.equal(snapshot.hash, digest(cache));
  writeFileSync(font.blob, "changed");
  const staged = snapshot.stage(root);
  assert.equal(digest(staged), snapshot.hash);
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  writeFileSync(font.blob, data);
  rmSync(entry);
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  rmSync(blob);
  // A cache the loader filled without any remote stylesheet is still a whole cache.
  assert.equal(stylesheetSnapshot(cache).hash, digest(cache));
});

test("offline font records require matching signatures, URL, origin policy and response size", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-font-evidence-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache } = cssFixture(root);
  const data = Buffer.alloc(48);
  data.write("wOF2");
  const url = "https://static.invalid/font.woff2";
  for (const [address, changes] of [
    [url, { contentType: "font/woff" }],
    [url, { bytes: 1 }],
    [url, { accessControlAllowOrigin: null }],
    [url, { finalUrl: "https://other.invalid/font.woff2" }],
    ["http://static.invalid/f", {}],
    ["https://editor@static.invalid/f", {}],
    ["https://static.invalid/f#part", {}],
  ] as const) {
    const { entry } = archivedFont(cache, address, data, changes);
    assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
    rmSync(entry);
  }
  archivedFont(cache, url, data);
  archivedFont(cache, url + "?alias", data, { contentType: "text/css" });
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
});

test("each font URL consumes its budget even when URLs share a blob", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-font-alias-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache } = cssFixture(root);
  const data = Buffer.alloc(4 * 1024 * 1024);
  data.write("wOF2");
  for (let n = 0; n < 6; n++) archivedFont(cache, "https://static.invalid/f" + n, data);
  assert.equal(stylesheetSnapshot(cache).hash, digest(cache));
  archivedFont(cache, "https://static.invalid/overflow", data);
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
});

test("reject malformed, unrelated, symlinked or oversized stylesheet responses", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-css-invalid-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache, entry, blob, metadata } = cssFixture(root);
  const reject = () => assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  for (const changes of [
    { version: 0 },
    { status: 404 },
    { contentType: "application/javascript" },
    { url: "https://other.invalid/" },
    { sha256: "../unrelated" },
  ]) {
    writeFileSync(entry, JSON.stringify({ ...metadata, ...changes }));
    reject();
  }
  writeFileSync(entry, JSON.stringify(metadata));
  writeFileSync(join(cache, "blobs", "unrelated"), "unused");
  reject();
  rmSync(join(cache, "blobs", "unrelated"));
  writeFileSync(blob, Buffer.alloc(1024 * 1024 + 1));
  reject();
  rmSync(blob);
  reject();
  symlinkSync(entry, blob);
  reject();
});

test("an expectation cannot replace the planned locale, and inline text preserves word boundaries", () => {
  const tree = { ...details.tree, attributes: { lang: "en" } };
  assert.equal(row({ tree }, { ...item, expected: { locale: "en" } }).localeMatch, "mismatch");
  const split = {
    ...details.tree,
    children: [
      {
        tag: "h1",
        children: [
          { kind: "text", value: "시" },
          { tag: "span", children: [{ kind: "text", value: "작" }] },
        ],
      },
    ],
  };
  for (const expected of [{ heading: "시작" }, { headings: ["시작"] }])
    assert.equal(row({ tree: split }, { ...item, expected }).expectationMatch, "matched");
});

function arrival(href: string, mode: string, extra: Record<string, unknown> = {}, failed = false) {
  return assess(
    item,
    {
      ...raw,
      ...(failed
        ? { status: "execution-failed", failure: "execution-proof-missing", expanded: false }
        : {}),
      details: {
        ...details,
        location: { href },
        settledUrl: href,
        routing: { observedMode: mode },
        ...extra,
      },
    },
    paths,
    "build",
    { ...app, expect: { "/en/next": {}, "/dashboard/": {} } },
  ) as Record<string, any>;
}

test("a path change before failed root proof preserves only reviewed navigation evidence", () => {
  const r = arrival("https://dui.local/dashboard", "path", {}, true);
  assert.deepEqual(r.observedNavigation, {
    mode: "path",
    reviewedRoute: "/dashboard/",
    match: "trailing-slash-difference",
    documentLanguage: "ko",
  });
  assert.equal(r.execution, "blocked");
  assert.equal(r.reason, "execution-proof-missing");
  assert.equal(r.localeMatch, "unknown");
  assert.deepEqual(r.links, []);
});

test("a hash navigation is a candidate only on the same document", () => {
  const r = arrival(start + "#/en/next", "hash");
  assert.equal(r.observedNavigation.match, "exact");
  assert.equal(r.observedNavigation.reviewedRoute, "/en/next");
  assert.equal(r.reason, "different-destination");
  assert.equal(r.execution, "blocked");
  assert.equal(arrival("https://dui.local/other#/en/next", "hash").observedNavigation, undefined);
  assert.equal(arrival(start + "#/en/next", "unresolved").observedNavigation, undefined);
});

test("guards, literal strings and conflicting snapshots cannot promote a reviewed route", () => {
  const guarded = arrival("https://dui.local/login/private-code", "path");
  assert.equal(guarded.observedNavigation.match, "unlisted");
  assert.equal(guarded.observedNavigation.reviewedRoute, null);
  assert.ok(!JSON.stringify(guarded).includes("private-code"));
  const end = "https://dui.local/en/next";
  for (const r of [
    arrival(start, "path", {
      tree: { ...details.tree, children: [{ kind: "text", value: "/en/next" }] },
    }),
    arrival(end + "?token=private", "path"),
    arrival("https://external.invalid/en/next", "path"),
    arrival(end, "path", { settledUrl: start }),
    arrival(end, "path", { settled: false }),
    arrival(end, "path", { input: { ...details.input, width: 100 } }),
    arrival(end, "path", { timeStates: { selection: { timeMs: 10 } } }),
    arrival(end, "path", { moduleError: { message: "bad" } }),
  ])
    assert.equal(r.observedNavigation, undefined);
});

test("planned collection prunes extra work without erasing discovery or missing routes", async (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-planned-"));
  const old = process.env.DUI_BIN;
  process.env.DUI_BIN = process.execPath;
  t.after(() => {
    if (old === undefined) delete process.env.DUI_BIN;
    else process.env.DUI_BIN = old;
    rmSync(root, { recursive: true, force: true });
  });
  const put = (name: string, data: unknown) =>
    writeFileSync(join(root, name), JSON.stringify(data));
  mkdirSync(join(root, "browserless-next"));
  put("browserless-next/index.html", "app");
  const revision = "b".repeat(40);
  put("map.json", { output: root, cells, snapshot: { commit: revision } });
  put("source-model.json", {
    screens: [page, { ...page, id: "other", route: "/extra" }],
    components: [{ id: "root", root: {} }],
  });
  put("spec.json", {
    viewports: [
      [390, 844],
      [768, 1024],
      [1440, 920],
    ],
    apps: [{ ...app, times: [0, 100], expect: { "/absent": { source: "src/missing" } } }],
  });
  const spec = join(root, "spec.json");
  const hashFile = (name: string) => createHash("sha256").update(readFileSync(name)).digest("hex");
  const project = {
    app: app.id,
    repository: "test/sample",
    revision,
    build: digest(join(root, "browserless-next")),
    modelHash: hashFile(join(root, "source-model.json")),
    screens: [
      { id: "first", route: page.route, locale: "ko", times: [0] },
      { id: "missing", route: "/absent", locale: "en" },
    ],
  };
  const inventory = { version: 1, binaryHash: hashFile(process.execPath), projects: [project] };
  const seen: string[] = [];
  const run: Parameters<typeof collect>[2] = async (_, _model, job) => {
    seen.push([job.route, job.locale, job.width, job.timeMs ?? "combined"].join(" "));
    return { job, elapsedMs: 1, status: "failed", details: null };
  };
  const report = await collectPlanned(inventory, [spec], 2, run);
  assert.deepEqual(
    seen.sort(),
    [390, 768, 1440]
      .flatMap((w) => ["combined", 0].map((time) => page.route + " ko " + w + " " + time))
      .sort(),
  );
  assert.equal(report.projects[0].inventory.length, 2);
  assert.equal(
    report.rows.filter((r) => r.route === "/extra" && r.execution === "untested").length,
    9,
  );
  assert.equal(
    report.rows.filter((r) => r.route === "/absent" && r.execution === "blocked").length,
    9,
  );
  const assessment = evaluate(inventory, [report]);
  assert.equal(assessment.cases.length, 9);
  assert.equal(assessment.cases.filter((c) => c.route === "/absent").length, 3);
  assert.equal(assessment.ready, false);
  seen.length = 0;
  await assert.rejects(
    collectPlanned({ ...inventory, binaryHash: "a".repeat(64) }, [spec], 1, run),
    /preflight/,
  );
  project.screens[0].times = [99];
  await assert.rejects(collectPlanned(inventory, [spec], 1, run), /preflight/);
  project.screens[0].times = [0];
  project.modelHash = "c".repeat(64);
  await assert.rejects(collectPlanned(inventory, [spec], 1, run), /preflight/);
  assert.deepEqual(seen, []);
});

test("viewport controls add to shared checks at exact sizes across time states", () => {
  const controlsByViewport = { "390x844": ["button", "contenteditable"], "1440x920": ["textarea"] };
  const expected = { controls: ["button"], controlsByViewport };
  const cases = plan({ ...app, times: [0], expect: { [page.route]: expected } }, [page], cells, [
    [390, 844],
    [390, 900],
    [1440, 920],
  ]);
  assert.deepEqual(
    cases.map((c) => c.expected.controls),
    [
      ["button", "contenteditable"],
      ["button", "contenteditable"],
      ["button"],
      ["button"],
      ["button", "textarea"],
      ["button", "textarea"],
    ],
  );
  assert.deepEqual(expected.controls, ["button"]);
  assert.deepEqual(cases[2].expected, { controls: ["button"] });
  const [other] = plan(
    { ...app, expect: { [page.route]: { controlsByViewport } } },
    [page],
    cells,
    [[768, 1024]],
  );
  assert.deepEqual(other.expected, {});
  const check = (children: unknown[]) => row({ tree: { ...details.tree, children } }, cases[0]);
  const button = { tag: "button" };
  for (const value of ["", "trUE", "plaintext-only"]) {
    const editor = { tag: "div", attributes: { contenteditable: value } };
    const result = check([button, editor]);
    assert.deepEqual(result.controls, ["button", "contenteditable"]);
    assert.equal(result.expectationMatch, "matched");
    assert.ok(check([editor]).blockers.includes("missing-control"));
  }
  for (const node of [
    { tag: "textarea" },
    { tag: "div", attributes: { role: "textbox" } },
    { tag: "div", attributes: { contenteditable: "false" } },
    { tag: "div", attributes: { contenteditable: "inherit" } },
    { tag: "div", attributes: { contenteditable: "true", "aria-hidden": "TRUE" } },
    { tag: "input", attributes: { type: "HIDDEN", contenteditable: "true" } },
    {
      tag: "div",
      attributes: { style: "display:none !important" },
      children: [{ tag: "div", attributes: { contenteditable: "" } }],
    },
  ]) {
    const result = check([button, node]);
    assert.ok(result.blockers.includes("missing-control"));
    assert.ok(!result.controls.includes("contenteditable"));
    assert.ok(!result.controls.includes("input"));
  }
});

test("rejected document mutations expose joint structure only for a matched snapshot", () => {
  const scripts = {
    connectedGeneratedCount: 3,
    detachedGeneratedCount: 2,
    removedElementCount: 1,
    reinsertedElementCount: 0,
    shadowHostCount: 0,
  };
  const tree = {
    kind: "element",
    tag: "html",
    shippedXpath: "/html[1]",
    children: [
      {
        kind: "element",
        tag: "script",
        attributes: { src: "https://private.invalid/" },
        children: [],
      },
      {
        kind: "element",
        tag: "private-tag",
        provenance: { mechanism: "cloneNode" },
        children: [
          { kind: "element", tag: "canvas", children: [{ kind: "text", value: "private value" }] },
        ],
      },
    ],
  };
  const failure = {
    ...raw,
    status: "execution-failed",
    failure: "execution-proof-missing",
    executionCause: "unproven-document-mutation",
    details: { ...details, tree, documentScripts: scripts },
  };
  const classify = (changes: Record<string, unknown>) =>
    assess(item, { ...failure, ...changes }, paths, "build");
  const result = classify({});
  assert.equal(result.execution, "blocked");
  assert.deepEqual("mutationPattern" in result && result.mutationPattern, [
    "clone",
    "detached",
    "graphics",
    "other",
    "removed",
    "script",
  ]);
  assert.doesNotMatch(JSON.stringify(result), /private/);
  for (const changed of [
    {
      details: { ...failure.details, documentScripts: { ...scripts, connectedGeneratedCount: 4 } },
    },
    { details: { ...failure.details, documentScripts: { ...scripts, removedElementCount: -1 } } },
    { details: { ...failure.details, input: { ...details.input, width: 1 } } },
    { details: { ...failure.details, tree: { ...tree, children: [null] } } },
    { executionCause: "script-file" },
    { failure: "execution-input-missing" },
    { details: null },
  ]) {
    const row = classify(changed);
    assert.equal(row.execution, "blocked");
    assert.deepEqual(summarize([row]).mutationGroups, {});
  }
  assert.deepEqual(
    summarize([
      result,
      { ...result, mutationPattern: ["private"] },
      { ...result, mutationPattern: ["script", "script"] },
    ]).mutationGroups,
    { "clone+detached+graphics+other+removed+script": 1 },
  );
});

test("script failures keep bounded counts and known categories from the matching rectangle retry", () => {
  const trace = {
    requestedSites: 2,
    snapshots: 4,
    replies: 4,
    confirmedSites: 0,
    nonFiniteAnswers: 4,
    probeSucceeded: false,
    layoutIssues: ["absent-box", "display"],
    unresolvedSiteSnapshots: 8,
    traceTruncated: false,
  };
  const run = (changes: Record<string, unknown>, root = "build", cause = "script-execution") =>
    assess(
      item,
      {
        ...raw,
        status: "execution-failed",
        failure: "execution-input-missing",
        executionCause: cause,
        details: {
          ...details,
          tree: { ...details.tree, shippedXpath: "/html[1]" },
          documentScripts: { failures: [{ type: "inline-script-error", message: "private" }] },
          layoutBridge: {
            rectangleRetry: {
              ...trace,
              private: "private",
              unmodeledProperties: ["private"],
              ...changes,
            },
          },
        },
      },
      paths,
      root,
    );
  const result = run({});
  assert.equal(result.execution, "blocked");
  assert.deepEqual("rectangleRetry" in result && result.rectangleRetry, trace);
  assert.doesNotMatch(JSON.stringify(result), /private/);
  const misses = { layoutLimit: 0, noReply: 0, missingBox: 2 };
  const extra = { unresolvedDependentSnapshots: 1, rectangleMisses: misses };
  assert.deepEqual(summarize([run({}), run(extra)]).rectangleGroups, { missingBox: 1 });
  const dependent = run({ ...extra, rectangleMisses: { ...misses, private: "private" } });
  assert.equal(dependent.execution, "blocked");
  assert.deepEqual("rectangleRetry" in dependent && dependent.rectangleRetry, {
    ...trace,
    ...extra,
  });
  assert.doesNotMatch(JSON.stringify(dependent), /private/);
  const absent = run({ ...extra, rectangleMisses: null });
  assert.deepEqual("rectangleRetry" in absent && absent.rectangleRetry, {
    ...trace,
    ...extra,
    rectangleMisses: null,
  });
  for (const row of [
    run({ ...extra, unresolvedDependentSnapshots: 5 }),
    run({ ...extra, rectangleMisses: { ...misses, missingBox: -1 } }),
    run({ ...extra, rectangleMisses: { ...misses, noReply: 127 } }),
    run({ ...extra, rectangleMisses: { ...misses, layoutLimit: "private" } }),
    run({ ...extra, requestedSites: 256 }),
    run({ unresolvedDependentSnapshots: 1 }),
    run({ rectangleMisses: misses }),
    run({}, "other"),
    run({}, "build", "script-origin"),
    run({ replies: 5 }),
    run({ snapshots: 7 }),
    run({ confirmedSites: 3 }),
    run({ unresolvedSiteSnapshots: 9 }),
    run({ layoutIssues: ["private"] }),
    run({ nonFiniteAnswers: "private" }),
  ]) {
    assert.equal("rectangleRetry" in row && row.rectangleRetry, undefined);
  }
});

test("unknown imports block clean coverage independently of network success", () => {
  const inspect = (unknownSheetCount: unknown) =>
    assess(item, { ...raw, unknownSheetCount }, paths, "build") as Record<string, any>;
  assert.equal(inspect(0).unknownSheetCount, 0);
  assert.equal(inspect(1).execution, "executed");
  assert.deepEqual(inspect(1).blockers, ["unreadable-stylesheet"]);
  for (const count of [undefined, null, -1, 0.25, { href: "private-marker" }]) {
    const observed = inspect(count);
    assert.equal(observed.unknownSheetCount, null);
    assert.deepEqual(observed.blockers, ["stylesheet-evidence-missing"]);
    assert.ok(!JSON.stringify(observed).includes("private-marker"));
  }
});

function runtimeResource(
  cache: string,
  url: string,
  data: Buffer,
  contentType: string | null,
  changes = {},
) {
  const sha256 = createHash("sha256").update(data).digest("hex");
  const blob = join(cache, "blobs", sha256);
  const name = createHash("sha256")
    .update("remote-resource-v1\n" + url)
    .digest("hex");
  const entry = join(cache, "entries", name + ".json");
  writeFileSync(blob, data);
  writeFileSync(
    entry,
    JSON.stringify({
      version: 1,
      url,
      finalUrl: url,
      status: 200,
      contentType,
      accessControlAllowOrigin: null,
      sha256,
      bytes: data.length,
      fetchedAt: "2026-12-18T00:00:00Z",
      ...changes,
    }),
  );
  return { blob, entry };
}

test("runtime images, SVG and untyped responses cached by execution stage offline", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-runtime-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache } = cssFixture(root);
  const before = stylesheetSnapshot(cache);
  runtimeResource(cache, "https://images.invalid/a.png", Buffer.from("png-bytes"), "image/png");
  runtimeResource(
    cache,
    "https://images.invalid/icon.svg",
    Buffer.from("<svg xmlns='http://www.w3.org/2000/svg'/>"),
    "image/svg+xml",
  );
  runtimeResource(cache, "https://images.invalid/raw", Buffer.from("raw"), null, {
    finalUrl: "https://cdn.invalid/raw",
    status: 203,
  });
  const snapshot = stylesheetSnapshot(cache);
  assert.notEqual(snapshot.hash, before.hash);
  assert.equal(snapshot.hash, digest(cache));
  assert.equal(digest(snapshot.stage(root)), snapshot.hash);
});

test("runtime cache entries keep hash, size and budget integrity", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-runtime-integrity-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache } = cssFixture(root);
  const url = "https://images.invalid/a.png";
  const data = Buffer.from("png-bytes");
  for (const changes of [
    { bytes: 1 },
    { status: 404 },
    { status: 304 },
    { contentType: 7 },
    { sha256: createHash("sha256").update("other").digest("hex") },
  ]) {
    const { entry, blob } = runtimeResource(cache, url, data, "image/png", changes);
    assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
    rmSync(entry);
    rmSync(blob, { force: true });
  }
  // A stylesheet or font keeps its stricter rules: only a 200 response applies.
  const sheet = runtimeResource(cache, url + ".css", data, "text/css", { status: 203 });
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  rmSync(sheet.entry);
  rmSync(sheet.blob);
  assert.equal(stylesheetSnapshot(cache).hash, digest(cache));
  const big = runtimeResource(
    cache,
    url,
    Buffer.alloc(runtimeResourceBudget.bytes + 1),
    "image/png",
  );
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  rmSync(big.entry);
  rmSync(big.blob);
  // Each URL consumes the total budget, even when URLs share one blob.
  const share = Buffer.alloc(runtimeResourceBudget.bytes);
  const aliases = runtimeResourceBudget.totalBytes / runtimeResourceBudget.bytes;
  for (let n = 0; n < aliases; n++) runtimeResource(cache, url + "?" + n, share, "image/png");
  assert.equal(stylesheetSnapshot(cache).hash, digest(cache));
  const over = runtimeResource(cache, url + "?over", share, "image/png");
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
  rmSync(over.entry);
});

test("runtime entry count follows the runtime loader budget", (t) => {
  const root = mkdtempSync(join(tmpdir(), "viewer-runtime-count-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const { cache } = cssFixture(root);
  for (let n = 0; n < runtimeResourceBudget.count; n++)
    runtimeResource(cache, "https://images.invalid/" + n, Buffer.from("i" + n), "image/png");
  assert.equal(stylesheetSnapshot(cache).hash, digest(cache));
  runtimeResource(cache, "https://images.invalid/extra", Buffer.from("extra"), "image/png");
  assert.throws(() => stylesheetSnapshot(cache), /stylesheet cache/);
});

test("runtime budgets match the CLI runtime resource loader", () => {
  const source = readFileSync(
    new URL("../crates/dui/src/remote_resources/runtime.rs", import.meta.url),
    "utf8",
  );
  const constant = (name: string) => {
    const line = source.split("\n").find((text) => text.startsWith(`pub(super) const ${name}: `));
    assert.ok(line, name);
    const expression = line.slice(line.indexOf("=") + 1, line.lastIndexOf(";"));
    return expression
      .split("*")
      .map((factor) => Number(factor.trim()))
      .reduce((product, factor) => product * factor, 1);
  };
  assert.equal(runtimeResourceBudget.count, constant("MAX_RUNTIME_RESOURCES"));
  assert.equal(runtimeResourceBudget.bytes, constant("MAX_RUNTIME_RESOURCE_BYTES"));
  assert.equal(runtimeResourceBudget.totalBytes, constant("MAX_TOTAL_RUNTIME_RESOURCE_BYTES"));
});
