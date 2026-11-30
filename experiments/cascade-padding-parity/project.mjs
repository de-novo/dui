// Compare full v1 documents and check that adopted lengths came from a fresh transform.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expandCss } from "./expand.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(root, "cases.json"), "utf8"));
const paired = JSON.parse(readFileSync(join(root, "evidence/paired.json"), "utf8"));
const failures = [];
const fail = (message) => failures.push(message);

if (paired.mode !== "linked-execution") fail(`mode is ${paired.mode}`);
if (paired.lookupFile !== null) fail("paired report names a lookup file");
if (paired.extractorCall !== "extract_at_width") fail("extractor call");
if (paired.schema !== 1) fail("schema");

const overlay = readFileSync(join(root, "scratch-overlay/padding_expand.rs"), "utf8");
if (overlay.includes("expansions.json") || overlay.includes("decision-map")) {
  fail("scratch overlay names a lookup file");
}
const expandSource = readFileSync(join(root, "expand.mjs"), "utf8");
if (expandSource.includes("readFileSync") && expandSource.includes("expansions.json")) {
  fail("expand.mjs reads expansions.json");
}

function sha256(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function stable(value) {
  if (Array.isArray(value)) return value.map(stable);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, stable(value[key])]));
  }
  return value;
}

function sameJson(a, b) {
  return JSON.stringify(stable(a)) === JSON.stringify(stable(b));
}

function diffValues(stock, candidate, path, out) {
  if (out.length > 80) return;
  if (Object.is(stock, candidate)) return;
  const stockObj = stock && typeof stock === "object";
  const candidateObj = candidate && typeof candidate === "object";
  if (!stockObj || !candidateObj || Array.isArray(stock) !== Array.isArray(candidate)) {
    out.push({ path, stock, candidate });
    return;
  }
  if (Array.isArray(stock)) {
    const count = Math.max(stock.length, candidate.length);
    for (let index = 0; index < count; index += 1) {
      diffValues(stock[index], candidate[index], `${path}/${index}`, out);
    }
    return;
  }
  const keys = new Set([...Object.keys(stock), ...Object.keys(candidate)]);
  for (const key of [...keys].sort()) diffValues(stock[key], candidate[key], `${path}/${key}`, out);
}

function walk(node, visit) {
  if (!node || typeof node !== "object") return;
  if (Array.isArray(node)) {
    node.forEach((item) => walk(item, visit));
    return;
  }
  visit(node);
  for (const value of Object.values(node)) walk(value, visit);
}

function sliceAt(files, location) {
  if (!location || !Number.isInteger(location.start) || !Number.isInteger(location.end)) return null;
  const buf = files[location.file];
  if (!buf) return null;
  return buf.subarray(location.start, location.end).toString("utf8");
}

function styleRows(model, files) {
  const declarations = [];
  const unresolved = [];
  walk(model, (node) => {
    if (Array.isArray(node.style)) {
      for (const declaration of node.style) {
        const text = declaration.from?.text ?? null;
        const location = declaration.from?.location ?? null;
        const slice = sliceAt(files, location);
        declarations.push({
          property: declaration.property ?? null,
          value: declaration.value ?? null,
          text,
          location,
          sliceMatchesText: slice === text,
        });
      }
    }
    if (Array.isArray(node.unresolvedStyle)) {
      for (const item of node.unresolvedStyle) {
        const slice = sliceAt(files, item.location);
        unresolved.push({
          text: item.text ?? null,
          reason: item.reason ?? null,
          location: item.location ?? null,
          sliceMatchesText: slice === item.text,
        });
      }
    }
  });
  return { declarations, unresolved };
}

function declaredName(decl) {
  if (decl.property === "unparsed") return decl.value?.propertyId?.property ?? null;
  if (decl.property === "custom") return null;
  return decl.property;
}

function readSide(side) {
  if (!side || side.type !== "length-percentage") return { length: null, reason: `type-${side?.type ?? "missing"}` };
  const inner = side.value;
  if (inner?.type === "percentage") {
    const value = inner.value * 100;
    if (!Number.isFinite(value) || value < 0) return { length: null, reason: "percentage-range" };
    return { length: { kind: "length", value, unit: "percent" }, reason: "typed-length" };
  }
  if (inner?.type !== "dimension") return { length: null, reason: `inner-${inner?.type ?? "missing"}` };
  const unitName = inner.value?.unit;
  const value = inner.value?.value;
  if (!Number.isFinite(value)) return { length: null, reason: "nonfinite" };
  if (value < 0) return { length: null, reason: "negative-padding" };
  const units = { px: "px", rem: "rem", em: "em", pt: "pt" };
  if (!units[unitName]) return { length: null, reason: `unit-${unitName}` };
  return { length: { kind: "length", value, unit: units[unitName] }, reason: "typed-length" };
}

