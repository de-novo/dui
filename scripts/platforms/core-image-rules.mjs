// Writes the tables of rules/input/core-image.v1.json that the system itself answers: its filters
// (`filters`), which one each typed maker gives (`makers`), which input each typed property sets
// (`inputs`), what each key constant says (`keys`) and which colors are constants (`colors`).
// `unread` are the symbols it could not tell. The rest of the file is written by hand and kept.
//
//   node scripts/platforms/core-image-rules.mjs [--check]     (macOS with Xcode)
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const RULES = fileURLToPath(new URL("../../rules/input/core-image.v1.json", import.meta.url));
const TABLE = fileURLToPath(new URL("./core-image-host/table.m", import.meta.url));

function names() {
  const sdk = execFileSync("xcrun", ["--show-sdk-path"], { encoding: "utf8" }).trim();
  const header = (name) => readFileSync(join(sdk, "System/Library/Frameworks/CoreImage.framework/Headers", name), "utf8");
  const all = (text, pattern, write) => [...text.matchAll(pattern)].map(([, ...parts]) => write(...parts));
  return [
    ...all(header("CIFilterBuiltins.h"), /\+ \(CIFilter<(\w+)>\s*\*\)\s*(\w+)/g, (inputs, maker) => `MAKER(${maker}, ${inputs})`),
    ...all(header("CIFilter.h"), /NSString\s*\*\s*const\s+(kCIInput\w+)/g, (key) => `KEY(${key})`),
    ...all(header("CIColor.h"), /@property\s*\(class[^)]*\)\s*CIColor\s*\*\s*(\w+)/g, (color) => `COLOR(${color})`),
  ].join("\n");
}

function tables() {
  const folder = mkdtempSync(join(tmpdir(), "dui-core-image-table-"));
  try {
    const binary = join(folder, "table");
    writeFileSync(join(folder, "names.h"), `${names()}\n`);
    const flags = ["-fobjc-arc", "-fmodules", "-Wno-arc-performSelector-leaks", "-I", folder];
    execFileSync("xcrun", ["clang", ...flags, "-framework", "CoreImage", TABLE, "-o", binary], { stdio: "inherit" });
    return JSON.parse(execFileSync(binary, { encoding: "utf8", maxBuffer: 1 << 24 }));
  } finally {
    rmSync(folder, { recursive: true });
  }
}

/** JSON with one line for each entry of a table or list. */
function written(rules) {
  const entry = (value) => {
    if (value === null || typeof value !== "object") return JSON.stringify(value);
    const [open, close] = Array.isArray(value) ? ["[", "]"] : ["{", "}"];
    const lines = Object.entries(value).map(([key, one]) => `  ${Array.isArray(value) ? "" : `${JSON.stringify(key)}: `}${JSON.stringify(one)}`);
    return `${open}\n${lines.join(",\n")}\n ${close}`;
  };
  return `{\n${Object.entries(rules).map(([key, value]) => ` ${JSON.stringify(key)}: ${entry(value)}`).join(",\n")}\n}\n`;
}

const before = readFileSync(RULES, "utf8");
const after = written({ ...JSON.parse(before), ...tables() });
if (!process.argv.includes("--check")) writeFileSync(RULES, after);
else if (after !== before) {
  console.error("rules/input/core-image.v1.json differs from this system's Core Image; write it again without --check");
  process.exit(1);
}
