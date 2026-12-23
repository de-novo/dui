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
//   … --write-locks   also records the versions of every library in the host's lockfile
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { compact, record } from "./appkit-controls.mjs";

const root = new URL("../../", import.meta.url);
const path = (relative) => fileURLToPath(new URL(relative, root));
const OUTPUT = path("rules/controls/measured/compose.v1.json");
const HOST = path("scripts/platforms/compose-host/");
const TARGET = path("target/compose-host/");
/// Gradle may use as many workers, and so cores.
const WORKERS = 4;

function gradle() {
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

function measure(command) {
  const project = join(TARGET, "project");
  rmSync(join(project, "src"), { recursive: true, force: true });
  rmSync(join(TARGET, "pictures"), { recursive: true, force: true });
  mkdirSync(project, { recursive: true });
  cpSync(HOST, project, { recursive: true });
  const locks = process.argv.includes("--write-locks");
  execFileSync(
    command,
    [
      "--no-daemon", "--quiet", `-Dorg.gradle.workers.max=${WORKERS}`, "-Pkotlin.compiler.execution.strategy=in-process",
      ...(locks ? ["--write-locks"] : []), "run", `--args=${TARGET} ${fonts()}`,
    ],
    { cwd: project, stdio: ["ignore", "inherit", "inherit"] },
  );
  if (locks) copyFileSync(join(project, "gradle.lockfile"), join(HOST, "gradle.lockfile"));
  const facts = JSON.parse(readFileSync(join(TARGET, "facts.json"), "utf8"));
  return { ...facts, cases: Object.entries(facts.cases).map(([id, value]) => ({ id, ...value })) };
}

/// The host's pinned versions, read from its build file, and the JDK's.
function source() {
  const build = readFileSync(join(HOST, "build.gradle.kts"), "utf8");
  const kotlin = build.match(/kotlin\("jvm"\) version "([^"]+)"/)?.[1];
  const compose = build.match(/id\("org.jetbrains.compose"\) version "([^"]+)"/)?.[1];
  const java = readFileSync(join(process.env.JAVA_HOME, "release"), "utf8").match(/JAVA_RUNTIME_VERSION="([^"]+)"/)?.[1];
  return `Measured by scripts/platforms/compose-host with ImageComposeScene, Compose Multiplatform ${compose}, Kotlin ${kotlin}, JDK ${java}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const facts = measure(gradle());
  const document = {
    schemaVersion: 1,
    source: source(),
    system: facts.system,
    colors: facts.colors,
    cases: compact(facts),
  };
  record("compose", OUTPUT, document);
}