function expectedLength(decl, property) {
  if (!decl || decl.property === "unparsed" || decl.important === true) return null;
  const value = decl.value;
  const key = {
    padding: { paddingTop: "top", paddingEnd: "right", paddingBottom: "bottom", paddingStart: "left" },
    "padding-inline": { paddingStart: "inlineStart", paddingEnd: "inlineEnd" },
    "padding-block": { paddingTop: "blockStart", paddingBottom: "blockEnd" },
  }[decl.property];
  if (!key || !key[property]) return null;
  if (decl.property === "padding-left" || decl.property === "padding-right") return null;
  return readSide(value[key[property]]).length;
}

const rows = [];
let sliceChecks = 0;
let sliceMatches = 0;
let linkedExecutions = 0;
let sheetReads = 0;
let appliedReads = 0;

for (const item of spec.cases) {
  const project = paired.projects[item.id];
  if (!project) {
    fail(`missing project ${item.id}`);
    continue;
  }
  if (project.css !== item.css) fail(`${item.id} css bytes differ from cases.json`);
  if (project.cssSha256 !== sha256(item.css)) fail(`${item.id} css sha`);
  const audit = expandCss(Buffer.from(item.css));
  if (audit.version !== "1.33.0" || audit.packageName !== "lightningcss") {
    fail(`${item.id} audit version ${audit.version}`);
  }
  if (audit.lookupFile !== null) fail(`${item.id} audit lookup`);
  if (!audit.binding?.name?.startsWith("lightningcss-") || audit.binding.version !== "1.33.0") {
    fail(`${item.id} audit binding ${audit.binding?.name}`);
  }
  if (!audit.declarationsMatchVisitor || audit.transformCalls !== 1) fail(`${item.id} audit visitor`);
  for (const width of ["390", "1440"]) {
    const cell = project.widths[width];
    const stock = JSON.parse(cell.stockBytes);
    const candidate = JSON.parse(cell.candidateBytes);
    const files = {
      "built.css": Buffer.from(item.css),
      "App.tsx": Buffer.from(spec.tsx),
    };
    const stockRows = styleRows(stock, files);
    const candidateRows = styleRows(candidate, files);
    for (const row of [...stockRows.declarations, ...candidateRows.declarations, ...stockRows.unresolved, ...candidateRows.unresolved]) {
      sliceChecks += 1;
      if (row.sliceMatchesText) sliceMatches += 1;
      else fail(`${item.id} ${width} slice mismatch ${row.text}`);
    }
    const diffs = [];
    diffValues(stock, candidate, "", diffs);
    const execution = (cell.log ?? []).filter((entry) => entry.kind === "linked-execution");
    const reads = (cell.log ?? []).filter((entry) => entry.kind === "sheet-read");
    linkedExecutions += execution.length;
    sheetReads += reads.length;
    appliedReads += reads.filter((entry) => entry.applied === true).length;
    if (execution.length !== 1) fail(`${item.id} ${width} executions ${execution.length}`);
    const run = execution[0] ?? {};
    if (run.lookupFile !== null) fail(`${item.id} ${width} execution lookup`);
    if (run.version !== "1.33.0" || run.transformCalls !== 1) fail(`${item.id} ${width} execution proof`);
    if (run.cssSha256 !== project.cssSha256) fail(`${item.id} ${width} execution css sha`);
    if (run.executionId === audit.executionId) fail(`${item.id} ${width} reused audit execution id`);
    const extractDecls = (run.declarations ?? []).map((decl) => ({
      property: decl.property,
      value: decl.value,
      important: decl.important,
    }));
    const auditDecls = audit.declarations.map((decl) => ({
      property: decl.property,
      value: decl.value,
      important: decl.important,
    }));
    if (!sameJson(extractDecls, auditDecls)) fail(`${item.id} ${width} typed expansion != audit execution`);
    for (const read of reads) {
      if (read.lookupFile !== null) fail(`${item.id} ${width} sheet-read lookup`);
      if (read.executionId !== run.executionId) fail(`${item.id} ${width} sheet-read from a different execution`);
      if (read.kind !== "sheet-read") fail(`${item.id} sheet-read kind`);
    }
    if (item.group !== "control") {
      const typed = (run.declarations ?? []).filter((decl) => declaredName(decl) === reads[0]?.rule);
      for (const read of reads.filter((entry) => entry.applied === true)) {
        const decl = (run.declarations ?? []).find((entry) => declaredName(entry) === read.rule);
        const expected = expectedLength(decl, read.property);
        const modelRow = candidateRows.declarations.find((entry) => entry.property === read.property);
        if (!expected || !sameJson(modelRow?.value, expected)) {
          fail(`${item.id} ${width} ${read.property} model did not consume the typed side`);
        }
        if (!sameJson(read.detail?.length, expected)) {
          fail(`${item.id} ${width} ${read.property} log length != typed side`);
        }
      }
      for (const read of reads.filter((entry) => entry.applied === false && entry.detail?.length)) {
        const modelRow = candidateRows.declarations.find((entry) => entry.property === read.property);
        if (modelRow?.value?.kind === "length" && sameJson(modelRow.value, read.detail.length)) {
          fail(`${item.id} ${width} ${read.property} stored a side marked not applied`);
        }
      }
      if (reads.length === 0) fail(`${item.id} ${width} padding produced no sheet-read`);
      void typed;
    } else if (reads.length !== 0) {
      fail(`${item.id} ${width} control read a padding value`);
    }
    const rangeDiffs = diffs.filter((diff) => diff.path.includes("/from/location") || diff.path.endsWith("/from/text"));
    rows.push({
      id: item.id,
      group: item.group,
      width: Number(width),
      cssBytes: Buffer.byteLength(item.css),
      identical: diffs.length === 0,
      diffCount: diffs.length,
      rangeDiffCount: rangeDiffs.length,
      stockSha256: sha256(cell.stockBytes),
      candidateSha256: sha256(cell.candidateBytes),
      diffs,
      stockStyle: stockRows.declarations,
      candidateStyle: candidateRows.declarations,
      executionId: run.executionId ?? null,
      binding: run.binding ?? null,
      sheetReads: reads.map((read) => ({
        rule: read.rule,
        property: read.property,
        applied: read.applied,
        reason: read.reason,
        sideReason: read.detail?.sideReason ?? read.detail?.observedReason ?? null,
        length: read.detail?.length ?? null,
        leftEqualsRight: read.detail?.leftEqualsRight ?? null,
        typedProperty: read.detail?.typedProperty ?? null,
      })),
    });
  }
}

