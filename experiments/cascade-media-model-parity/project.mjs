// Reduce the two extract_at_width passes to byte identity, values, provenance, and lookup proof.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const spec = JSON.parse(readFileSync(join(root, "cases.json"), "utf8"));
const capture = JSON.parse(readFileSync(join(root, "evidence/capture.json"), "utf8"));
const paired = JSON.parse(readFileSync(join(root, "evidence/paired.json"), "utf8"));
const map = JSON.parse(readFileSync(join(root, "evidence/decision-map.json"), "utf8"));
const failures = [];
const fail = (message) => failures.push(message);

if (capture.mode !== "capture") fail(`capture mode is ${capture.mode}`);
if (paired.mode !== "map") fail(`paired mode is ${paired.mode}`);
if (capture.extractorCall !== "extract_at_width" || paired.extractorCall !== "extract_at_width") {
  fail("extractor call is not extract_at_width");
}
if (map.lightningcss?.version !== "1.33.0") fail(`lightningcss ${map.lightningcss?.version}`);

function sha256(text) {
  return createHash("sha256").update(text, "utf8").digest("hex");
}

function parseModel(bytes) {
  return JSON.parse(bytes);
}

function sameJson(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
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

function rowsFrom(model, files) {
  const declarations = [];
  const unresolved = [];
  walk(model, (node) => {
    if (Array.isArray(node.style)) {
      for (const declaration of node.style) {
        const location = declaration.from?.location ?? null;
        const text = declaration.from?.text ?? null;
        const slice = sliceAt(files, location);
        declarations.push({
          property: declaration.property ?? null,
          value: declaration.value ?? null,
          syntax: declaration.from?.syntax ?? null,
          text,
          location,
          slice,
          sliceMatchesText: slice === text,
        });
      }
    }
    if (Array.isArray(node.unresolvedStyle)) {
      for (const item of node.unresolvedStyle) {
        const slice = sliceAt(files, item.location);
        unresolved.push({
          syntax: item.syntax ?? null,
          text: item.text ?? null,
          reason: item.reason ?? null,
          location: item.location ?? null,
          slice,
          sliceMatchesText: slice === item.text,
        });
      }
    }
  });
  return { declarations, unresolved };
}

function classify(byteIdentical, calls, skips, error) {
  if (error) return byteIdentical ? "sheet-rejected" : "sheet-rejected-differs";
  const called = calls.length > 0;
  const decisionsDiffer = calls.some((call) => call.mapVerdict !== call.pinnedVerdict);
  if (!called && skips.length > 0 && byteIdentical) return "skipped";
  if (!called && skips.length > 0 && !byteIdentical) return "skipped-model-differs";
  if (called && !decisionsDiffer && byteIdentical) return "identical-execution";
  if (called && decisionsDiffer && !byteIdentical) return "changed";
  if (called && decisionsDiffer && byteIdentical) return "decision-diff-model-identical";
  if (called && !decisionsDiffer && !byteIdentical) return "same-decision-model-differs";
  if (!called && skips.length === 0 && byteIdentical) return "no-media-event";
  return "unclassified";
}

const lookups = [];
const cases = [];
const tsxHashes = new Set();
let captureIdentical = 0;
let captureTotal = 0;

for (const item of spec.cases) {
  const captured = capture.projects[item.id];
  const measured = paired.projects[item.id];
  if (!captured || !measured) {
    fail(`missing project ${item.id}`);
    continue;
  }
  if (captured.query !== item.query || measured.query !== item.query) fail(`${item.id} query drifted`);
  if (!captured.css.includes(spec.baseRule) || !captured.css.includes(spec.mediaRule)) {
    fail(`${item.id} declarations drifted`);
  }
  if (captured.css !== measured.css) fail(`${item.id} css differs between passes`);
  if (![...captured.css].every((char) => char.charCodeAt(0) < 128)) fail(`${item.id} css is not ascii`);
  tsxHashes.add(captured.tsxSha256);
  if (captured.tsxSha256 !== measured.tsxSha256) fail(`${item.id} tsx hash differs between passes`);

  const widths = {};
  for (const width of spec.widths) {
    const key = String(width);
    const captureWidth = captured.widths[key];
    const pairedWidth = measured.widths[key];
    captureTotal += 1;
    if (captureWidth.stockBytes === captureWidth.candidateBytes) captureIdentical += 1;
    else fail(`${item.id} ${width} capture arm is not byte-identical to stock`);
    if (captureWidth.stockBytes !== pairedWidth.stockBytes) {
      fail(`${item.id} ${width} stock bytes changed between passes`);
    }
    for (const event of captureWidth.log) {
      if (event.event === "call" && event.lookup !== "capture") {
        fail(`${item.id} ${width} capture lookup ${event.lookup}`);
      }
    }

    const calls = pairedWidth.log.filter((event) => event.event === "call");
    const queries = pairedWidth.log.filter((event) => event.event === "query");
    const skips = pairedWidth.log.filter((event) => event.event === "skip");
    if (calls.length !== queries.length) {
      fail(`${item.id} ${width} calls ${calls.length} queries ${queries.length}`);
    }
    for (const call of calls) {
      const entry = map.entries?.[call.raw]?.[key];
      const proof = {
        id: item.id,
        width,
        raw: call.raw,
        lookup: call.lookup,
        mapVerdict: call.mapVerdict,
        pinnedVerdict: call.pinnedVerdict,
        reason: call.reason,
        op: call.op,
        threshold: call.threshold,
        negate: call.negate,
        entry: entry ?? null,
        ok: false,
      };
      if (call.lookup !== "hit" || !entry) {
        fail(`${item.id} ${width} lookup ${call.lookup} for ${JSON.stringify(call.raw)}`);
      } else if (
        entry.verdict !== call.mapVerdict ||
        entry.reason !== call.reason ||
        entry.op !== call.op ||
        entry.negate !== call.negate ||
        !sameJson(entry.threshold, call.threshold)
      ) {
        fail(`${item.id} ${width} log does not match map for ${JSON.stringify(call.raw)}`);
      } else if (!queries.some((query) => query.raw === call.raw)) {
        fail(`${item.id} ${width} call raw was not noted as the query node`);
      } else {
        proof.ok = true;
      }
      lookups.push(proof);
    }
    if (skips.length > 0 && (calls.length > 0 || queries.length > 0)) {
      fail(`${item.id} ${width} mixed skip and call`);
    }

    const stock = parseModel(pairedWidth.stockBytes);
    const candidate = parseModel(pairedWidth.candidateBytes);
    const byteIdentical = pairedWidth.stockBytes === pairedWidth.candidateBytes;
    const error = Boolean(stock.error || candidate.error);
    if (!error) {
      for (const arm of [stock, candidate]) {
        if (arm.schemaVersion !== 1) fail(`${item.id} ${width} schema ${arm.schemaVersion}`);
        if (arm.extractor?.name !== "dui-lang-typescript" || arm.extractor?.version !== "0.2.0") {
          fail(`${item.id} ${width} extractor ${arm.extractor?.name} ${arm.extractor?.version}`);
        }
      }
    }
    const changes = [];
    diffValues(stock, candidate, "", changes);
    const files = {
      "built.css": Buffer.from(measured.css, "utf8"),
      "App.tsx": readFileSync(join(root, "fixtures", item.id, "App.tsx")),
    };
    const stockRows = error ? null : rowsFrom(stock, files);
    const candidateRows = error ? null : rowsFrom(candidate, files);
    const raws = calls.map((call) => call.raw);
    widths[key] = {
      byteIdentical,
      stockSha256: sha256(pairedWidth.stockBytes),
      candidateSha256: sha256(pairedWidth.candidateBytes),
      stockBytes: pairedWidth.stockBytes.length,
      candidateBytes: pairedWidth.candidateBytes.length,
      class: classify(byteIdentical, calls, skips, error),
      error: error ? { stock: stock.error ?? null, candidate: candidate.error ?? null } : null,
      authoredQuery: item.query,
      raws,
      rawEqualsAuthored: raws.length > 0 && raws.every((raw) => raw === item.query),
      nodeKinds: queries.map((query) => query.nodeKind),
      calls: calls.map((call) => ({
        raw: call.raw,
        lookup: call.lookup,
        mapVerdict: call.mapVerdict,
        pinnedVerdict: call.pinnedVerdict,
        reason: call.reason,
        op: call.op,
        threshold: call.threshold,
        negate: call.negate,
      })),
      skips: skips.map((skip) => ({
        children: skip.children.map((child) => ({
          kind: child.kind,
          text: child.text,
          textEqualsAuthored: child.text === item.query,
        })),
      })),
      changeCount: changes.length,
      changes,
      stock: stockRows,
      candidate: candidateRows,
    };
  }
  cases.push({
    id: item.id,
    group: item.group,
    query: item.query,
    cssSha256: measured.cssSha256,
    tsxSha256: measured.tsxSha256,
    widths,
  });
}

if (tsxHashes.size !== 1) fail(`tsx hashes ${[...tsxHashes].join(",")}`);

const byClass = {};
const byGroup = {};
for (const item of cases) {
  byGroup[item.group] ??= { widths: 0, byteIdentical: 0, changed: 0, skipped: 0, identicalExecution: 0 };
  for (const width of Object.values(item.widths)) {
    byClass[width.class] = (byClass[width.class] ?? 0) + 1;
    byGroup[item.group].widths += 1;
    if (width.byteIdentical) byGroup[item.group].byteIdentical += 1;
    if (width.class === "changed") byGroup[item.group].changed += 1;
    if (width.class === "skipped") byGroup[item.group].skipped += 1;
    if (width.class === "identical-execution") byGroup[item.group].identicalExecution += 1;
  }
}

const summary = {
  captureMatchesStock: { identical: captureIdentical, total: captureTotal },
  lightningcss: map.lightningcss,
  mapKeys: Object.keys(map.entries).length,
  authoredOutsideMap: map.authored.filter((item) => !item.inLookupMap).map((item) => ({
    id: item.id,
    query: item.query,
  })),
  sharedTsxSha256: [...tsxHashes][0] ?? null,
  declarations: { base: spec.baseRule, media: spec.mediaRule },
  byClass,
  byGroup,
  lookupProof: {
    calls: lookups.length,
    ok: lookups.filter((item) => item.ok).length,
  },
  failures,
  cases,
};

writeFileSync(join(root, "evidence/summary.json"), `${JSON.stringify(summary, null, 2)}\n`);
writeFileSync(join(root, "evidence/lookups.json"), `${JSON.stringify(lookups, null, 2)}\n`);
const brief = {
  captureMatchesStock: summary.captureMatchesStock,
  byClass,
  byGroup,
  lookupProof: summary.lookupProof,
  failures,
  mapKeys: summary.mapKeys,
  authoredOutsideMap: summary.authoredOutsideMap,
};
process.stdout.write(`${JSON.stringify(brief, null, 2)}\n`);
if (failures.length > 0) process.exit(1);
