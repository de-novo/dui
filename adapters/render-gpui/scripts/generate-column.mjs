#!/usr/bin/env node
// Generates rules/render/gpui.json from the web column and the committed picture verdicts
// (fixtures/picture-verdicts.json, written by compare-chrome-pictures.mjs --verdicts) and the
// proofs of the platform hosts (fixtures/platform-verdicts.json, compare-platform-pictures.mjs
// --proofs). A cell
// is supported only when dui paints its model as Chrome does; column-cells.mjs gives every
// other cell its reason in plain words.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { generateCellIds, repoRoot } from "./cells.mjs";
import { columnCells } from "./column-cells.mjs";
import { readVerdicts } from "./picture-verdicts.mjs";
import { readProofs } from "./platform-proofs.mjs";

function gitStdout(args) {
  try {
    return execFileSync("git", args, { cwd: repoRoot, encoding: "utf8" }).trim();
  } catch {
    return null;
  }
}

function sourceModelCommit() {
  const modelCommit = gitStdout([
    "log",
    "-1",
    "--format=%H",
    "--",
    "schemas/source-model.v1.schema.json",
    "crates/dui-core/src/source_model",
  ]);
  if (/^[0-9a-f]{40}$/.test(modelCommit ?? "")) return modelCommit;
  const head = gitStdout(["rev-parse", "HEAD"]);
  if (/^[0-9a-f]{40}$/.test(head ?? "")) return head;
  throw new Error("unable to resolve git commit for sourceModelCommit");
}

const inventory = generateCellIds();
const web = JSON.parse(fs.readFileSync(path.join(repoRoot, "rules/render/web.json"), "utf8"));
const verdicts = readVerdicts();
const cells = columnCells(inventory, web, verdicts, readProofs());
const output = path.join(repoRoot, "rules/render/gpui.json");

const column = {
  schemaVersion: 1,
  platform: "gpui",
  renderer: {
    name: "GPUI (zed-industries/zed crates.io gpui)",
    version: "gpui 0.3.0; zed source revision 531fd5df2f7fb9c6f8406f885c5254dfa5755ba9",
    environment:
      `macOS 26.5.2 (25F84), Xcode 26.6 (17F113), Apple M1 Pro Metal 4, rustc 1.100.1, cargo 1.100.1; font scale fixture input, default 1.0; pictures drawn without a window by tools/draw-models and compared with ${verdicts.chrome} drawing the same models through the web renderer, ${verdicts.options.join(" ")}; values Chrome cannot draw are compared with the pictures of the platform hosts in fixtures/platform-verdicts.json`,
  },
  sourceModelCommit: sourceModelCommit(),
  cells,
};

fs.writeFileSync(output, `${JSON.stringify(column, null, 2)}\n`);
const counts = cells.reduce((acc, cell) => {
  const key = cell.status === "supported" ? "supported" : cell.reason;
  acc[key] = (acc[key] ?? 0) + 1;
  return acc;
}, {});
console.log(
  `wrote ${output}: ${cells.filter((cell) => cell.status === "supported").length} supported, ${cells.filter((cell) => cell.status === "unsupported").length} unsupported`,
);
console.log(counts);
