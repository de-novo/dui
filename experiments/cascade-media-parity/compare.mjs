import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { queries, widths } from "./cases.mjs";
import { evaluate, libraryInfo, typedRecord } from "./candidate.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const binary = join(root, "baseline/target/release/width-query-baseline");
const cases = [];
for (const [group, query] of queries) {
  for (const width of widths) {
    cases.push({ group, query, width });
  }
}

const baselineRun = spawnSync(binary, [], {
  input: JSON.stringify(cases.map(({ query, width }) => ({ query, width }))),
  encoding: "utf8",
  maxBuffer: 64 * 1024 * 1024,
});
if (baselineRun.status !== 0) {
  process.stderr.write(baselineRun.stderr || "");
  process.stderr.write(baselineRun.stdout || "");
  process.exit(baselineRun.status || 1);
}
const baseline = JSON.parse(baselineRun.stdout);
if (baseline.results.length !== cases.length) {
  throw new Error(`baseline returned ${baseline.results.length} rows for ${cases.length} cases`);
}

const byGroup = {};
const byDirection = {};
const counterexamples = [];
let agree = 0;
for (let i = 0; i < cases.length; i += 1) {
  const item = cases[i];
  const left = baseline.results[i].verdict;
  const right = evaluate(item.query, item.width);
  const same = left === right.verdict;
  byGroup[item.group] ??= { cases: 0, agree: 0, counterexamples: 0 };
  byGroup[item.group].cases += 1;
  if (same) {
    agree += 1;
    byGroup[item.group].agree += 1;
    continue;
  }
  const direction = `${left}->${right.verdict}`;
  byDirection[direction] = (byDirection[direction] ?? 0) + 1;
  byGroup[item.group].counterexamples += 1;
  counterexamples.push({
    group: item.group,
    query: item.query,
    width: item.width,
    baseline: left,
    candidate: right.verdict,
    reason: right.reason,
    op: right.op ?? null,
    threshold: right.threshold ?? null,
    negate: right.negate ?? null,
    direction,
  });
}

const parses = queries.map(([group, query], index) => ({
  id: index + 1,
  group,
  query,
  ...typedRecord(query),
}));

const report = {
  scope: "predicate parity only; the candidate is not substituted into the extractor",
  candidate: {
    policy: "lightningcss typed media query; boolean only for one all-query with a single non-negative px width feature; qualifier not flips; every other typed shape is unknown; locations are not adopted",
    ...libraryInfo(),
  },
  baseline: {
    commit: baseline.commit,
    blob: baseline.blob,
    functionSha256: baseline.functionSha256,
    source: "git show of crates/dui-lang-typescript/src/style/built.rs at 0276127; fn width_query body is compiled, not reimplemented",
  },
  widths,
  counts: {
    queries: queries.length,
    widths: widths.length,
    cases: cases.length,
    agree,
    counterexamples: counterexamples.length,
    byGroup,
    byDirection,
  },
  counterexamples,
  parses,
};

const outDir = join(root, "evidence");
mkdirSync(outDir, { recursive: true });
writeFileSync(join(outDir, "predicate.json"), `${JSON.stringify(report, null, 2)}\n`);
process.stdout.write(
  `${JSON.stringify({ counts: report.counts, candidate: report.candidate, baseline: report.baseline }, null, 2)}\n`,
);
