#!/usr/bin/env node
// Generates rules/render/gpui.json. Every cell starts unsupported unless the
// renderer source contains an explicit implementation path for that value; even
// implemented paths remain unsupported until an official-renderer assertion passes.

import fs from "node:fs";
import path from "node:path";
import { generateCellIds, repoRoot } from "./cells.mjs";

const SOURCE_MODEL_COMMIT = "9475b38368e85616a27043f7e41d23fd42d6ea25";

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
  "style.wrap=wrap",
  "style.wrap=nowrap",
  "style.grow=number",
  "style.shrink=number",
  "style.opacity=number",
  "style.fontWeight=number",
  "style.background=color",
  "style.color=color",
  "style.borderColor=color",
  "style.textAlign=left",
  "style.textAlign=center",
  "style.textAlign=right",
  "style.textAlign=start",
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
  "borderRadius",
  "fontSize",
  "lineHeight",
]);

for (const cell of generateCellIds()) {
  const match = /^style\.([^=]+)=length:/.exec(cell);
  if (match && lengthImplementedProperties.has(match[1])) nominallyImplemented.add(cell);
  if (
    /^style\.(width|height|gap|rowGap|columnGap|paddingTop|paddingBottom|paddingStart|paddingEnd|marginTop|marginBottom|marginStart|marginEnd|borderWidth|borderRadius|fontSize|lineHeight)=clamp$/.test(
      cell,
    )
  ) {
    nominallyImplemented.add(cell);
  }
}

const cells = generateCellIds().map((cell) => ({
  cell,
  status: "unsupported",
  reason: nominallyImplemented.has(cell) ? "no-official-renderer-proof" : "not-implemented",
}));

const column = {
  schemaVersion: 1,
  platform: "gpui",
  renderer: {
    name: "GPUI (zed-industries/zed crates.io gpui)",
    version: "gpui 0.2.2; zed source revision 69e2130295c2649963eb639fc70b4f2ee8ea1624",
    environment:
      "macOS 26.5.2 (25F84), Xcode 26.6 (17F113), Apple M1 Pro Metal 4, built-in Liquid Retina XDR 3456x2234 Retina, backing scale factor 2.0, rustc 1.93.1; font scale fixture input, default 1.0",
  },
  sourceModelCommit: SOURCE_MODEL_COMMIT,
  cells,
};

const output = path.join(repoRoot, "rules/render/gpui.json");
fs.writeFileSync(output, `${JSON.stringify(column, null, 2)}\n`);
const counts = cells.reduce((acc, cell) => {
  acc[cell.reason] = (acc[cell.reason] ?? 0) + 1;
  return acc;
}, {});
console.log(`wrote ${output}: ${cells.length} unsupported cells`);
console.log(counts);
