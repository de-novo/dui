// Summarize a completed replay. Leave both the checked-in verdicts and the
// original captures untouched. The ordinary comparison remains authoritative.
import fs from "node:fs";
import assert from "node:assert/strict";
import { join } from "node:path";
const dir = process.argv[2];
const read = (file) => JSON.parse(fs.readFileSync(join(dir, file)));
const columns = [
  "width",
  "model",
  "comparison_px",
  "equal",
  "exact_window_px",
  "exact_line_px",
  "chrome_omitted_px",
  "chrome_contrast_px",
  "gpui_omitted_px",
  "gpui_contrast_px",
  "chrome_omitted_score",
  "chrome_contrast_score",
  "gpui_omitted_score",
  "gpui_contrast_score",
];
const rows = [columns];
const target = join(dir, "gpui");
fs.mkdirSync(target, { recursive: true });
for (const width of [390, 1440]) {
  const audit = read("audit-" + width + ".json");
  const comparison = read("results-" + width + ".json");
  const controls = read("controls-" + width + ".json");
  assert.equal(new Set(audit.map((row) => row.file)).size, 74);
  assert.equal(comparison.length, 74);
  assert.equal(controls.length, 94);
  for (const row of [...comparison, ...controls]) {
    assert.deepEqual(row.reported, []);
    assert.equal(row.undrawn, undefined);
    assert.ok(row.equal, row.name);
  }
  for (const { file, exact, dui, chrome, failure } of audit) {
    assert.equal(failure, undefined, file);
    const match = comparison.find((row) => row.name === file);
    rows.push([
      width,
      file,
      match.pixels,
      match.equal,
      exact.full,
      exact.ink,
      chrome.omission,
      chrome.contrast,
      dui.omission,
      dui.contrast,
      chrome.omissionScore,
      chrome.contrastScore,
      dui.omissionScore,
      dui.contrastScore,
    ]);
  }
  const file = "style.textDecorationInsetStart--length@percent.json";
  const sample = read("variants-" + width + "/manifest.json")[file];
  const shots = {
    after: "dui/" + file,
    before: "controls/dui/" + sample.reset,
    omitted: "controls/dui/" + sample.omitted,
    chrome: "chrome/" + file,
    contrast: "controls/dui/" + sample.contrast,
  };
  for (const [label, src] of Object.entries(shots))
    fs.copyFileSync(
      join(dir, String(width), src + ".png"),
      join(target, width + "-" + label + ".png"),
    );
}
assert.deepEqual(read("ledger-390.json"), read("ledger-1440.json"));
fs.writeFileSync(
  join(dir, "measurements.tsv"),
  rows.map((row) => row.join("\t")).join("\n") + "\n",
);
