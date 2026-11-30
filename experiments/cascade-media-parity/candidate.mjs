// One candidate: parsing-only delegation to Lightning CSS 1.33.0 typed media queries.
// A boolean is returned only for a single `all` query whose condition is one width
// feature with a finite, non-negative px length. `not` on that query flips it.
// Every other typed shape, including compounds, non-px units, calc(), and nested
// `not`, stays unknown. Lightning CSS source locations are recorded and not used.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { transform } from "lightningcss";

const root = dirname(fileURLToPath(import.meta.url));

export function libraryInfo() {
  const pkg = JSON.parse(readFileSync(join(root, "node_modules/lightningcss/package.json"), "utf8"));
  const modules = readdirSync(join(root, "node_modules"));
  const platforms = [];
  for (const name of modules) {
    if (!name.startsWith("lightningcss-")) continue;
    const platform = JSON.parse(readFileSync(join(root, "node_modules", name, "package.json"), "utf8"));
    platforms.push({ name: platform.name, version: platform.version, license: platform.license ?? null });
  }
  return {
    name: pkg.name,
    version: pkg.version,
    license: pkg.license ?? null,
    optionalDependencies: pkg.optionalDependencies ?? {},
    platforms,
  };
}

const PLAIN = { "min-width": ">=", "max-width": "<=", width: "=" };
const RANGE = {
  "greater-than-equal": ">=",
  "less-than-equal": "<=",
  "greater-than": ">",
  "less-than": "<",
  equal: "=",
};

function pxThreshold(value) {
  if (!value || typeof value !== "object") return { ok: false, reason: "missing-value" };
  if (value.type === "number" || value.type === "integer") {
    if (value.value === 0) return { ok: true, threshold: 0, via: value.type };
    return { ok: false, reason: "unitless-nonzero" };
  }
  if (value.type !== "length") return { ok: false, reason: `value-${value.type}` };
  const length = value.value;
  if (!length || length.type !== "value") {
    return { ok: false, reason: length?.type === "calc" ? "calc" : "unresolved-length" };
  }
  const inner = length.value;
  if (!inner || typeof inner !== "object") return { ok: false, reason: "bad-length" };
  if (inner.unit !== "px") return { ok: false, reason: `unit-${inner.unit ?? "none"}` };
  if (typeof inner.value !== "number" || !Number.isFinite(inner.value) || inner.value < 0) {
    return { ok: false, reason: "negative-or-nonfinite" };
  }
  return { ok: true, threshold: inner.value, via: "px" };
}

function featureOp(feature) {
  if (!feature || feature.type === "boolean") return { ok: false, reason: "boolean-feature" };
  if (feature.type === "interval") return { ok: false, reason: "interval" };
  const name = typeof feature.name === "string" ? feature.name : null;
  if (!name) return { ok: false, reason: "unnamed-feature" };
  if (feature.type === "plain") {
    const op = PLAIN[name];
    if (!op) return { ok: false, reason: `feature-${name}` };
    return { ok: true, op, value: feature.value, name };
  }
  if (feature.type === "range") {
    if (name !== "width") return { ok: false, reason: `range-${name}` };
    const op = RANGE[feature.operator];
    if (!op) return { ok: false, reason: `operator-${feature.operator}` };
    return { ok: true, op, value: feature.value, name };
  }
  return { ok: false, reason: `feature-type-${feature.type}` };
}

function compare(op, width, threshold) {
  if (op === ">=") return width >= threshold;
  if (op === "<=") return width <= threshold;
  if (op === ">") return width > threshold;
  if (op === "<") return width < threshold;
  return width === threshold;
}

export function parseQuery(query) {
  const css = `@media ${query} {\n  .x { color: red }\n}\n`;
  const seen = [];
  let thrown = null;
  let warnings = [];
  try {
    const result = transform({
      filename: "probe.css",
      code: Buffer.from(css),
      errorRecovery: false,
      visitor: {
        Rule(rule) {
          if (rule.type === "media") {
            seen.push({
              query: rule.value?.query ?? null,
              loc: rule.value?.loc ?? null,
            });
          }
          return undefined;
        },
      },
    });
    warnings = result.warnings ?? [];
  } catch (error) {
    thrown = error instanceof Error ? error.message : String(error);
  }
  return { css, seen, thrown, warnings };
}

function queryList(query) {
  if (Array.isArray(query)) return query;
  if (query && Array.isArray(query.mediaQueries)) return query.mediaQueries;
  return null;
}

function classify(parsed) {
  if (parsed.thrown) return { kind: "unknown", reason: "parse-error" };
  if (parsed.seen.length !== 1) return { kind: "unknown", reason: "media-rule-count" };
  const list = queryList(parsed.seen[0].query);
  if (!list || list.length !== 1) return { kind: "unknown", reason: "query-count" };
  const media = list[0];
  if (!media || media.raw) return { kind: "unknown", reason: "untyped-query" };
  const qualifier = media.qualifier ?? null;
  if (qualifier !== null && qualifier !== "not") return { kind: "unknown", reason: "qualifier" };
  if (media.mediaType !== "all") return { kind: "unknown", reason: "media-type" };
  const condition = media.condition ?? null;
  if (!condition || condition.type !== "feature") {
    return { kind: "unknown", reason: condition?.type ? `condition-${condition.type}` : "no-condition" };
  }
  const feature = featureOp(condition.value);
  if (!feature.ok) return { kind: "unknown", reason: feature.reason };
  const length = pxThreshold(feature.value);
  if (!length.ok) return { kind: "unknown", reason: length.reason };
  return {
    kind: "width",
    reason: "single-width-px",
    op: feature.op,
    threshold: length.threshold,
    negate: qualifier === "not",
    name: feature.name,
    via: length.via,
    loc: parsed.seen[0].loc,
  };
}

const parsedCache = new Map();

export function evaluate(query, width) {
  let parsed = parsedCache.get(query);
  if (!parsed) {
    parsed = parseQuery(query);
    parsed.decision = classify(parsed);
    parsedCache.set(query, parsed);
  }
  const decision = parsed.decision;
  if (decision.kind !== "width") {
    return { verdict: "unknown", reason: decision.reason, loc: null };
  }
  const matched = compare(decision.op, width, decision.threshold) !== decision.negate;
  return {
    verdict: matched ? "matched" : "false",
    reason: decision.reason,
    op: decision.op,
    threshold: decision.threshold,
    negate: decision.negate,
    loc: decision.loc,
  };
}

export function typedRecord(query) {
  evaluate(query, 0);
  const parsed = parsedCache.get(query);
  return {
    thrown: parsed.thrown,
    warnings: parsed.warnings,
    typed: queryList(parsed.seen[0]?.query) ?? parsed.seen[0]?.query ?? null,
    loc: parsed.seen[0]?.loc ?? null,
    mediaRules: parsed.seen.length,
    reason: parsed.decision.reason,
  };
}
