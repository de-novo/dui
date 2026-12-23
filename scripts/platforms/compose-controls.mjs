// Runs the Compose reference host (scripts/platforms/compose-host): Compose Multiplatform for
// desktop on the JVM, drawing Material 3 composables offscreen with ImageComposeScene, and
// records what it measures in rules/controls/measured/compose.v1.json. Opt-in: DUI_GRADLE
// names the `gradle` command of an installed Gradle, and JAVA_HOME a JDK 21; give
// GRADLE_USER_HOME to keep Gradle's caches out of the home folder. No Android SDK is needed.
// The project is copied into target/compose-host/project so that its build output stays
// there, and the pictures stay in target/compose-host/pictures. The texts are set in the
// Roboto of the damascene-fonts-roboto crate that dui draws with, or of DUI_COMPOSE_FONTS.
//
//   DUI_GRADLE=…/bin/gradle node scripts/platforms/compose-controls.mjs          compare
//   DUI_GRADLE=…/bin/gradle node scripts/platforms/compose-controls.mjs --write  record
//   … --only a,b    draw only these kinds, and compare and record nothing
//   … --write-locks   also records the versions of every library in the host's lockfile
import { execFile, execFileSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { seedColors } from "../../adapters/native-map/theme-colors.mjs";
import { compact, record } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/compose.v1.json");
const HOST = path("scripts/platforms/compose-host/");
/// `--seed #2e7d32` draws the cases in an app with the colors that Material makes from that color.
/// The pictures and the facts stay in a folder of their own, for compare-platform-pictures.mjs
/// with the same option, and nothing is recorded.
const SEED = process.argv.includes("--seed") ? process.argv[process.argv.indexOf("--seed") + 1] : undefined;
const TARGET = path(SEED ? "target/compose-host-seeded/" : "target/compose-host/");
/// Gradle may use as many workers, and so cores.
const WORKERS = 4;
/// The processes that draw cases at the same time.
const SHARES = 3;

const run = promisify(execFile);

export function gradle() {
  const command = process.env.DUI_GRADLE;
  if (!command) throw new Error("DUI_GRADLE must name the gradle command of an installed Gradle");
  if (!process.env.JAVA_HOME) throw new Error("JAVA_HOME must name a JDK 21");
  return command;
}

/// The folder of the Roboto files dui draws with: the damascene-fonts-roboto crate in Cargo's
/// registry, unless DUI_COMPOSE_FONTS names another.
export function fonts() {
  if (process.env.DUI_COMPOSE_FONTS) return process.env.DUI_COMPOSE_FONTS;
  const lock = readFileSync(path("adapters/render-gpui/Cargo.lock"), "utf8");
  const version = lock.match(/name = "damascene-fonts-roboto"\nversion = "([^"]+)"/)?.[1];
  const registry = join(process.env.CARGO_HOME ?? join(homedir(), ".cargo"), "registry/src");
  const found = readdirSync(registry)
    .map((index) => join(registry, index, `damascene-fonts-roboto-${version}`, "fonts"))
    .find((dir) => existsSync(join(dir, "Roboto-Regular.ttf")));
  if (!found) throw new Error("no damascene-fonts-roboto in Cargo's registry; build render-gpui or set DUI_COMPOSE_FONTS");
  return found;
}

/// Builds the host in target/compose-host/project and returns the class path that starts it.
export function build(command) {
  const project = join(TARGET, "project");
  rmSync(join(project, "src"), { recursive: true, force: true });
  mkdirSync(project, { recursive: true });
  cpSync(HOST, project, { recursive: true });
  const locks = process.argv.includes("--write-locks");
  execFileSync(
    command,
    [
      "--no-daemon", "--quiet", `-Dorg.gradle.workers.max=${WORKERS}`, "-Pkotlin.compiler.execution.strategy=in-process",
      ...(locks ? ["--write-locks"] : []), "classpath",
    ],
    { cwd: project, stdio: ["ignore", "inherit", "inherit"] },
  );
  if (locks) copyFileSync(join(project, "gradle.lockfile"), join(HOST, "gradle.lockfile"));
  return readFileSync(join(project, "build/classpath.txt"), "utf8");
}

/// The colors of the app's theme for the host, a line for each.
function schemeFile() {
  const lines = Object.entries(seedColors("compose", SEED)).flatMap(([role, pair]) => Object.entries(pair).map(([scheme, color]) => `${scheme} ${role} ${color}\n`));
  const file = join(TARGET, "scheme.txt");
  writeFileSync(file, lines.join(""));
  return file;
}

/// Draws the cases in SHARES processes, each every SHARES-th case, and puts their facts
/// together in the order of the cases.
async function measure(command, kinds) {
  const classpath = build(command);
  const java = join(process.env.JAVA_HOME, "bin/java");
  // A run of some kinds leaves the pictures of the others as they are.
  if (!kinds) rmSync(join(TARGET, "pictures"), { recursive: true, force: true });
  const env = SEED ? { ...process.env, DUI_COMPOSE_SCHEME: schemeFile() } : process.env;
  const shares = await Promise.all(
    Array.from({ length: SHARES }, async (_, share) => {
      await run(java, ["-cp", classpath, "HostKt", TARGET, fonts(), `${share}/${SHARES}`, ...(kinds ? [kinds] : [])], { env });
      return JSON.parse(readFileSync(join(TARGET, `facts-${share}.json`), "utf8"));
    }),
  );
  const lists = shares.map((share) => Object.entries(share.cases).map(([id, value]) => ({ id, ...value })));
  const count = lists.reduce((sum, list) => sum + list.length, 0);
  console.log(`compose host: drew ${count} cases`);
  return { ...shares[0], cases: Array.from({ length: count }, (_, at) => lists[at % SHARES][Math.floor(at / SHARES)]) };
}

/// The host's pinned versions, read from its build file, and the JDK's.
export function source() {
  const build = readFileSync(join(HOST, "build.gradle.kts"), "utf8");
  const kotlin = build.match(/kotlin\("jvm"\) version "([^"]+)"/)?.[1];
  const compose = build.match(/id\("org.jetbrains.compose"\) version "([^"]+)"/)?.[1];
  const java = readFileSync(join(process.env.JAVA_HOME, "release"), "utf8").match(/JAVA_RUNTIME_VERSION="([^"]+)"/)?.[1];
  return `Measured by scripts/platforms/compose-host with ImageComposeScene, Compose Multiplatform ${compose}, Kotlin ${kotlin}, JDK ${java}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  // A run of some kinds only draws their pictures and facts under target/compose-host.
  const only = process.argv.indexOf("--only");
  const facts = await measure(gradle(), only < 0 ? undefined : process.argv[only + 1]);
  if (only >= 0) {
    writeFileSync(join(TARGET, "facts.json"), JSON.stringify(facts));
    process.exit(0);
  }
  const document = {
    schemaVersion: 1,
    source: source(),
    system: facts.system,
    colors: facts.colors,
    cases: compact(facts),
  };
  if (SEED) writeFileSync(join(TARGET, "measured.v1.json"), JSON.stringify(document));
  else record("compose", OUTPUT, document);
}
