import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { recorded, redraw, baseline, target } from "./records.mts";
import { findings, report, measure } from "./check.mts";

const dir = process.argv[2];
const rows = recorded();
const scores = rows.map((row) => {
  const read = (name: string) => {
    const path = join(dir, name + ".png");
    if (!name.endsWith("-sdk")) report(row, JSON.parse(readFileSync(path + ".json", "utf8")));
    return readPng(path);
  };
  const sdk = read(row.id + "-sdk"),
    gpui = read(row.id);
  if (!redraw(row)) return measure(row, sdk, gpui, sdk, gpui, gpui);
  const base = baseline(row);
  return measure(row, sdk, gpui, read(base + "-sdk"), read(row.id + "-removed"), read(base));
});
const lines = [
  Object.keys(scores[0]).join("\t"),
  ...scores.map((s) => Object.values(s).join("\t")),
];
writeFileSync(join(dir, "scores.tsv"), lines.join("\n") + "\n");
const cells = findings(rows, scores);
const host = "swiftui-symbols";
const entry = {
  host,
  source:
    "SwiftUI ImageRenderer, macOS 26.5 (25F71), Xcode 26.6 (17F113), SDK 26.5, .github/pr-evidence/apple-symbol-modes/host.swift",
  options: [],
};
const proof = {
  hosts: { [host]: entry },
  cells: Object.fromEntries(Object.entries(cells).map(([key, note]) => [host + " " + key, note])),
};
writeFileSync(join(dir, "proofs.json"), JSON.stringify(proof, null, 2) + "\n");
console.log(
  rows.length,
  "pairs,",
  rows.filter(redraw).length,
  "redraws,",
  rows.filter(target).length,
  "visible natural-size overrides,",
  Object.keys(cells).length,
  "cells",
);
