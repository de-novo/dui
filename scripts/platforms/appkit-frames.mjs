// Asks AppKit for the frames of the layouts in fixtures/native-layouts/appkit-compositional.json
// and writes them there. Only on macOS: node scripts/platforms/appkit-frames.mjs
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const FIXTURE = at("../../fixtures/native-layouts/appkit-compositional.json");

const { cases, ...head } = JSON.parse(readFileSync(FIXTURE, "utf8"));
const kinds = [...new Set([...JSON.stringify(cases).matchAll(/"elementKind":"([^"]+)"/g)].map(([, kind]) => kind))];
const folder = mkdtempSync(join(tmpdir(), "appkit-frames-"));
try {
  const [input, output, tool] = ["cases.json", "frames.json", "frames"].map((name) => join(folder, name));
  writeFileSync(input, JSON.stringify({ view: head.view, kinds, cases }));
  execFileSync("xcrun", ["--sdk", "macosx", "swiftc", "-target", "arm64-apple-macos26.0", at("appkit-frames.swift"), "-o", tool], { stdio: "inherit" });
  execFileSync(tool, [input, output], { stdio: "inherit" });
  const frames = JSON.parse(readFileSync(output, "utf8"));
  const lines = Object.entries(cases).map(([name, one]) => `    ${JSON.stringify(name)}: ${JSON.stringify({ ...one, frames: frames[name] })}`);
  const start = Object.entries(head).map(([name, value]) => `  ${JSON.stringify(name)}: ${JSON.stringify(value)},`);
  writeFileSync(FIXTURE, `{\n${start.join("\n")}\n  "cases": {\n${lines.join(",\n")}\n  }\n}\n`);
} finally {
  rmSync(folder, { recursive: true });
}
