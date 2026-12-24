// Records the outlines of composed SwiftUI shapes (swiftui-shapes.swift) in
// fixtures/native-corners/swiftui-shapes.json. It needs a Mac with Xcode, and shows no window.
//
//   node scripts/platforms/swiftui-shapes.mjs --write
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 26 }).trim();

const folder = mkdtempSync(join(tmpdir(), "swiftui-shapes-"));
try {
  const binary = join(folder, "shapes");
  run("xcrun", ["--sdk", "macosx", "swiftc", "-target", "arm64-apple-macos26.0", path("scripts/platforms/swiftui-shapes.swift"), "-o", binary]);
  const { cases } = JSON.parse(run(binary, []));
  const toolchain = `macOS SDK ${run("xcrun", ["--sdk", "macosx", "--show-sdk-version"])}`;
  const source = `Path of composed SwiftUI shapes in a box, recorded by scripts/platforms/swiftui-shapes.swift, ${toolchain}. path: the kind of each segment, then its handles and its end, in points.`;
  const lines = cases.map((one) => `    ${JSON.stringify(one)}`).join(",\n");
  const text = `{\n  "source": ${JSON.stringify(source)},\n  "cases": [\n${lines}\n  ]\n}\n`;
  if (process.argv.includes("--write")) writeFileSync(path("fixtures/native-corners/swiftui-shapes.json"), text);
  console.log(`${cases.length} cases`);
} finally {
  rmSync(folder, { recursive: true });
}
