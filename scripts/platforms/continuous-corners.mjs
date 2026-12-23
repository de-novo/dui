// Records the continuous corners of SwiftUI (continuous-corners.swift) in
// fixtures/native-corners/continuous.json. It needs a Mac with Xcode, and shows no window.
//
//   node scripts/platforms/continuous-corners.mjs --write
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 26 }).trim();

const folder = mkdtempSync(join(tmpdir(), "continuous-corners-"));
try {
  const binary = join(folder, "corners");
  run("xcrun", ["swiftc", path("scripts/platforms/continuous-corners.swift"), "-o", binary]);
  const { cases, expansion } = JSON.parse(run(binary, []));
  const toolchain = `macOS SDK ${run("xcrun", ["--show-sdk-version"])}`;
  const source = `Path of RoundedRectangle and UnevenRoundedRectangle with style .continuous, recorded by scripts/platforms/continuous-corners.swift, ${toolchain}. radii: across and down from the top left corner on, clockwise; topLeft, topRight: three cubic curves from the vertical side on, in points. expansion: CALayer.cornerCurveExpansionFactor(.continuous).`;
  const lines = cases.map((one) => `    ${JSON.stringify(one)}`).join(",\n");
  const text = `{\n  "source": ${JSON.stringify(source)},\n  "expansion": ${expansion},\n  "cases": [\n${lines}\n  ]\n}\n`;
  if (process.argv.includes("--write")) writeFileSync(path("fixtures/native-corners/continuous.json"), text);
  console.log(`${cases.length} cases, ${expansion} radii`);
} finally {
  rmSync(folder, { recursive: true });
}
