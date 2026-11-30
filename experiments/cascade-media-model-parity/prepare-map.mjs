// Build the typed decision map from raw strings captured on the scratch extractor.
// Lightning CSS runs here, before the map pass. It does not run inside extract_at_width.
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const measured = join(root, "candidate.mjs");
copyFileSync(join(root, "../cascade-media-parity/candidate.mjs"), measured);
const candidate = await import(pathToFileURL(measured).href);

const capture = JSON.parse(readFileSync(join(root, "evidence/capture.json"), "utf8"));
const spec = JSON.parse(readFileSync(join(root, "cases.json"), "utf8"));
if (capture.mode !== "capture") {
  throw new Error(`capture.json mode is ${capture.mode}`);
}

const raws = new Set();
for (const project of Object.values(capture.projects)) {
  for (const width of Object.values(project.widths)) {
    for (const event of width.log) {
      if (event.event === "call" || event.event === "query") raws.add(event.raw);
    }
  }
}

function cell(raw, width) {
  const result = candidate.evaluate(raw, width);
  return {
    verdict: result.verdict,
    reason: result.reason,
    op: result.op ?? null,
    threshold: result.threshold ?? null,
    negate: result.negate ?? null,
  };
}

const entries = {};
const typed = {};
for (const raw of [...raws].sort()) {
  const record = candidate.typedRecord(raw);
  typed[raw] = {
    thrown: record.thrown,
    warnings: record.warnings,
    typed: record.typed,
    reason: record.reason,
    mediaRules: record.mediaRules,
  };
  entries[raw] = {};
  for (const width of spec.widths) {
    entries[raw][String(width)] = cell(raw, width);
  }
}

const authored = spec.cases.map((item) => {
  const record = candidate.typedRecord(item.query);
  const byWidth = {};
  for (const width of spec.widths) byWidth[String(width)] = cell(item.query, width);
  return {
    id: item.id,
    group: item.group,
    query: item.query,
    inLookupMap: Object.hasOwn(entries, item.query),
    byWidth,
    typed: {
      thrown: record.thrown,
      reason: record.reason,
      typed: record.typed,
    },
  };
});

const info = candidate.libraryInfo();
const map = {
  generator: "experiments/cascade-media-parity/candidate.mjs evaluate(), copied beside this package so Node resolves lightningcss from this package",
  policy:
    "boolean only for one all-query with a single finite non-negative px width feature; a not qualifier flips; every other typed shape is unknown",
  lightningcss: info,
  widths: spec.widths,
  key: "exact raw string passed to width_query; JSON object key equality",
  notLoadedDuringExtract: true,
  entries,
  typed,
  authored,
};

mkdirSync(join(root, "evidence"), { recursive: true });
writeFileSync(join(root, "evidence/decision-map.json"), `${JSON.stringify(map, null, 2)}\n`);
process.stdout.write(
  `map keys ${Object.keys(entries).length} authored ${authored.length} lightningcss ${info.version}\n`,
);
