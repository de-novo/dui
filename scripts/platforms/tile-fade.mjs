// Records how a tile of a CATiledLayer comes in (tile-fade.swift) in
// fixtures/native-motion/tile-fade.json. It needs a Mac with Xcode, and shows nothing.
//
//   node scripts/platforms/tile-fade.mjs --write
import { execFileSync } from "node:child_process";
import { path, writeRows } from "./motion-host.mjs";
import { build, toolchain } from "./uikit-controls.mjs";

const rows = JSON.parse(execFileSync(build("tile-fade", [path("scripts/platforms/tile-fade.swift")]), [], { encoding: "utf8" }));
const source = `Measured by scripts/platforms/tile-fade.swift under Mac Catalyst, ${toolchain()}. at: seconds since the first look, and the share of the tile that shows.`;
if (process.argv.includes("--write")) writeRows(path("fixtures/native-motion/tile-fade.json"), source, { rows });
console.log(`${rows.length} cases`);
