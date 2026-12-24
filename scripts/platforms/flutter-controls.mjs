// Runs the Flutter reference host (scripts/platforms/flutter-host) with `flutter test`,
// headless and without a device, and records what it measures in
// rules/controls/measured/flutter.v1.json. Opt-in: DUI_FLUTTER names the `flutter` command of
// an installed SDK. The package is copied into target/flutter-host/package so that its build
// output stays there, and the pictures stay in target/flutter-host/pictures.
//
//   DUI_FLUTTER=…/bin/flutter node scripts/platforms/flutter-controls.mjs          compare
//   DUI_FLUTTER=…/bin/flutter node scripts/platforms/flutter-controls.mjs --write  record
// DUI_FLUTTER_KINDS=slider,avatar draws the cases of these kinds alone and keeps the others as they
// are, for work on one look. A complete run follows before the record is committed.
//
// --styles draws the cases of test/styles.dart instead, each of which sets a style value through
// Flutter's own API, and records them in rules/controls/measured/flutter-styles.v1.json.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compact, record } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/flutter.v1.json");
const STYLE_OUTPUT = path("rules/controls/measured/flutter-styles.v1.json");
const HOST = path("scripts/platforms/flutter-host/");
/// `--seed #2e7d32` draws the cases in an app whose color scheme Flutter makes from that color.
/// The pictures and the facts stay in a folder of their own, for compare-platform-pictures.mjs
/// with the same option, and nothing is recorded.
const SEED = process.argv.includes("--seed") ? process.argv[process.argv.indexOf("--seed") + 1] : undefined;
const TARGET = path(SEED ? "target/flutter-host-seeded/" : "target/flutter-host/");
const KINDS = process.env.DUI_FLUTTER_KINDS?.split(",");
const STYLES = process.argv.includes("--styles");
/// The picture that a style case shows, one color in each quarter.
const PICTURE = path("scripts/platforms/android-host/app/res/drawable-nodpi/quarters.png");

export function flutter() {
  const command = process.env.DUI_FLUTTER;
  if (!command) throw new Error("DUI_FLUTTER must name the flutter command of an installed SDK");
  return command;
}

/// Copies the package into the target folder, gets what it needs and returns where it is.
export function packaged(command) {
  const pkg = join(TARGET, "package");
  mkdirSync(pkg, { recursive: true });
  cpSync(HOST, pkg, { recursive: true });
  execFileSync(command, ["pub", "get"], { cwd: pkg, stdio: "ignore" });
  return pkg;
}

function measure(command) {
  const pkg = join(TARGET, "package");
  rmSync(join(pkg, "test"), { recursive: true, force: true });
  const out = STYLES ? join(TARGET, "styles") : TARGET;
  if (!KINDS) rmSync(join(out, "pictures"), { recursive: true, force: true });
  mkdirSync(pkg, { recursive: true });
  cpSync(HOST, pkg, { recursive: true });
  cpSync(PICTURE, join(pkg, "quarters.png"));
  const fonts = join(dirname(command), "cache/artifacts/material_fonts");
  // Where `pub get` put the package, relative to the file that says so.
  const packages = join(pkg, ".dart_tool/package_config.json");
  const { rootUri } = JSON.parse(readFileSync(packages, "utf8")).packages.find(({ name }) => name === "cupertino_icons");
  const icons = fileURLToPath(new URL(`${rootUri}/assets`, pathToFileURL(packages)));
  execFileSync(command, ["test", "--no-pub", "test/host_test.dart"], {
    cwd: pkg,
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, DUI_FLUTTER_OUT: out, ...(SEED ? { DUI_FLUTTER_SEED: SEED } : {}), ...(STYLES ? { DUI_FLUTTER_STYLES: "1" } : {}), DUI_FLUTTER_FONTS: fonts, DUI_CUPERTINO_ICONS: icons },
  });
  const facts = JSON.parse(readFileSync(join(out, "facts.json"), "utf8"));
  return { ...facts, cases: Object.entries(facts.cases).map(([id, value]) => ({ id, ...value })) };
}

/// The recorded cases with those of the drawn kinds in their place.
function merged(cases) {
  if (!KINDS) return cases;
  const { cases: recorded } = JSON.parse(readFileSync(OUTPUT, "utf8"));
  const kept = Object.entries(recorded).filter(([id, { kind }]) => id in cases || !KINDS.includes(kind));
  return { ...Object.fromEntries(kept), ...cases };
}

export function source(command) {
  const version = JSON.parse(execFileSync(command, ["--version", "--machine"], { encoding: "utf8" }));
  return `Measured by scripts/platforms/flutter-host with flutter test, Flutter ${version.frameworkVersion}, Dart ${version.dartSdkVersion}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const command = flutter();
  packaged(command);
  const facts = measure(command);
  const document = {
    schemaVersion: 1,
    source: source(command),
    system: facts.system,
    // The windows the cases stand on, and the colors of its Material theme and of
    // iOS by name.
    colors: { ...facts.cupertinoColors, ...facts.materialColors, ...facts.colors },
    cases: SEED ? compact(facts) : merged(compact(facts)),
  };
  if (SEED) writeFileSync(join(STYLES ? join(TARGET, "styles") : TARGET, "measured.v1.json"), JSON.stringify(document));
  else if (STYLES) record("flutter styles", STYLE_OUTPUT, { ...document, colors: facts.colors });
  else record("flutter", OUTPUT, document);
}
