// Replay the recorded SDK side. Only newly drawn GPUI comparisons can publish.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { adapterRoot, repoRoot } from "../chrome-models.mjs";
import { optionPath } from "../option-path.mts";
import { readProofs, writeHostProofs } from "../platform-proofs.mjs";
import { read } from "./flutter.mts";
import { eligible, summarize, type Score } from "./ledger.mts";

const home = join(repoRoot, ".github/pr-evidence/apple-metrics");
export const apple: {
  host: string;
  source: string;
  options: string[];
  groups: { picture: string; controls: Record<string, number> }[];
} = read(join(repoRoot, "adapters/render-gpui/scripts/metric-lengths/apple.json"));
export const catalyst: typeof apple = read(
  join(repoRoot, "adapters/render-gpui/scripts/metric-lengths/catalyst.json"),
);
const attributed = join(repoRoot, ".github/pr-evidence/apple-text-metrics");
export const variant = apple.host + "@metrics";

export function scoresFrom(text: string, groups = apple.groups): Score[] {
  const [header, ...lines] = text.trimEnd().split("\n");
  assert.equal(
    header,
    "viewport\tproperty\tunit\tbasis\tvalue\talternate\tomissionMarks\talternateMarks",
  );
  return lines.map((line) => {
    const fields = line.split("\t");
    assert.equal(fields.length, 8);
    const [size, property, unit] = fields;
    const group = groups.find((item) => Object.hasOwn(item.controls, property));
    assert.ok(group, "foreign Apple property");
    const amount = group.controls[property];
    const [width, height, scale] = size.split(/[x-]/).map(Number);
    assert.equal(size, width + "x" + height + "-" + scale);
    const [basis, value, changed, omission, difference] = fields.slice(3).map(Number);
    assert.equal(value, amount / basis);
    assert.equal(changed, (amount * 2) / basis);
    assert.ok(Number.isSafeInteger(omission) && Number.isSafeInteger(difference));
    return {
      width,
      height,
      scale,
      basis,
      value,
      changed,
      omission,
      difference,
      cell: "style." + property + "=length:" + unit,
      finding: "same picture as the proven " + group.picture + " (light) with " + amount + " dp",
    };
  });
}

export function replayApple(out: string) {
  assert.ok(!process.argv.includes("--host-data"), "use the committed SDK inputs");
  const tool = optionPath("--tool", join(adapterRoot, "target/debug/draw-models"));
  const run = (...args: string[]) =>
    execFileSync(process.execPath, args, { cwd: repoRoot, stdio: "inherit" });
  // These tests independently check the archived controls, including the old failure.
  run("--test", join(home, "inputs.test.mts"));
  run(join(home, "sizing.mts"), tool, out);
  run(join(home, "check.mts"), tool, out);
  assert.ok(
    fs.readFileSync(join(out, "images.tsv")).equals(fs.readFileSync(join(home, "images.tsv"))),
    "stale SDK image comparisons",
  );
  return scoresFrom(fs.readFileSync(join(out, "scores.tsv"), "utf8"));
}

export function replayCatalyst(out: string) {
  assert.ok(!process.argv.includes("--host-data"), "use the committed SDK inputs");
  const tool = optionPath("--tool", join(adapterRoot, "target/debug/draw-models"));
  execFileSync(process.execPath, [join(attributed, "check.mts"), tool, out], {
    cwd: repoRoot,
    stdio: "inherit",
  });
  for (const name of ["images.tsv", "fractions.tsv", "findings.json", "scores.tsv"]) {
    assert.ok(
      fs.readFileSync(join(out, name)).equals(fs.readFileSync(join(attributed, name))),
      "stale attributed text " + name,
    );
  }
  return scoresFrom(fs.readFileSync(join(out, "scores.tsv"), "utf8"), catalyst.groups);
}

export function appleLedger(rows: Score[], file?: string) {
  return ledger(apple, home, rows, file);
}

export function catalystLedger(rows: Score[], file?: string) {
  return ledger(catalyst, attributed, rows, file);
}

function ledger(manifest: typeof apple, home: string, rows: Score[], file?: string) {
  const { groups, ...entry } = manifest;
  const variant = entry.host + "@metrics";
  const findings = summarize(rows, groups, "light");
  // Bind every reported amount and effect to its independent, archived SDK control.
  assert.deepEqual(rows, scoresFrom(fs.readFileSync(join(home, "scores.tsv"), "utf8"), groups));
  eligible(findings, groups);
  const series: Record<string, Record<string, string>> = {};
  for (const { width, height, scale, cell } of rows) {
    const key = entry.host + " " + cell;
    const view = width + "x" + height + "@" + scale + "x";
    (series[key] ??= {})[view] = "equal";
  }
  for (const [key, views] of Object.entries(series)) {
    series[key] = Object.fromEntries(Object.entries(views).sort());
  }
  if (file) {
    writeHostProofs(variant, entry, findings, file);
    const result = readProofs(file);
    const all = { ...result.series, ...series };
    result.series = Object.fromEntries(
      Object.keys(all)
        .sort()
        .map((k) => [k, all[k]]),
    );
    fs.writeFileSync(file, JSON.stringify(result, null, 2) + "\n");
  } else {
    const result = readProofs();
    assert.deepEqual(result.hosts[variant], entry);
    assert.equal(
      Object.keys(result.cells).filter((key) => key.startsWith(variant + " ")).length,
      Object.keys(findings).length,
    );
    for (const [cell, finding] of Object.entries(findings)) {
      assert.equal(result.cells[variant + " " + cell], finding);
      const key = entry.host + " " + cell;
      assert.deepEqual(result.series?.[key], series[key]);
    }
  }
  return findings;
}