const changed = rows.filter((row) => !row.identical);
const minimal = changed.reduce((best, row) => (best == null || row.cssBytes < best.cssBytes ? row : best), null);
const summary = {
  mode: "linked-execution",
  lookupFile: null,
  cases: spec.cases.length,
  identical: rows.filter((row) => row.identical).length,
  changed: changed.length,
  linkedExecutions,
  sheetReads,
  appliedReads,
  sliceChecks,
  sliceMatches,
  rowCount: rows.length,
  minimalCounterexample: minimal
    ? {
        id: minimal.id,
        width: minimal.width,
        cssBytes: minimal.cssBytes,
        diffCount: minimal.diffCount,
        rangeDiffCount: minimal.rangeDiffCount,
        stockSha256: minimal.stockSha256,
        candidateSha256: minimal.candidateSha256,
      }
    : null,
  rows: rows.map((row) => ({
    ...row,
    diffs: row.diffs.slice(0, 12),
    diffTruncated: row.diffs.length > 12,
  })),
  failures,
};
writeFileSync(join(root, "evidence/summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
const expansions = {
  note: "Written after extract_at_width. The scratch extractor does not read this file.",
  lookup: false,
  rows: rows.map((row) => ({
    id: row.id,
    width: row.width,
    executionId: row.executionId,
    binding: row.binding,
    sheetReads: row.sheetReads,
  })),
};
writeFileSync(join(root, "evidence/expansions.json"), `${JSON.stringify(expansions, null, 2)}\n`);
if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`rows ${rows.length} identical ${summary.identical} changed ${summary.changed} executions ${linkedExecutions}`);
