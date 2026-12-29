// Records the outlines of close glass pieces (glass-joins.swift) in
// fixtures/native-glass/joins.json. It needs a Mac with Xcode, and no simulator.
//
//   node scripts/platforms/glass-joins.mjs --write
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const FIXTURE = path("fixtures/native-glass/joins.json");

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { build, toolchain } = await import("./uikit-controls.mjs");
  const cases = JSON.parse(execFileSync(build("glass-joins", [path("scripts/platforms/glass-joins.swift")]), [], { encoding: "utf8", maxBuffer: 1 << 26 }));
  const source = `Measured by scripts/platforms/glass-joins.swift under Mac Catalyst, ${toolchain()}. pieces: x y width height radius; outline: x and the first y of the glass, in points.`;
  const lines = cases.map((one) => `    ${JSON.stringify(one)}`).join(",\n");
  if (process.argv.includes("--write")) writeFileSync(FIXTURE, `{\n  "source": ${JSON.stringify(source)},\n  "cases": [\n${lines}\n  ]\n}\n`);
  console.log(`${cases.length} cases`);
}
