// Builds and runs the AppKit reference host (scripts/platforms/appkit-host) and records what
// it measures in rules/controls/measured/appkit.v1.json. Opt-in: it needs a Mac with Xcode,
// and no check or default path runs it. The pictures stay in target/appkit-host/pictures.
//
//   node scripts/platforms/appkit-controls.mjs            measure and compare with the file
//   node scripts/platforms/appkit-controls.mjs --write    measure and record
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/appkit.v1.json");
const HOST = path("scripts/platforms/appkit-host/");
export const TARGET = path("target/appkit-host/");
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 });
const start = promisify(execFile);
// Processes that draw at once; each takes its share of the cases, and mostly waits for AppKit.
const PARTS = 6;
const SHARED = path("scripts/platforms/host-shared/");

/// The Swift files of a host and the code the hosts share.
export function swiftSources(host) {
  return [host, SHARED].flatMap((dir) =>
    readdirSync(dir).filter((name) => name.endsWith(".swift")).sort().map((name) => dir + name),
  );
}

/// Builds the host and returns its executable.
export function buildHost() {
  mkdirSync(TARGET, { recursive: true });
  const binary = TARGET + "appkit-host";
  run("xcrun", ["--sdk", "macosx", "swiftc", "-O", "-target", "arm64-apple-macos26.0", ...swiftSources(HOST), "-o", binary]);
  return binary;
}

async function measure() {
  const binary = buildHost();
  const parts = await Promise.all(Array.from({ length: PARTS }, (_, index) => measurePart(binary, index)));
  const facts = joined(parts);
  writeFileSync(TARGET + "facts.json", JSON.stringify(facts, null, 2));
  return facts;
}

async function measurePart(binary, index) {
  const { stdout } = await start(binary, [TARGET, "--scales", "1,2", "--part", `${index}/${PARTS}`]);
  process.stderr.write(stdout);
  return JSON.parse(readFileSync(`${TARGET}facts-${index}.json`, "utf8"));
}

/// The parts of one run as the host writes them alone: its cases in the order of its list.
export function joined(parts) {
  const cases = parts.flatMap((part) => part.cases).sort((a, b) => a.at - b.at);
  for (const one of cases) delete one.at;
  return { ...parts[0], cases };
}

/// Drops what a reader finds elsewhere: picture names, empty rects, and a scene's ink box
/// when it equals the light one.
export function compact(facts) {
  const empty = (value) => value && typeof value === "object" && value.width === 0 && value.height === 0;
  const prune = (object) =>
    Object.fromEntries(
      Object.entries(object)
        .filter(([key, value]) => !key.startsWith("picture@") && !empty(value))
        .filter(([, value]) => !(value && typeof value === "object" && !Array.isArray(value) && !Object.keys(value).length))
        .map(([key, value]) => [key, value && typeof value === "object" && !Array.isArray(value) ? prune(value) : value]),
    );
  const cases = {};
  for (const one of facts.cases) {
    const { id, scenes, ...rest } = one;
    const light = JSON.stringify(scenes.light.ink);
    const kept = {};
    for (const [name, scene] of Object.entries(scenes)) {
      const { ink, ...other } = scene;
      kept[name] = prune(name === "light" || JSON.stringify(ink) !== light ? { ink, ...other } : other);
    }
    cases[id] = prune({ ...rest, scenes: kept });
  }
  return cases;
}

function source() {
  const sdk = run("xcrun", ["--sdk", "macosx", "--show-sdk-version"]).trim();
  const xcode = run("xcodebuild", ["-version"]).trim().split("\n").join(" ");
  return `Measured by scripts/platforms/appkit-host with ${xcode}, macOS SDK ${sdk}`;
}

/// One case per line, so a change shows as the lines of the cases it touches.
export function format(document) {
  const { cases, ...head } = document;
  const lines = Object.entries(cases).map(([id, value]) => `    ${JSON.stringify(id)}: ${JSON.stringify(value)}`);
  const top = JSON.stringify(head, null, 2).replace(/\n}$/, "");
  return `${top},\n  "cases": {\n${lines.join(",\n")}\n  }\n}\n`;
}

/// Writes a host's measured document with --write, or compares it with the recorded file and
/// sets a failing exit code when they differ.
export function record(host, output, document) {
  const text = format(document);
  if (process.argv.includes("--write")) {
    mkdirSync(dirname(output), { recursive: true });
    writeFileSync(output, text);
    console.log(`wrote ${Object.keys(document.cases).length} cases`);
  } else {
    const same = readFileSync(output, "utf8") === text;
    console.log(same ? `${host} controls: same as recorded` : `${host} controls: differ from the recorded file`);
    process.exitCode = same ? 0 : 1;
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const facts = await measure();
  const document = {
    schemaVersion: 1,
    source: source(),
    system: facts.system,
    fonts: facts.fonts,
    colors: facts.colors,
    cases: compact(facts),
  };
  record("appkit", OUTPUT, document);
}
