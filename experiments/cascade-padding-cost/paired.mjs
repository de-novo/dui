import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { pathToFileURL } from "node:url";
const root = "/tmp/cascade-padding-cost";
const bin = "/tmp/cascade-padding-cost-target/release/cascade-padding-cost";
const css = {
  asymmetric: readFileSync(root + "/fixture/asymmetric/built.css"),
  symmetric: readFileSync(root + "/fixture/symmetric/built.css"),
};
const { expandCss } = await import(pathToFileURL(root + "/candidate-snapshot/expand.mjs").href);
const rows = [];
function stock(fixture) {
  const started = process.hrtime.bigint();
  const result = spawnSync(bin, ["once", root + "/fixture", fixture], { encoding: "utf8" });
  const nanos = Number(process.hrtime.bigint() - started);
  const parsed = JSON.parse(result.stdout);
  rows.push({ stage: "stock-process", fixture, nanos, status: result.status, modelSha256: parsed.modelSha256, innerNanos: parsed.nanos });
}
function library(fixture) {
  const started = process.hrtime.bigint();
  const report = expandCss(css[fixture]);
  const nanos = Number(process.hrtime.bigint() - started);
  rows.push({ stage: "library-warm", fixture, nanos, executionId: report.executionId, transformCalls: report.transformCalls, lookupFile: report.lookupFile, version: report.version });
}
for (let round = 0; round < 13; round += 1) {
  const record = round < 2 ? "warmup" : "sample";
  const plan = round % 2 === 0
    ? [["stock", "asymmetric"], ["library", "asymmetric"], ["library", "symmetric"], ["stock", "symmetric"]]
    : [["library", "asymmetric"], ["stock", "asymmetric"], ["stock", "symmetric"], ["library", "symmetric"]];
  for (const [kind, fixture] of plan) {
    const before = rows.length;
    if (kind === "stock") stock(fixture); else library(fixture);
    rows[rows.length - 1].record = record;
    rows[rows.length - 1].round = round;
  }
}
process.stdout.write(JSON.stringify(rows));
