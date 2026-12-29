// Development-only Compose replay. Only an unfiltered live run can write
// findings. No application or renderer reads these archived controls.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve, dirname } from "node:path";
import { option, repoRoot } from "../chrome-models.mjs";
import { readProofs, proofsPath, writeHostProofs } from "../platform-proofs.mjs";
import {
  allGroups,
  complete,
  screens,
} from "../../../../.github/pr-evidence/compose-style-controls/controls.mjs";
import { verifyClamps } from "../../../../.github/pr-evidence/compose-style-controls/clamps.mjs";
import { coverage } from "../../../../.github/pr-evidence/compose-style-controls/coverage.mjs";

const home = join(repoRoot, ".github/pr-evidence/compose-style-controls");
const host = "compose-styles";
export const variant = host + "@metrics";
const read = (file) => JSON.parse(fs.readFileSync(file));
const canonical = (value) => JSON.stringify(value, null, 2) + "\n";
const entry = {
  host,
  source: read(join(repoRoot, "rules/controls/measured/compose-styles.v1.json")).source,
  options: ["--metric-lengths"],
};
function pinned(file, hash) {
  const bytes = fs.readFileSync(join(home, file));
  assert.equal(
    createHash("sha256").update(bytes).digest("hex"),
    hash,
    "changed Compose evidence " + file,
  );
  return bytes.toString();
}
const triples = JSON.parse(
  pinned(
    "results/candidates.json",
    "a25fb170b13f780c01ef35661240be57c78d3591003a30fe16840bea9f39ebb5",
  ),
);
const baseline = JSON.parse(
  pinned("results/replay.json", "79d8a6ce2d05826f4051989326748544ce9d6980a6dd8186c6edc59448ac94d9"),
);
const stock = pinned(
  "results/controls.tsv",
  "1fe3ac6d9488f908825dc09fd0420f10c21aed0cac1b961575a8cfea366b43f0",
);
const views = screens.flatMap(([w, h]) => [1, 2].map((s) => w + "x" + h + "@" + s + "x")).sort();
const groups = allGroups();
const viewOf = (r) => r.width + "x" + r.height + "@" + r.scale + "x";

export function verifyCompose(report, observations) {
  const { cells } = coverage(report, read(join(repoRoot, "rules/render/web.json")), readProofs());
  assert.deepEqual(cells, Object.keys(triples));
  // The set of unregistered host gaps changes after publication. The proof
  // itself (including every measured quantity and negative) must not change.
  for (const field of ["cells", "scores", "rows", "failures"])
    assert.deepEqual(report[field], baseline[field], "changed Compose " + field);
  verifyClamps(report);
  assert.equal(observations, stock, "changed SDK verdicts");
  const equal = new Set(
    stock
      .trimEnd()
      .split("\n")
      .slice(1)
      .flatMap((line) => {
        const [w, h, s, id, status] = line.split("\t");
        return status === "equal" ? [w + "x" + h + "@" + s + "x " + id] : [];
      }),
  );
  const findings = {},
    series = {};
  for (const cell of cells) {
    const [property, form] = cell.slice(6).split("=");
    const g = groups.find((g) => g.property === property && g.names[0] === triples[cell][0][0]);
    assert.ok(g?.forms.includes(form), "unverified Compose form");
    assert.deepEqual(triples[cell], [g.names]);
    const rows = report.rows.filter((row) => row.series === g.series && row.cell === cell);
    assert.deepEqual(complete(rows), [cell]);
    const checks = {};
    for (const row of rows) {
      const view = viewOf(row);
      for (const name of g.names)
        assert.ok(equal.has(view + " " + name), "unproven native control " + name);
      checks[view] = "equal";
    }
    assert.deepEqual(Object.keys(checks).sort(), views);
    series[host + " " + cell] = Object.fromEntries(views.map((v) => [v, checks[v]]));
    findings[cell] =
      "same picture as the proven " + g.names[0] + " (light) with " + g.values[0] + " " + g.unit;
  }
  return { findings, series };
}

export function checkLedger(ledger, { findings, series }) {
  assert.deepEqual(ledger.hosts[variant], entry);
  const actual = Object.entries(ledger.cells).filter(([k]) => k.startsWith(variant + " "));
  assert.equal(actual.length, Object.keys(findings).length);
  for (const [cell, value] of Object.entries(findings))
    assert.equal(ledger.cells[variant + " " + cell], value);
  for (const [key, rows] of Object.entries(series)) assert.deepEqual(ledger.series?.[key], rows);
}

