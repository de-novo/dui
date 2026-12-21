#!/usr/bin/env node
// Generates rules/render/gpui.json. Every cell starts unsupported unless the
// renderer source contains an explicit implementation path for that value; even
// implemented paths remain unsupported until an official-renderer assertion passes.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { generateCellIds, repoRoot } from "./cells.mjs";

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

const unsupportedRegardlessOfProof = new Map([
  ["style.borderWidth=length:percent", "not-implemented"],
  ["style.borderTopWidth=length:percent", "not-implemented"],
  ["style.borderRightWidth=length:percent", "not-implemented"],
  ["style.borderBottomWidth=length:percent", "not-implemented"],
  ["style.borderLeftWidth=length:percent", "not-implemented"],
  ["style.outlineWidth=length:percent", "not-implemented"],
  ["style.outlineOffset=length:percent", "not-implemented"],
]);

const nominallyImplemented = new Set([
  "style.display=block",
  "style.display=flex",
  "style.display=inline-flex",
  "style.display=grid",
  "style.display=inline-grid",
  "style.display=none",
  "style.direction=row",
  "style.direction=column",
  "style.alignItems=start",
  "style.alignItems=center",
  "style.alignItems=end",
  "style.alignItems=stretch",
  "style.alignItems=baseline",
  "style.justifyContent=start",
  "style.justifyContent=center",
  "style.justifyContent=end",
  "style.justifyContent=spaceBetween",
  "style.justifyContent=spaceAround",
  "style.justifyContent=spaceEvenly",
  "style.justifyItems=start",
  "style.justifyItems=center",
  "style.justifyItems=end",
  "style.justifyItems=stretch",
  "style.justifySelf=auto",
  "style.justifySelf=start",
  "style.justifySelf=center",
  "style.justifySelf=end",
  "style.justifySelf=stretch",
  "style.wrap=wrap",
  "style.wrap=nowrap",
  "style.grow=number",
  "style.shrink=number",
  "style.opacity=number",
  "style.visibility=visible",
  "style.visibility=hidden",
  "style.visibility=collapse",
  "style.fontWeight=number",
  "style.background=color",
  "style.color=color",
  "style.borderColor=color",
  "style.borderTopColor=color",
  "style.borderRightColor=color",
  "style.borderBottomColor=color",
  "style.borderLeftColor=color",
  "style.borderStyle=solid",
  "style.borderStyle=none",
  "style.borderStyle=hidden",
  "style.borderStyle=dashed",
  "style.borderStyle=dotted",
  "style.borderTopStyle=solid",
  "style.borderTopStyle=none",
  "style.borderTopStyle=hidden",
  "style.borderTopStyle=dashed",
  "style.borderTopStyle=dotted",
  "style.borderRightStyle=solid",
  "style.borderRightStyle=none",
  "style.borderRightStyle=hidden",
  "style.borderRightStyle=dashed",
  "style.borderRightStyle=dotted",
  "style.borderBottomStyle=solid",
  "style.borderBottomStyle=none",
  "style.borderBottomStyle=hidden",
  "style.borderBottomStyle=dashed",
  "style.borderBottomStyle=dotted",
  "style.borderLeftStyle=solid",
  "style.borderLeftStyle=none",
  "style.borderLeftStyle=hidden",
  "style.borderLeftStyle=dashed",
  "style.borderLeftStyle=dotted",
  "style.outlineStyle=none",
  "style.outlineStyle=solid",
  "style.outlineStyle=dashed",
  "style.outlineStyle=dotted",
  "style.outlineColor=color",
  "style.textTransform=none",
  "style.textTransform=uppercase",
  "style.textTransform=lowercase",
  "style.textTransform=capitalize",
  "style.textDecorationLine=none",
  "style.textDecorationLine=underline",
  "style.textDecorationLine=line-through",
  "style.textDecorationLine=overline",
  "style.textDecorationColor=color",
  "style.overflowX=visible",
  "style.overflowX=hidden",
  "style.overflowX=clip",
  "style.overflowY=visible",
  "style.overflowY=hidden",
  "style.overflowY=clip",
  "style.textAlign=left",
  "style.textAlign=center",
  "style.textAlign=right",
  "style.textAlign=start",
]);

