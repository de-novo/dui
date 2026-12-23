// Runs the Flutter reference host (scripts/platforms/flutter-host) with `flutter test`,
// headless and without a device, and records what it measures in
// rules/controls/measured/flutter.v1.json. Opt-in: DUI_FLUTTER names the `flutter` command of
// an installed SDK. The package is copied into target/flutter-host/package so that its build
// output stays there, and the pictures stay in target/flutter-host/pictures.
//
//   DUI_FLUTTER=…/bin/flutter node scripts/platforms/flutter-controls.mjs          compare
//   DUI_FLUTTER=…/bin/flutter node scripts/platforms/flutter-controls.mjs --write  record
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { compact, format } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/flutter.v1.json");
const HOST = path("scripts/platforms/flutter-host/");
const TARGET = path("target/flutter-host/");

function flutter() {
  const command = process.env.DUI_FLUTTER;
  if (!command) throw new Error("DUI_FLUTTER must name the flutter command of an installed SDK");
  return command;
}

function measure(command) {
  const pkg = join(TARGET, "package");
  rmSync(join(pkg, "test"), { recursive: true, force: true });
  rmSync(join(TARGET, "pictures"), { recursive: true, force: true });
  mkdirSync(pkg, { recursive: true });
  cpSync(HOST, pkg, { recursive: true });
  const fonts = join(dirname(command), "cache/artifacts/material_fonts");
  execFileSync(command, ["test", "--no-pub", "test/host_test.dart"], {
    cwd: pkg,
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, DUI_FLUTTER_OUT: TARGET, DUI_FLUTTER_FONTS: fonts },
  });
  const facts = JSON.parse(readFileSync(join(TARGET, "facts.json"), "utf8"));
  return { ...facts, cases: Object.entries(facts.cases).map(([id, value]) => ({ id, ...value })) };
}

function source(command) {
  const version = JSON.parse(execFileSync(command, ["--version", "--machine"], { encoding: "utf8" }));
  return `Measured by scripts/platforms/flutter-host with flutter test, Flutter ${version.frameworkVersion}, Dart ${version.dartSdkVersion}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const command = flutter();
  execFileSync(command, ["pub", "get"], { cwd: (mkdirSync(join(TARGET, "package"), { recursive: true }), cpSync(HOST, join(TARGET, "package"), { recursive: true }), join(TARGET, "package")), stdio: "ignore" });
  const facts = measure(command);
  const document = {
    schemaVersion: 1,
    source: source(command),
    system: facts.system,
    // The windows the cases stand on, and Flutter's iOS system colors by name.
    colors: { ...facts.cupertinoColors, ...facts.colors },
    cases: compact(facts),
  };
  const text = format(document);
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log(`wrote ${Object.keys(document.cases).length} cases`);
  } else {
    const same = readFileSync(OUTPUT, "utf8") === text;
    console.log(same ? "flutter controls: same as recorded" : "flutter controls: differ from the recorded file");
    process.exitCode = same ? 0 : 1;
  }
}