const sorted = (obj) =>
  Object.fromEntries(
    Object.keys(obj)
      .sort()
      .map((k) => [k, obj[k]]),
  );
function publish(file, proof) {
  const before = readProofs(file);
  if (fs.existsSync(file))
    assert.equal(
      fs.readFileSync(file, "utf8"),
      canonical(before),
      "noncanonical or duplicate ledger keys",
    );
  if (before.hosts[variant]) checkLedger(before, proof);
  else {
    assert.ok(!Object.keys(before.cells).some((k) => k.startsWith(variant + " ")));
    for (const k in proof.series)
      assert.ok(!before.series?.[k], "existing mandatory observation " + k);
  }
  const dir = fs.mkdtempSync(join(dirname(file), ".compose-"));
  try {
    const tmp = join(dir, "proofs.json");
    fs.writeFileSync(tmp, canonical(before));
    writeHostProofs(variant, entry, proof.findings, tmp);
    const next = readProofs(tmp);
    next.series = sorted({ ...before.series, ...proof.series });
    checkLedger(next, proof);
    for (const section of ["hosts", "cells", "series"])
      for (const [k, val] of Object.entries(before[section] ?? {}))
        assert.deepEqual(next[section][k], val);
    fs.writeFileSync(tmp, canonical(next));
    fs.renameSync(tmp, file);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
function stockFrom(out) {
  const lines = ["width\theight\tscale\tcase\tverdict\tmarks"];
  for (const [w, h] of screens)
    for (const scale of [1, 2])
      for (const row of read(join(out, w + "-" + scale + ".json"))) {
        assert.equal(row.scene, "light");
        lines.push([w, h, scale, row.id, row.verdict, row.pixels].join("\t"));
      }
  return lines.join("\n") + "\n";
}

export function runCompose() {
  const flags = process.argv.slice(2).filter((s) => s.startsWith("--"));
  assert.equal(new Set(flags).size, flags.length);
  for (const flag of flags)
    assert.ok(
      ["--host", "--metric-lengths", "--filter", "--tool", "--out", "--proofs"].includes(flag),
      "unknown flag " + flag,
    );
  const filter = option("--filter");
  if (flags.includes("--filter"))
    assert.ok(
      Object.values(triples).some(([names]) => names[0] === filter),
      "unknown Compose picture",
    );
  const record = flags.includes("--proofs");
  assert.ok(!(record && filter), "cannot publish a filtered run");
  const base = resolve(option("--out", "target/compose-lengths"));
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Compose proof directory", out);
  const fonts = resolve(process.env.DUI_DRAW_FONTS ?? "target/android-host/compose/drawn/fonts");
  const env = {
    ...process.env,
    DUI_DRAW_FONTS: fonts,
    DUI_DRAW_BOXES: "1",
    DUI_DRAW_FONT_UNITS: "1",
  };
  const run = (name, ...args) =>
    execFileSync(process.execPath, [join(home, name), ...args], {
      cwd: repoRoot,
      env,
      stdio: "inherit",
    });
  pinned("sha256.json", "fc119ffeaf80ed11714ed6a2f926a5856e3d64a17010381444c7504f6ccd2182");
  run("native-check.mjs");
  env.DUI_DRAW_FONTS = join(out, "fonts");
  fs.mkdirSync(env.DUI_DRAW_FONTS);
  for (const f of ["Roboto-Regular.ttf", "ComingSoon.ttf", "DroidSansFallback.ttf"]) {
    const from =
      f === "DroidSansFallback.ttf" ? join(repoRoot, "adapters/render-gpui/fonts") : fonts;
    fs.symlinkSync(join(from, f), join(env.DUI_DRAW_FONTS, f));
  }
  const tool = resolve(option("--tool", "target/debug/draw-models"));
  for (const name of ["compare.mjs", "replay.mjs"]) run(name, out, "--tool", tool);
  const proof = verifyCompose(read(join(out, "replay.json")), stockFrom(out));
  if (record) {
    const arg = option("--proofs");
    publish(arg && !arg.startsWith("--") ? resolve(arg) : proofsPath, proof);
  } else checkLedger(readProofs(), proof);
  const selected = Object.fromEntries(
    Object.entries(proof.findings).filter(
      ([, v]) => !filter || v.startsWith("same picture as the proven " + filter + " ("),
    ),
  );
  fs.writeFileSync(join(out, "equivalences.json"), canonical(selected));
  console.log(Object.keys(selected).length, "Compose equivalences, 0 direct additions");
}
