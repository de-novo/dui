// Runs the Android reference host (scripts/platforms/android-host): the framework's own views on
// a plain JVM, drawn by layoutlib, the renderer of Android Studio's layout preview. It starts no
// emulator and needs no Android SDK. Records what it measures in
// rules/controls/measured/android.v1.json. Opt-in: JAVA_HOME names a JDK 21, and
//
//   scripts/platforms/android-host/setup.sh target/android-host
//
// has put layoutlib into target/android-host, or into the folder of DUI_ANDROID_HOST. The
// pictures go to `pictures` in that folder.
//
//   node scripts/platforms/android-controls.mjs            draw, and compare with the recorded file
//   node scripts/platforms/android-controls.mjs --write    draw and record
//   … --only a,b    draw only these kinds, and compare and record nothing
//   … --read        read the pictures of the last run instead of drawing
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { colorsOf, measure } from "./android-look/pictures.mjs";
import { record } from "./appkit-controls.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const OUTPUT = path("rules/controls/measured/android.v1.json");
const SOURCES = path("scripts/platforms/android-host/src/dui/host");
const ROOT = process.env.DUI_ANDROID_HOST ?? path("target/android-host");
/// The processes that draw cases at the same time.
const SHARES = 2;
const run = promisify(execFile);

const command = (name) => {
  if (!process.env.JAVA_HOME) throw new Error("JAVA_HOME must name a JDK 21");
  return join(process.env.JAVA_HOME, "bin", name);
};

/// Compiles the host and returns the class path that starts it.
function build() {
  const jars = readdirSync(join(ROOT, "jars")).filter((name) => name.endsWith(".jar") && !/-(resources|runtime)-/.test(name));
  const classpath = jars.map((name) => join(ROOT, "jars", name)).join(":");
  const classes = join(ROOT, "classes");
  rmSync(classes, { recursive: true, force: true });
  mkdirSync(classes);
  execFileSync(command("javac"), ["-nowarn", "-d", classes, "-cp", classpath, ...readdirSync(SOURCES).map((name) => join(SOURCES, name))], { stdio: ["ignore", "inherit", "ignore"] });
  return `${classes}:${classpath}`;
}

async function draw(kinds) {
  const classpath = build();
  if (!kinds) rmSync(join(ROOT, "pictures"), { recursive: true, force: true });
  const options = ["-Djava.awt.headless=true", "-Xmx2g", "-cp", classpath, "dui.host.Host", join(ROOT, "platform"), ROOT];
  await Promise.all(Array.from({ length: SHARES }, (_, share) => run(command("java"), [...options, `${share}/${SHARES}`, ...(kinds ? [kinds] : [])])));
}

/// The facts of one case with what its pictures show.
function described(id, one) {
  const { scenes, ...rest } = one;
  const measured = Object.entries(scenes).map(([scheme, { colors }]) => [scheme, { colors, measured: measure(join(ROOT, "pictures", `${id}-${scheme}`), one) }]);
  return { ...rest, scenes: Object.fromEntries(measured) };
}

function facts() {
  const shares = Array.from({ length: SHARES }, (_, share) => JSON.parse(readFileSync(join(ROOT, `facts-${share}.json`), "utf8")));
  const cases = Object.assign({}, ...shares.map((share) => share.cases));
  const { system } = shares[0];
  return {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/android-host with layoutlib, Android ${system.release} (SDK ${system.sdk}, build ${system.build})`,
    system,
    colors: colorsOf(join(ROOT, "pictures")),
    theme: shares[0].theme,
    cases: Object.fromEntries(Object.keys(cases).sort().map((id) => [id, described(id, cases[id])])),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const only = process.argv.indexOf("--only");
  if (!process.argv.includes("--read")) await draw(only < 0 ? undefined : process.argv[only + 1]);
  if (only < 0) record("android", OUTPUT, facts());
}
