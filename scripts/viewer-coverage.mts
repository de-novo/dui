// Read-only viewer evidence. A rendered route, a possible link and a tested
// transition are three different observations.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, realpathSync, readdirSync, statSync } from "node:fs";
import { delimiter, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import {
  digest,
  knownExecutionCause,
  rectangleTrace,
  recordRectangleGroup,
  recordMutationGroup,
  stylesheetProblem,
  timeLimitGroup,
  recordScriptGroup,
  scriptBlockers,
  replay,
  selectedInputs,
  stylesheetSnapshot,
  type Job,
} from "./viewer-replay.mts";

type Raw = Record<string, any>;
type Expectation = {
  heading?: string;
  headings?: string[];
  links?: string[];
  source?: string;
  controls?: string[];
  controlsByViewport?: Record<string, string[]>;
  locale?: string;
};
type Screen = {
  id: string;
  route?: string;
  routeTemplate?: string;
  component: string;
  location?: { file: string; line: number };
};
type App = {
  id: string;
  map: string;
  root?: string;
  origin?: string;
  assetPrefix?: string;
  sitePrefix?: string;
  inputs?: string;
  stylesheetCache?: string;
  build?: string;
  language: string;
  routeLocales?: Record<string, string>;
  times?: number[];
  expect?: Record<string, Expectation>;
};
type Plan = { job: Job; source?: string; screen: string; blocked?: string; expected: Expectation };
const hash = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");
const normalize = (text: string) => text.trim().replace(/\s+/g, " ");
const read = (file: string) => JSON.parse(readFileSync(file, "utf8"));

function replayLocales(bindings: App["routeLocales"]) {
  if (bindings === undefined) return new Map<string, string>();
  if (!bindings || typeof bindings !== "object" || Array.isArray(bindings))
    throw new Error("Expected routeLocales to map exact paths to language tags");
  const entries = Object.entries(bindings);
  for (const [path, tag] of entries) {
    // A directory URL and its slashless counterpart are distinct inputs.
    const segments = path.slice(1).replace(/\/$/, "").split("/");
    if (
      path.length > 2048 ||
      !path.startsWith("/") ||
      (path !== "/" &&
        segments.some((part) => !/^[a-zA-Z0-9._~-]+$/.test(part) || part === "." || part === ".."))
    )
      throw new Error("Invalid routeLocales path");
    if (typeof tag !== "string" || !tag) throw new Error("Invalid routeLocales language");
    try {
      Intl.getCanonicalLocales(tag);
    } catch {
      throw new Error("Invalid routeLocales language");
    }
  }
  return new Map(entries);
}

// Resolve requirements before computing evidence keys. A control required
// at one size must never supply a screen check for another size.
function forViewport(expected: Expectation, width: number, height: number): Expectation {
  const { controlsByViewport, ...common } = expected;
  const extra = controlsByViewport?.[width + "x" + height];
  if (!extra) return common;
  return { ...common, controls: [...new Set([...(common.controls ?? []), ...extra])] };
}

export function plan(app: App, screens: Screen[], cells: Raw[], sizes: [number, number][]): Plan[] {
  const bindings = replayLocales(app.routeLocales);
  const routes = new Map<string, Screen[]>();
  for (const screen of screens) {
    const key = screen.route ?? screen.routeTemplate ?? screen.id;
    if (!routes.has(key)) routes.set(key, []);
    routes.get(key)!.push(screen);
  }
  for (const path of Object.keys(app.expect ?? {})) if (!routes.has(path)) routes.set(path, []);
  const cases: Plan[] = [];
  for (const [route, entries] of routes) {
    const target = entries.length === 1 ? entries[0] : undefined;
    const expected = app.expect?.[route] ?? {};
    const locales = new Set<string>(
      cells.filter((c) => c.path === route && c.locale).map((c) => c.locale),
    );
    const binding = bindings.get(route);
    const mapped = locales.values().next().value;
    const locale = binding ?? mapped ?? app.language;
    const conflict = binding && mapped && binding.toLowerCase() !== mapped.toLowerCase();
    const blocked =
      entries.length > 1
        ? "ambiguous-route"
        : !target
          ? "missing-route"
          : !target.route ||
              !route.startsWith("/") ||
              route.startsWith("//") ||
              /\/(?:[:*]|\[)/.test(route)
            ? "unbound-route"
            : !target.component
              ? "missing-component"
              : locales.size > 1 || conflict
                ? "ambiguous-locale"
                : !locale
                  ? "missing-locale"
                  : undefined;
    for (const [width, height] of sizes)
      for (const timeMs of [undefined, ...(app.times ?? [])]) {
        cases.push({
          job: { component: target?.component ?? "", route, locale, width, height, timeMs },
          screen: target?.id ?? "",
          source: target?.location?.file,
          expected: forViewport(expected, width, height),
          blocked,
        });
      }
  }
  return cases;
}

// Match both the starting and final URL. Only use the hash as a route when
// the runtime observed a hash router. A redirect is not proof of the entry.
function routeOf(url: URL, hashMode: boolean) {
  if (url.search) return null;
  if (hashMode) return url.hash.startsWith("#/") ? url.hash.slice(1) : null;
  return url.hash ? null : url.pathname;
}
function matchesEntry(d: Raw, route: string) {
  try {
    const start = new URL(d.input.baseUrl),
      end = new URL(d.location.href);
    const hashMode = d.routing?.observedMode === "hash";
    const prefix = d.input.sitePrefix;
    if (prefix !== undefined) {
      if (
        hashMode ||
        d.input.assetPrefix !== prefix ||
        d.routing?.retainedMappedRoute !== route ||
        d.routing?.documentBinding?.matched !== true ||
        d.settledUrl !== start.href
      )
        return false;
      route = prefix.slice(0, -1) + route;
    }
    return (
      start.origin === end.origin &&
      start.pathname === end.pathname &&
      routeOf(start, hashMode) === route &&
      routeOf(end, hashMode) === route
    );
  } catch {
    return false;
  }
}
function content(
  tree: Raw,
  path: string,
  paths: Set<string>,
  hashMode: boolean,
  sitePrefix?: string,
) {
  const links = new Set<string>(),
    controls = new Set<string>(),
    headings = new Set<string>();
  const tokens: string[] = [];
  // Keep heading boundaries and repeated labels. Inline markup can split
  // a word across multiple text nodes without adding any whitespace.
  const headingParts: string[][] = [];
  let textNodes = 0,
    unmappedLinks = 0;
  function visit(n: Raw, heading?: string[]) {
    const a = n.attributes ?? {};
    if (
      ["head", "style", "script", "template", "noscript"].includes(n.tag) ||
      a.hidden != null ||
      a["aria-hidden"]?.toLowerCase() === "true" ||
      /(?:^|;)\s*(?:display\s*:\s*none|visibility\s*:\s*(?:hidden|collapse))\s*(?:!\s*important\s*)?(?:;|$)/i.test(
        a.style ?? "",
      )
    )
      return;
    if (n.kind === "text" && typeof n.value === "string") {
      heading?.push(n.value);
      const value = normalize(n.value);
      if (value) {
        tokens.push(value);
        textNodes++;
      }
      return;
    }

    if (n.tag === "a" && typeof a.href === "string" && a.href.trim()) {
      try {
        const url = new URL(a.href, path);
        const resolved = routeOf(url, hashMode);
        const route = sitePrefix
          ? resolved?.startsWith(sitePrefix)
            ? resolved.slice(sitePrefix.length - 1)
            : null
          : resolved;
        if (
          url.origin === new URL(path).origin &&
          (!hashMode || url.pathname === new URL(path).pathname) &&
          route &&
          paths.has(route)
        )
          links.add(route);
        else unmappedLinks++;
      } catch {
        unmappedLinks++;
      }
    }
    const native = ["form", "button", "input", "select", "textarea", "canvas", "dialog"].includes(
      n.tag,
    );
    if (native && !(n.tag === "input" && a.type?.toLowerCase() === "hidden")) {
      controls.add(n.tag);
      tokens.push("<" + n.tag + ">");
    } else if (
      !native &&
      n.tag &&
      typeof a.contenteditable === "string" &&
      ["", "true", "plaintext-only"].includes(a.contenteditable.toLowerCase())
    ) {
      // Only an explicit HTML declaration, never a role, classname or a
      // descendant inheriting editability. No assertion of interactivity.
      controls.add("contenteditable");
      tokens.push("<contenteditable>");
    }
    if (n.tag === "h1") {
      heading = [];
      headingParts.push(heading);
    }
    for (const child of n.children ?? []) visit(child, heading);
    if (n.tag === "h1" && heading) headings.add(normalize(heading.join("")));
  }
  visit(tree);
  return {
    headings,
    orderedHeadings: headingParts.map((parts) => normalize(parts.join(""))),
    controls,
    links,
    unmappedLinks,
    textNodes,
    signature: tokens.length ? hash(JSON.stringify(tokens)) : null,
  };
}

function settledEvidence(read: Raw | undefined, round: Raw | undefined) {
  const target = read && Object.hasOwn(read, "settledXpath") ? read.settledXpath : read?.xpath;
  // xpathAbsentFromSettledModel describes the original path, not a moved node.
  const moved = Boolean(target && target !== read?.xpath);
  const missingAtSettle = target === null || (!moved && read?.xpathAbsentFromSettledModel === true);
  const evidence =
    target && !missingAtSettle
      ? round?.unresolvedMeasurementEvidence?.find((e: Raw) => e.xpath === target)
      : undefined;
  return { moved, missingAtSettle, evidence };
}

const deliveryLimits = new Set([
  "delivery-registration-limit",
  "delivery-element-limit",
  "delivery-html-limit",
  "delivery-byte-limit",
]);

// Count registrations, including repeated targets. The proof's own first reason
// is authoritative. blockingBoxes is sorted by reason, not dependency order.
function pendingResizeGroups(m: Raw | undefined, round: Raw | undefined) {
  const counts = new Map<string, number>();
  let recorded = 0;
  for (const read of m?.reads ?? []) {
    if (read.api !== "ResizeObserver" || read.status !== "unknown") continue;
    recorded++;
    const { missingAtSettle, evidence } = settledEvidence(read, round);
    let reason: string;
    if (missingAtSettle) reason = "missing-target";
    else if (read.pendingReason === "delivery-invalidated") reason = "delivery-invalidated";
    else if (read.deliveryTime && deliveryLimits.has(read.pendingReason))
      reason = read.pendingReason;
    else if (read.deliveryTime) reason = "delivery-unproven";
    else reason = evidence?.reasons?.[0] ?? "geometry-unproven";
    counts.set(reason, (counts.get(reason) ?? 0) + 1);
  }
  if (m && m.pendingResizes > recorded) counts.set("unrecorded", m.pendingResizes - recorded);
  return [...counts].map(([reason, count]) => ({ reason, count }));
}

// A write can follow a read of a node that subsequently moved or vanished.
// Use evidence from that round only. Precedence is not data-flow attribution.
function sizingTrace(m: Raw | undefined, round: Raw | undefined) {
  const firstWrite = m?.nonFiniteDimensions?.writes?.[0];
  const index = firstWrite
    ? firstWrite.precedingNonFiniteRead
    : m?.nonFiniteAnswers?.first?.readIndex;
  const read = index ? m?.reads?.[index - 1] : undefined;
  const { moved, missingAtSettle, evidence } = settledEvidence(read, round);
  const causes = new Set<string>();
  for (const entry of evidence?.blockingBoxes ?? []) causes.add(entry.reason);
  if (!causes.size && evidence?.reasons?.length) causes.add(evidence.reasons[0]);
  return {
    firstWrite: firstWrite
      ? { property: firstWrite.property, afterRead: firstWrite.afterRead }
      : null,
    precedingRead: read
      ? {
          index,
          api: read.api,
          moved,
          missingAtSettle,
        }
      : null,
    causes: [...causes].sort(),
  };
}

function measurement(details: Raw) {
  const m = details.measurementReads;
  const rounds = details.layoutBridge?.rounds ?? [];
  const round = rounds.at(-1);
  return {
    reads: m?.count ?? null,
    nonFinite: m?.nonFiniteAnswers?.count ?? null,
    viewportScrollReads: m?.viewportScrollReads ?? null,
    pending: m?.pendingResizes ?? null,
    pendingResizeGroups: pendingResizeGroups(m, round),
    // Use the selected checkpoint. Samples may end before the first miss,
    // and earlier rounds can contain checks that the final replay resolved.
    intersections: m?.intersections ?? null,
    unresolvedScrolls: m?.unresolvedScrolls ?? null,
    elementScrollMoved: m?.elementScrollMoved ?? null,
    unresolved: round?.unresolvedMeasurements ?? null,
    sizeOnly: round?.sizeOnlyBoxes ?? null,
    converged: details.layoutBridge?.converged ?? null,
    ...sizingTrace(m, round),
    writeHistory: rounds
      .filter((r: Raw) => r.measurementReads?.nonFiniteDimensions?.writes?.length)
      .map((r: Raw) => ({ round: r.round, ...sizingTrace(r.measurementReads, r) })),
  };
}

// The selected URL is evidence of arrival for one run, even if the document
// cannot be associated with its original component. It proves no route edge.
// Only echo paths already in the review list, never arbitrary session URLs.
function observedNavigation(job: Job, raw: Raw, root: string, app: App) {
  const d = raw.details,
    input = d?.input;
  const mode = d?.routing?.observedMode;
  if (
    !input ||
    !d.settled ||
    !d.completedWithoutFatalError ||
    d.moduleError ||
    d.uncaughtErrors?.length ||
    !d.tree ||
    !d.location?.href ||
    d.location.href !== d.settledUrl ||
    (mode !== "path" && mode !== "hash") ||
    raw.component !== job.component ||
    input.root !== root ||
    input.width !== job.width ||
    input.height !== job.height ||
    input.assetPrefix !== (app.sitePrefix ?? app.assetPrefix) ||
    input.sitePrefix !== app.sitePrefix ||
    !d.timeStates ||
    d.timeStates.selectionError ||
    (job.timeMs === undefined
      ? d.timeStates.selection !== null
      : d.timeStates.selection?.timeMs !== job.timeMs)
  )
    return;
  try {
    const start = new URL(input.baseUrl),
      end = new URL(d.settledUrl);
    const prefix = app.sitePrefix?.slice(0, -1) ?? "";
    if (
      !["http:", "https:"].includes(start.protocol) ||
      start.origin !== end.origin ||
      (app.origin && app.origin !== start.origin) ||
      start.href !== start.origin + prefix + job.route ||
      start.href === end.href ||
      end.username ||
      end.password ||
      end.search ||
      (mode === "hash" && start.pathname !== end.pathname) ||
      (mode === "path" && !end.pathname.startsWith(prefix + "/"))
    )
      return;
    const path =
      mode === "hash" ? routeOf(end, true) : end.hash ? null : end.pathname.slice(prefix.length);
    if (!path || !/^\/(?!\/)[^?#\\]*$/.test(path) || path === job.route) return;
    const variant = path.endsWith("/") ? path.slice(0, -1) : path + "/";
    const reviewed = app.expect ?? {};
    const route = Object.hasOwn(reviewed, path)
      ? path
      : variant && Object.hasOwn(reviewed, variant)
        ? variant
        : null;
    const lang = d.tree.attributes?.lang;
    return {
      mode,
      reviewedRoute: route,
      match: !route ? "unlisted" : route === path ? "exact" : "trailing-slash-difference",
      documentLanguage:
        typeof lang === "string" && /^[a-z]{2,3}(?:-[a-z0-9]{2,8}){0,2}$/i.test(lang) ? lang : null,
    };
  } catch {
    return;
  }
}

const stateName = (job: Job) => (job.timeMs === undefined ? "combined" : "time:" + job.timeMs);

// Keep the original execution cause. A successful layout reply need not
// contain a usable rectangle, and a measured rectangle need not fix a script.
function rectangleRetry(d: Raw | undefined, job: Job, root: string) {
  const t = d?.layoutBridge?.rectangleRetry;
  if (
    !t ||
    d?.input?.root !== root ||
    d.input.width !== job.width ||
    d.input.height !== job.height ||
    d.tree?.shippedXpath !== "/html[1]" ||
    !Array.isArray(d.documentScripts?.failures) ||
    !d.documentScripts.failures.length ||
    !d.documentScripts.failures.every((f: Raw) =>
      ["inline-script-error", "external-script-error"].includes(f?.type),
    )
  )
    return;
  return rectangleTrace(t);
}

// Only describe a complete selected tree consistent with the worker counters.
// Never export tag names, attributes, paths, text or app-provided identifiers.
function mutationPattern(d: Raw | undefined, job: Job, root: string) {
  const m = d?.documentScripts;
  if (
    !d?.tree ||
    !m ||
    d.input?.root !== root ||
    d.input.width !== job.width ||
    d.input.height !== job.height ||
    d.tree.shippedXpath !== "/html[1]"
  )
    return;
  const labels = new Set<string>();
  for (const [field, label] of [
    ["detachedGeneratedCount", "detached"],
    ["removedElementCount", "removed"],
    ["reinsertedElementCount", "reinserted"],
    ["shadowHostCount", "shadow"],
  ]) {
    if (!Number.isSafeInteger(m[field]) || m[field] < 0) return;
    if (m[field]) labels.add(label);
  }
  let generated = 0;
  const pending = [d.tree];
  let remaining = 250_000;
  while (pending.length) {
    const node = pending.pop();
    if (node?.kind === "text") continue;
    if (node?.kind !== "element" || typeof node.tag !== "string" || !Array.isArray(node.children))
      return;
    if (node.children.length >= remaining) return;
    remaining -= node.children.length;
    for (const child of node.children) pending.push(child);
    if (node.shippedXpath !== undefined) {
      if (typeof node.shippedXpath !== "string" || !node.shippedXpath.startsWith("/")) return;
      continue;
    }
    generated++;
    if (node.provenance?.mechanism === "cloneNode") labels.add("clone");
    if (node.provenance?.mechanism === "innerHTML") labels.add("fragment");
    switch (node.tag) {
      case "script":
        labels.add("script");
        break;
      case "style":
        labels.add("style");
        break;
      case "a":
        labels.add("link");
        break;
      case "button":
      case "input":
      case "textarea":
      case "select":
        labels.add("control");
        break;
      case "svg":
      case "canvas":
      case "img":
        labels.add("graphics");
        break;
      case "noscript":
        labels.add("fallback");
        break;
      default:
        labels.add("other");
    }
  }
  if (generated === m.connectedGeneratedCount && labels.size) return [...labels].sort();
}

export function assess(
  item: Plan,
  raw: Raw | undefined,
  paths: Set<string>,
  root: string,
  app?: App,
) {
  const { job, expected } = item;
  const base = {
    ...job,
    state: stateName(job),
    expectations: Object.keys(expected).sort(),
    screen: item.screen,
    source: item.source,
    sourceMatch: !item.source
      ? "unknown"
      : !expected.source
        ? "recorded"
        : item.source === expected.source
          ? "matched"
          : "mismatch",
    elapsedMs: raw?.elapsedMs ?? null,
    interaction: "untested",
    pixels: "untested",
    authentication: "untested",
  };
  const stop = (reason: string, execution = "blocked") => ({
    ...base,
    execution,
    reason,
    content: "unknown",
    localeMatch: "unknown",
    expectationMatch: Object.keys(expected).length ? "unknown" : "unspecified",
    links: [],
    stateMatch: "unknown",
  });
  if (item.blocked) return stop(item.blocked);
  if (!raw) return stop("not-run", "untested");
  if (
    !raw.job ||
    ([...Object.keys(job), ...Object.keys(raw.job)] as (keyof Job)[]).some(
      (k) => raw.job[k] !== job[k],
    )
  )
    return stop("case-mismatch");
  const navigation = app && observedNavigation(job, raw, root, app);
  const observation = navigation ? { observedNavigation: navigation } : {};
  if (raw.status !== "executed") {
    const failure = raw.details?.failure;
    const method = failure?.error?.message?.match(
      /\.([A-Za-z][a-zA-Z0-9]{0,63}) is not a function$/,
    )?.[1];
    const reason = method
      ? "missing-method:" + method
      : (raw.failure ?? failure?.code ?? raw.status);
    // Group recurring runtime diagnostics without publishing message payloads.
    const message = failure?.error?.message;
    const diagnostic =
      typeof message === "string"
        ? hash(message.replace(/https?:\/\/[^\s]+/g, "<url>"))
        : undefined;
    return {
      ...stop(reason, raw.status === "unsupported" ? "unsupported" : "blocked"),
      ...observation,
      diagnostic,
      rectangleRetry:
        raw.status === "execution-failed" &&
        raw.failure === "execution-input-missing" &&
        raw.executionCause === "script-execution"
          ? rectangleRetry(raw.details, job, root)
          : undefined,
      mutationPattern:
        raw.status === "execution-failed" &&
        raw.failure === "execution-proof-missing" &&
        raw.executionCause === "unproven-document-mutation"
          ? mutationPattern(raw.details, job, root)
          : undefined,
      scriptBlockers:
        raw.status === "execution-failed" && raw.failure === "execution-input-missing"
          ? scriptBlockers(raw.executionCause, raw.scriptBlockers)
          : undefined,
      executionCause:
        raw.status === "execution-failed" ? knownExecutionCause(raw.executionCause) : undefined,
    };
  }
  const d = raw.details;
  if (
    !d?.input ||
    !raw.expanded ||
    !d.tree ||
    !d.completedWithoutFatalError ||
    !d.settled ||
    d.moduleError ||
    d.uncaughtErrors?.length
  )
    return stop("incomplete-execution");
  if (
    raw.component !== job.component ||
    d.input.width !== job.width ||
    d.input.height !== job.height ||
    d.input.root !== root
  )
    return stop("input-mismatch");
  const location = d.location;
  if (!matchesEntry(d, job.route)) return { ...stop("different-destination"), ...observation };
  const selection = d.timeStates?.selection;
  if (
    !d.timeStates ||
    d.timeStates.selectionError ||
    (job.timeMs === undefined ? selection !== null : selection?.timeMs !== job.timeMs)
  )
    return stop("state-mismatch");
  const dom = content(
    d.tree,
    location.href,
    paths,
    d.routing?.observedMode === "hash",
    d.input.sitePrefix,
  );
  const lang = d.tree.attributes?.lang;
  const localeMatch =
    typeof lang !== "string" || !lang
      ? "unknown"
      : lang.toLowerCase() === job.locale.toLowerCase() &&
          (!expected.locale || expected.locale.toLowerCase() === job.locale.toLowerCase())
        ? "matched"
        : "mismatch";
  const failed = d.network?.failed?.length ?? null,
    pending = d.network?.pending?.length ?? null;
  const layout = measurement(d);
  const blockers = new Set<string>();
  const { offered, bounds, capped, beyondHorizon } = d.timeStates;
  const timing = {
    offeredTimes:
      Array.isArray(offered) && offered.length <= 8 ? offered.map((s) => s?.timeMs) : [],
    truncatedStates: capped === true || beyondHorizon === true,
    timeEvidence: {
      settleMs: d.settle?.virtualTime,
      maxStates: bounds?.maxStates,
      horizonMs: bounds?.horizonMs,
      capped,
      beyondHorizon,
    },
  };
  const missingTime = timeLimitGroup({ ...timing, state: base.state }) === "missing";
  if (missingTime) blockers.add("time-evidence-missing");
  // Session recovery changes the default state. Keep the evidence useful
  // without copying any storage keys, profile names, values or provenance.
  const session = d.authenticatedSession ?? d.metrics?.authenticatedSession;
  const sessionEvidence =
    session == null
      ? undefined
      : {
          source: ["declared", "derived"].includes(session.source) ? session.source : "unknown",
          mocked: Array.isArray(session.mockValues) ? session.mockValues.length > 0 : null,
        };
  if (sessionEvidence)
    blockers.add(sessionEvidence.mocked ? "mocked-session" : "session-unverified");
  // URL, header, body and stylesheet content do not belong in coverage.
  // A declared response can change the screen despite a clean request ledger.
  const answered = d.network?.answered;
  const sheets = d.stylesheets;
  const mockedResources =
    Array.isArray(answered) &&
    Array.isArray(sheets) &&
    answered.every((entry) => typeof entry?.source === "string") &&
    sheets.every((entry) => typeof entry?.kind === "string")
      ? answered.some((entry) => entry.source === "declared" || entry.provenance === "mock") ||
        sheets.some((entry) => entry.source === "declared-resource")
      : null;
  const styleProblem = stylesheetProblem(raw.unknownSheetCount);
  if (styleProblem) blockers.add(styleProblem);
  if (mockedResources === null) blockers.add("resource-evidence-missing");
  if (mockedResources) blockers.add("mocked-resource");
  if (!dom.signature) blockers.add("no-content-evidence");
  if (base.sourceMatch === "mismatch" || !item.source) blockers.add("source-" + base.sourceMatch);
  if (localeMatch !== "matched") blockers.add("locale-" + localeMatch);
  if (failed == null || pending == null) blockers.add("resource-evidence-missing");
  for (const request of [...(d.network?.failed ?? []), ...(d.network?.pending ?? [])])
    blockers.add("resource-unavailable:" + (request.type ?? "unknown"));
  if (layout.reads === null) blockers.add("measurement-evidence-missing");
  if (d.errors?.length) blockers.add("runtime-diagnostic");
  if (raw.verification) blockers.add(raw.verification);
  // A withheld callback can leave content transparent even when every
  // declared heading is present. It supplies no numeric answer to taint.
  const observations = layout.intersections;
  if (observations?.unknownChecks > 0) {
    blockers.add("intersection-unknown");
    if (observations.liveLayout?.layoutLimit > 0) blockers.add("intersection-layout-limit");
    if (observations.liveLayout?.attemptLimit > 0) blockers.add("intersection-attempt-limit");
  }
  if (layout.unresolvedScrolls) blockers.add("unresolved-scroll");
  if (layout.elementScrollMoved) blockers.add("unverified-scroll-offset");
  if (
    layout.nonFinite ||
    layout.pending ||
    layout.converged === false ||
    layout.unresolvedScrolls ||
    layout.elementScrollMoved
  )
    blockers.add("layout-read-unknown");
  const unmet = new Set<string>();
  if (expected.heading && !dom.headings.has(normalize(expected.heading)))
    unmet.add("heading-mismatch");
  if (
    expected.headings &&
    (expected.headings.length !== dom.orderedHeadings.length ||
      expected.headings.some((text, index) => normalize(text) !== dom.orderedHeadings[index]))
  )
    unmet.add("heading-mismatch");
  if (expected.links?.some((link) => !dom.links.has(link))) unmet.add("missing-link");
  if (expected.controls?.some((tag) => !dom.controls.has(tag))) unmet.add("missing-control");
  for (const reason of unmet) blockers.add(reason);
  if (expected.source && base.sourceMatch !== "matched") unmet.add("source-" + base.sourceMatch);
  if (expected.locale && localeMatch !== "matched") unmet.add("locale-" + localeMatch);
  return {
    ...base,
    execution: "executed",
    expectationMatch: !base.expectations.length ? "unspecified" : unmet.size ? "unmet" : "matched",
    content: dom.signature ? "observed" : "unknown",
    signature: dom.signature,
    localeMatch,
    documentLanguage: lang ?? null,
    stateMatch:
      missingTime || sessionEvidence || mockedResources !== false ? "unverified" : "matched",
    mockedResources,
    unknownSheetCount:
      styleProblem === "stylesheet-evidence-missing" ? null : raw.unknownSheetCount,
    ...(sessionEvidence ? { sessionEvidence } : {}),
    ...(missingTime
      ? { offeredTimes: [], truncatedStates: timing.truncatedStates, timeEvidence: null }
      : timing),
    controls: [...dom.controls].sort(),
    links: [...dom.links].sort(),
    unmappedLinks: dom.unmappedLinks,
    textNodes: dom.textNodes,
    failed,
    pending,
    layout,
    blockers: [...blockers].sort(),
  };
}

// A successful runtime exit does not establish that a particular screen appeared.
// Count distinct routes separately from widths, time states and executions.
function projectEvidence(rows: Raw[], projects: Raw[]) {
  const groups = new Map<string, Raw[]>(projects.map((project) => [project.app, []]));
  for (const row of rows) {
    if (!groups.has(row.app)) groups.set(row.app, []);
    groups.get(row.app)!.push(row);
  }
  return [...groups].map(([app, cases]) => {
    const executed = cases.filter((r) => r.execution === "executed");
    const checked = executed.filter((r) =>
      r.expectations?.some((key: string) =>
        ["heading", "headings", "links", "controls"].includes(key),
      ),
    );
    return {
      app,
      routes: new Set(cases.map((r) => r.route)).size,
      planned: cases.length,
      executed: executed.length,
      untested: cases.filter((r) => r.execution === "untested").length,
      blocked: cases.filter((r) => r.execution === "blocked").length,
      unsupported: cases.filter((r) => r.execution === "unsupported").length,
      reused: cases.filter((r) => r.reused).length,
      missingScreenChecks: cases.length - checked.length,
      matchedScreenChecks: checked.filter((r) => r.expectationMatch === "matched").length,
      withBlockers: executed.filter((r) => r.blockers?.length).length,
      truncatedStates: executed.filter((r) => r.truncatedStates).length,
    };
  });
}

export function summarize(rows: Raw[], projects: Raw[] = []) {
  const groups = new Map<string, Set<string>>(),
    counts: Record<string, number> = Object.create(null);
  const groupsByScript = new Map<string, number>();
  const groupsByTime = new Map<string, number>();
  const groupsByRectangle = new Map<string, number>();
  const groupsByMutation = new Map<string, number>();
  const causes = new Map<string, { apps: Set<string>; flows: Set<string>; cases: number }>();
  for (const r of rows) {
    counts[r.execution] = (counts[r.execution] ?? 0) + 1;
    if (r.execution === "executed") {
      const group = timeLimitGroup(r);
      if (group) groupsByTime.set(group, (groupsByTime.get(group) ?? 0) + 1);
    }
    const flow = JSON.stringify([r.app, r.route, r.locale, r.state]);
    const reasons = new Set<string>([...(r.blockers ?? []), ...(r.layout?.causes ?? [])]);
    for (const group of r.layout?.pendingResizeGroups ?? []) reasons.add("resize:" + group.reason);
    if (r.layout?.firstWrite) reasons.add("non-finite-sizing-write");
    if (r.layout?.precedingRead?.missingAtSettle) reasons.add("read-target-not-in-settled-model");
    if (r.reason && r.execution !== "untested") reasons.add(r.reason);
    if (r.diagnostic) reasons.add("diagnostic:" + r.diagnostic);
    const cause = knownExecutionCause(r.executionCause);
    if (r.execution === "blocked" && cause) {
      reasons.add("execution:" + cause);
      recordMutationGroup(groupsByMutation, r);
      recordRectangleGroup(groupsByRectangle, r);
      if (r.reason === "execution-input-missing")
        recordScriptGroup(groupsByScript, cause, r.scriptBlockers);
    }
    for (const reason of reasons) {
      if (!causes.has(reason)) causes.set(reason, { apps: new Set(), flows: new Set(), cases: 0 });
      const c = causes.get(reason)!;
      c.apps.add(r.app);
      c.flows.add(flow);
      c.cases++;
    }
    if (!r.signature) continue;
    const key = JSON.stringify([r.app, r.build, r.state, r.locale, r.width, r.height, r.signature]);
    if (!groups.has(key)) groups.set(key, new Set());
    groups.get(key)!.add(r.route);
  }
  return {
    counts,
    projects: projectEvidence(rows, projects),
    scriptGroups: Object.fromEntries([...groupsByScript].sort()),
    mutationGroups: Object.fromEntries([...groupsByMutation].sort()),
    timeGroups: Object.fromEntries([...groupsByTime].sort()),
    rectangleGroups: Object.fromEntries([...groupsByRectangle].sort()),
    freshElapsedMs: rows.reduce((total, r) => total + (r.reused ? 0 : (r.elapsedMs ?? 0)), 0),
    expectations: {
      matched: rows.filter((r) => r.expectationMatch === "matched").length,
      unmet: rows.filter((r) => r.expectationMatch === "unmet").length,
      unknown: rows.filter((r) => r.expectationMatch === "unknown").length,
      unspecified: rows.filter((r) => r.expectationMatch === "unspecified").length,
    },
    localeMatches: rows.filter((r) => r.localeMatch === "matched").length,
    unknownContent: rows.filter((r) => r.content === "unknown").length,
    untestedInteractions: rows.filter((r) => r.interaction === "untested").length,
    elapsedMs: rows.reduce((total, r) => total + (r.elapsedMs ?? 0), 0),
    contentObserved: rows.filter((r) => r.content === "observed").length,
    blockers: [...causes]
      .map(([reason, c]) => ({
        reason,
        apps: [...c.apps].sort(),
        flows: c.flows.size,
        cases: c.cases,
      }))
      .sort(
        (a, b) =>
          b.apps.length - a.apps.length ||
          b.flows - a.flows ||
          b.cases - a.cases ||
          a.reason.localeCompare(b.reason),
      ),
    repeatedContent: [...groups]
      .filter(([, paths]) => paths.size > 1)
      .map(([key, paths]) => {
        const [app, build, state, locale, width, height] = JSON.parse(key);
        return { app, build, state, locale, width, height, routes: [...paths].sort() };
      }),
  };
}

function instances(node: Raw, out = new Set<string>()) {
  if (node.kind === "instance" && typeof node.component === "string") out.add(node.component);
  for (const child of node.children ?? []) instances(child, out);
  return out;
}

// Reuse is opt-in, and only for a trusted, local report. The checksum detects
// accidental edits. It is not a signature or authorization to load outside data.
function toolIdentity(binary: string) {
  try {
    const node = (process.env.PATH ?? "")
      .split(delimiter)
      .flatMap((dir) => ["node", "node.exe"].map((name) => join(dir, name)))
      .find((path) => statSync(path, { throwIfNoEntry: false })?.isFile());
    if (!node) return null;
    return hash(
      JSON.stringify([
        process.platform,
        process.arch,
        process.version,
        process.env.RUST_MIN_STACK,
        // The harness may run via an absolute Node path while the CLI
        // resolves its sandbox worker through PATH. Bind both binaries.
        ...[
          ...new Set([
            binary,
            realpathSync(process.execPath),
            realpathSync(node),
            import.meta.filename,
            join(import.meta.dirname, "viewer-replay.mts"),
          ]),
        ].map((file) => hash(readFileSync(file))),
      ]),
    );
  } catch {
    return null;
  }
}

function sidecars(archive: string) {
  const files = readdirSync(archive)
    .filter((file) => file.startsWith("asset-") || file === "snapshot.json")
    .sort();
  const snapshot = join(archive, "snapshot.json");
  const metadata = existsSync(snapshot) ? read(snapshot) : null;
  const manifest =
    metadata?.projectRoot && join(metadata.projectRoot, metadata.app || "", "dui.json");
  const paths = [
    ...files.map((file) => join(archive, file)),
    ...(manifest && existsSync(manifest) ? [manifest] : []),
  ];
  return hash(JSON.stringify(paths.map((file) => [file, hash(readFileSync(file))])));
}

// The release plan can reproduce this identity from the input bundle alone.
// Never publish host paths, request URLs, slot values or asset names.
export function inputEvidence(inputs?: string) {
  if (!inputs) return { inputsHash: null, inputAssetsHash: null };
  const bytes = readFileSync(inputs);
  const parameters = JSON.parse(bytes.toString("utf8"));
  const files = new Set<string>();
  for (const asset of Object.values<Raw>(parameters?.assets ?? {})) {
    if (asset?.value !== undefined || typeof asset?.file !== "string") continue;
    const file = asset.file;
    if (!file || isAbsolute(file) || file.includes("\\") || file.split("/").includes(".."))
      throw new Error("Input asset must stay inside its archive");
    files.add(file);
  }
  const root = realpathSync(dirname(inputs));
  const assets = [...files].sort().map((file) => {
    const target = realpathSync(join(root, file));
    const path = relative(root, target);
    if (
      isAbsolute(path) ||
      path === ".." ||
      path.startsWith(".." + sep) ||
      !statSync(target).isFile()
    )
      throw new Error("Input asset must stay inside its archive");
    return [file, hash(readFileSync(target))];
  });
  return {
    inputsHash: hash(bytes),
    inputAssetsHash: assets.length ? hash(JSON.stringify(assets)) : null,
  };
}

function previousRows(file?: string) {
  const previous = new Map<string, Raw>();
  if (!file) return previous;
  const saved = read(file);
  if (saved.version !== 1 || !Array.isArray(saved.rows))
    throw new Error("Expected viewer coverage v1");
  for (const { evidenceKey, checksum, reused: _reused, ...row } of saved.rows) {
    if (
      row.execution === "executed" &&
      evidenceKey &&
      checksum === hash(JSON.stringify([evidenceKey, row]))
    )
      previous.set(evidenceKey, row);
  }
  return previous;
}

function nonemptyStrings(value: unknown) {
  return (
    Array.isArray(value) &&
    value.length > 0 &&
    value.every((v) => typeof v === "string" && v.trim())
  );
}

type Filter = {
  // Apply this only to execution. Discovery, same-origin link checks and
  // model inventories still need the complete set of paths.
  selectedCase?: (row: Job & { app: string; state: string }) => boolean;
  app?: string;
  route?: string;
  jobs?: number;
  reuse?: string;
  planOnly?: boolean;
};
// Match the CLI's project_app_root_near_model and mapped_document_binding.
// The archive sidecar travels with the model. The outer map report alone
// cannot prove which root will own the document in an isolated replay.
function mountedRoot(archive: string, root: string, id: string) {
  try {
    const snapshot = read(join(archive, "snapshot.json"));
    const app = snapshot.app ?? "";
    if (
      typeof snapshot.projectRoot === "string" &&
      isAbsolute(snapshot.projectRoot) &&
      typeof app === "string" &&
      !app.includes("\\") &&
      !isAbsolute(app) &&
      !app.startsWith("./") &&
      !app.split("/").includes("..")
    ) {
      const candidate = resolve(realpathSync(snapshot.projectRoot), app);
      if (statSync(candidate).isDirectory() && realpathSync(root) === candidate) return candidate;
    }
  } catch {
    // Keep missing files, malformed metadata and local paths out of reports.
  }
  throw new Error("Site prefix requires the mapped application root: " + id);
}

export async function collect(file: string, filter: Filter = {}, execute: typeof replay = replay) {
  const spec = read(file);
  const dir = dirname(file);
  const binary = resolve(process.env.DUI_BIN ?? join(import.meta.dirname, "../target/debug/dui"));
  const binaryHash = existsSync(binary) ? hash(readFileSync(binary)) : null;
  const jobs = filter.jobs ?? 1;
  if (!Number.isInteger(jobs) || jobs < 1 || jobs > 3) throw new Error("Expected --jobs=1, 2 or 3");
  const previous = previousRows(filter.reuse);
  const tool = toolIdentity(binary);
  const sizes: [number, number][] = spec.viewports ?? [
    [390, 844],
    [1440, 920],
  ];
  if (
    !Array.isArray(sizes) ||
    !sizes.length ||
    sizes.some(
      (s) =>
        !Array.isArray(s) || s.length !== 2 || s.some((n) => !Number.isSafeInteger(n) || n <= 0),
    ) ||
    new Set(sizes.map((s) => s.join("x"))).size !== sizes.length
  )
    throw new Error("Expected unique positive viewport pairs");
  const apps: App[] = spec.apps;
  if (!Array.isArray(apps) || !apps.length || new Set(apps.map((a) => a.id)).size !== apps.length)
    throw new Error("Expected unique application IDs");
  const rows: Raw[] = [];
  const projects: Raw[] = [];
  let selected = 0;
  for (const app of apps) {
    if (
      !app.id ||
      !app.language ||
      !app.map ||
      app.times?.some((t) => !Number.isSafeInteger(t) || t < 0) ||
      new Set(app.times).size !== (app.times ?? []).length
    )
      throw new Error("Invalid app, language or time selection");
    for (const [route, expected] of Object.entries(app.expect ?? {})) {
      if (
        !expected ||
        Array.isArray(expected) ||
        typeof expected !== "object" ||
        ("heading" in expected && "headings" in expected) ||
        Object.entries(expected).some(([key, value]) => {
          if (key === "controlsByViewport")
            return (
              !value ||
              typeof value !== "object" ||
              Array.isArray(value) ||
              !Object.keys(value).length ||
              Object.entries(value).some(
                ([viewport, names]) =>
                  !sizes.some(([w, h]) => viewport === w + "x" + h) || !nonemptyStrings(names),
              )
            );
          if (key === "links" || key === "controls" || key === "headings")
            return !nonemptyStrings(value);
          return (
            !["heading", "locale", "source"].includes(key) ||
            typeof value !== "string" ||
            !value.trim()
          );
        })
      )
        throw new Error("Invalid viewer expectation: " + route);
    }
    const sitePrefix = app.sitePrefix;
    if (
      sitePrefix !== undefined &&
      (typeof sitePrefix !== "string" || app.assetPrefix !== undefined)
    )
      throw new Error("Specify a single asset prefix or site prefix");
    const assetPrefix = sitePrefix ?? app.assetPrefix;
    if (
      assetPrefix !== undefined &&
      (typeof assetPrefix !== "string" ||
        assetPrefix.length > 1024 ||
        !/^\/(?:[a-zA-Z0-9._~-]+\/)+$/.test(assetPrefix) ||
        assetPrefix.split("/").some((part) => part === "." || part === ".."))
    )
      throw new Error("Expected a canonical asset prefix such as /site/v1/");
    const origin = app.origin;
    if (
      origin !== undefined &&
      (typeof origin !== "string" ||
        !/^https?:\/\//.test(origin) ||
        new URL(origin).origin !== origin)
    )
      throw new Error("Expected an HTTP(S) origin without credentials, path or query");
    if (app.inputs !== undefined && (typeof app.inputs !== "string" || !app.inputs.trim()))
      throw new Error("Expected an inputs file");
    if (
      app.stylesheetCache !== undefined &&
      (typeof app.stylesheetCache !== "string" || !app.stylesheetCache.trim())
    )
      throw new Error("Expected a stylesheet cache directory");
    const cacheRoot = app.stylesheetCache && resolve(dir, app.stylesheetCache);
    const stylesheetCache = cacheRoot ? stylesheetSnapshot(cacheRoot) : undefined;
    const override = app.inputs && realpathSync(resolve(dir, app.inputs));
    const report = read(resolve(dir, app.map));
    const archive = resolve(dirname(resolve(dir, app.map)), report.output);
    const model = join(archive, "source-model.json");
    const inputs = selectedInputs(model, override);
    const { inputsHash, inputAssetsHash } = inputEvidence(inputs);
    const root = resolve(dir, app.root ?? join(archive, "browserless-next"));
    const mount = sitePrefix ? mountedRoot(archive, root, app.id) : undefined;
    const modelBytes = readFileSync(model);
    const source = JSON.parse(modelBytes.toString("utf8"));
    const plans = plan(app, source.screens, report.cells ?? [], sizes);
    const paths = new Set(plans.filter((p) => !p.blocked).map((p) => p.job.route));
    const byComponent = new Map<string, Raw>(source.components.map((c: Raw) => [c.id, c]));
    let build: string | null = null;
    try {
      build = digest(root);
    } catch {
      /* A missing build is still a discovery result. */
    }
    if (app.build !== undefined && (!build || app.build !== build))
      throw new Error("Build digest mismatch: " + app.id);
    const modelHash = hash(modelBytes);
    const components = source.components.map((c: Raw) => ({
      id: c.id,
      instances: [...instances(c.root)].sort(),
      slots: (c.slots ?? []).map((slot: Raw) => ({ id: slot.id, kind: slot.kind })),
    }));
    const inventory = source.screens.map((s: Screen) => ({
      screen: s.id,
      route: s.route ?? s.routeTemplate,
      component: s.component,
      source: s.location?.file,
      line: s.location?.line,
      instances: [...instances(byComponent.get(s.component)?.root ?? {})].sort(),
    }));
    projects.push({
      app: app.id,
      revision: report.snapshot?.commit,
      build,
      modelHash,
      inputEvidenceVersion: stylesheetCache ? 2 : 1,
      stylesheetCacheHash: stylesheetCache?.hash ?? null,
      inputsHash,
      inputAssetsHash,
      originHash: origin ? hash(origin) : null,
      assetPrefixHash: app.assetPrefix ? hash(app.assetPrefix) : null,
      sitePrefixHash: sitePrefix ? hash(sitePrefix) : null,
      inventory,
      components,
    });
    const assets = tool && build ? sidecars(archive) : null;
    const identity =
      tool &&
      build &&
      hash(
        JSON.stringify([
          tool,
          app.id,
          report.snapshot?.commit,
          model,
          modelHash,
          assets,
          root,
          Boolean(app.root),
          inputs,
          inputsHash,
          inputAssetsHash,
          stylesheetCache?.hash ?? null,
          origin,
          ...(sitePrefix ? ["site", sitePrefix] : assetPrefix ? [assetPrefix] : []),
          build,
          [...paths],
          Object.keys(app.expect ?? {}).sort(),
        ]),
      );
    const results: Raw[] = [];
    let next = 0;
    async function worker() {
      while (next < plans.length) {
        const index = next++;
        const entry = plans[index];
        const active =
          (!filter.app || app.id === filter.app) &&
          (!filter.route || entry.job.route === filter.route) &&
          (!filter.selectedCase ||
            filter.selectedCase({ app: app.id, ...entry.job, state: stateName(entry.job) }));
        if (active) selected++;
        if (!entry.blocked && !byComponent.has(entry.job.component))
          entry.blocked = "missing-component";
        if (!entry.blocked && !build) entry.blocked = "missing-build";
        const run = !filter.planOnly && active && !entry.blocked;
        const evidenceKey = run && identity ? hash(JSON.stringify([identity, entry])) : null;
        const saved = evidenceKey && previous.get(evidenceKey);
        const raw =
          run && !saved
            ? await execute(binary, model, entry.job, app.root ? root : undefined, {
                origin,
                assetPrefix: app.assetPrefix,
                sitePrefix,
                inputs,
                stylesheetCache,
              })
            : undefined;
        if (
          origin &&
          raw?.status === "executed" &&
          raw.details?.input?.baseUrl !==
            origin + (sitePrefix?.slice(0, -1) ?? "") + entry.job.route
        )
          entry.blocked = "origin-mismatch";
        if (
          raw?.status === "executed" &&
          (raw.details?.input?.assetPrefix !== assetPrefix ||
            raw.details?.input?.sitePrefix !== sitePrefix)
        )
          entry.blocked = "asset-prefix-mismatch";
        const row = saved || { app: app.id, build, ...assess(entry, raw, paths, root, app) };
        results[index] =
          evidenceKey && row.execution === "executed"
            ? {
                ...row,
                evidenceKey,
                checksum: hash(JSON.stringify([evidenceKey, row])),
                reused: Boolean(saved),
              }
            : row;
      }
    }
    await Promise.all(Array.from({ length: jobs }, worker));
    if (mount && mountedRoot(archive, root, app.id) !== mount)
      throw new Error("Site prefix root changed during replay: " + app.id);
    rows.push(...results);
    const after = inputEvidence(selectedInputs(model, override));
    if (
      build &&
      (digest(root) !== build ||
        hash(readFileSync(model)) !== modelHash ||
        (cacheRoot && stylesheetSnapshot(cacheRoot).hash !== stylesheetCache?.hash) ||
        after.inputsHash !== inputsHash ||
        after.inputAssetsHash !== inputAssetsHash ||
        (assets && sidecars(archive) !== assets))
    )
      throw new Error("Replay inputs changed during execution: " + app.id);
  }
  if (tool && toolIdentity(binary) !== tool)
    throw new Error("Replay tools changed during execution");
  if (!selected) throw new Error("No matching viewer cases");
  if (binaryHash && hash(readFileSync(binary)) !== binaryHash)
    throw new Error("Viewer binary changed during execution");
  return { version: 1, binaryHash, projects, rows, summary: summarize(rows, projects) };
}

if (import.meta.main) {
  const [file, ...args] = process.argv.slice(2);
  if (file === "--summary" && args.length === 1) {
    const saved = read(args[0]);
    if (saved.version !== 1 || !Array.isArray(saved.rows))
      throw new Error("Expected viewer coverage v1");
    console.log(JSON.stringify(summarize(saved.rows, saved.projects), null, 2));
  } else {
    if (!file || args.some((a) => !/^--(route|app|reuse|jobs)=.+/.test(a)))
      throw new Error(
        "Usage: node scripts/viewer-coverage.mts SPEC.json [--app=ID] [--route=/path] [--jobs=1|2|3] [--reuse=LOCAL.json]",
      );
    const report = await collect(realpathSync(file), {
      jobs: Number(args.find((a) => a.startsWith("--jobs="))?.slice(7) ?? 1),
      reuse: args.find((a) => a.startsWith("--reuse="))?.slice(8),
      app: args.find((a) => a.startsWith("--app="))?.slice(6),
      route: args.find((a) => a.startsWith("--route="))?.slice(8),
    });
    console.log(JSON.stringify(report, null, 2));
  }
}