const implementedLengthUnits = new Set([
  "px",
  "rem",
  "em",
  "percent",
  "pt",
  "dp",
  "vw",
  "vh",
  "svw",
  "svh",
  "lvw",
  "lvh",
  "dvw",
  "dvh",
  "vmin",
  "vmax",
  "sp",
]);

const lengthImplementedProperties = new Set([
  "width",
  "height",
  "gap",
  "rowGap",
  "columnGap",
  "paddingTop",
  "paddingBottom",
  "paddingStart",
  "paddingEnd",
  "marginTop",
  "marginBottom",
  "marginStart",
  "marginEnd",
  "borderWidth",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "borderRadius",
  "borderTopLeftRadius",
  "borderTopRightRadius",
  "borderBottomRightRadius",
  "borderBottomLeftRadius",
  "outlineWidth",
  "outlineOffset",
  "fontSize",
  "lineHeight",
]);

for (const cell of generateCellIds()) {
  const match = /^style\.([^=]+)=length:([^=]+)$/.exec(cell);
  if (match && lengthImplementedProperties.has(match[1]) && implementedLengthUnits.has(match[2])) {
    nominallyImplemented.add(cell);
  }
  if (
    /^style\.(width|height|gap|rowGap|columnGap|paddingTop|paddingBottom|paddingStart|paddingEnd|marginTop|marginBottom|marginStart|marginEnd|borderWidth|borderTopWidth|borderRightWidth|borderBottomWidth|borderLeftWidth|borderRadius|borderTopLeftRadius|borderTopRightRadius|borderBottomRightRadius|borderBottomLeftRadius|outlineWidth|outlineOffset|fontSize|lineHeight)=clamp$/.test(
      cell,
    )
  ) {
    nominallyImplemented.add(cell);
  }
}

const manifestPath = path.join(repoRoot, "adapters/render-gpui/fixtures/cells/manifest.json");
const proofPath = path.join(repoRoot, "adapters/render-gpui/target/cell-proof/report.json");
const fixtureManifest = fs.existsSync(manifestPath)
  ? JSON.parse(fs.readFileSync(manifestPath, "utf8"))
  : { cells: [] };
const proof = fs.existsSync(proofPath)
  ? JSON.parse(fs.readFileSync(proofPath, "utf8"))
  : { passed: [], failed: [] };
const passed = new Set((proof.passed ?? []).map((entry) => entry.cell));
const failed = new Set((proof.failed ?? []).map((entry) => entry.cell));
const fixtureByCell = new Map(fixtureManifest.cells.map((entry) => [entry.cell, entry]));

const cells = generateCellIds().map((cell) => {
  if (passed.has(cell) && !unsupportedRegardlessOfProof.has(cell)) {
    const fixture = fixtureByCell.get(cell);
    return {
      cell,
      status: "supported",
      mapping: fixture?.mapping ?? "adapter implementation proven by the official-renderer cell fixture",
      fixture:
        fixture?.fixture ??
        `adapters/render-gpui/fixtures/cells/${cell.replaceAll("=", "__").replaceAll(":", "-")}.json`,
      check: `node adapters/render-gpui/scripts/check-cell.mjs --cell ${cell}`,
    };
  }
  return {
    cell,
    status: "unsupported",
    reason: unsupportedRegardlessOfProof.get(cell)
      ?? (failed.has(cell)
        ? "assertion-failed"
        : nominallyImplemented.has(cell)
          ? "no-official-renderer-proof"
          : "not-implemented"),
  };
});

const column = {
  schemaVersion: 1,
  platform: "gpui",
  renderer: {
    name: "GPUI (zed-industries/zed crates.io gpui)",
    version: "gpui 0.3.0; zed source revision 531fd5df2f7fb9c6f8406f885c5254dfa5755ba9",
    environment:
      "macOS 26.5.2 (25F84), Xcode 26.6 (17F113), Apple M1 Pro Metal 4, built-in Liquid Retina XDR 3456x2234 Retina, backing scale factor 2.0, rustc 1.100.1, cargo 1.100.1; font scale fixture input, default 1.0",
  },
  sourceModelCommit: sourceModelCommit(),
  cells,
};

const output = path.join(repoRoot, "rules/render/gpui.json");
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
