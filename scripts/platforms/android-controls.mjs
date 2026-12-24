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
//   … --material    the views of Material Components for Android instead, which
//                   scripts/platforms/android-host/libraries.mjs has put beside layoutlib, into
//                   android-material.v1.json; the pictures go to `material/drawn/pictures`
//   … --material --older    the same library in its design before Material 3, into
//                   android-material2.v1.json; the pictures go to `material/older/pictures`
//   … --layouts     the layouts of scripts/platforms/android-host/app instead, a small application
//                   that sets one style value each, into android-layouts.v1.json; the pictures go
//                   to `layouts/pictures`
//   … --compose     the composables of scripts/platforms/compose-android-host instead, which set
//                   one style value each, into compose-styles.v1.json. libraries.mjs has put
//                   Jetpack Compose beside layoutlib, and DUI_GRADLE names an installed Gradle; the
//                   pictures go to `compose/drawn/pictures`
import { execFile, execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { colorsOf, measure } from "./android-look/pictures.mjs";
import { PROBES } from "./android-look/probes.mjs";
import { PROBES as LIBRARY_PROBES } from "./android-material-look/probes.mjs";
import { PROBES as OLDER_PROBES } from "./android-material2-look/probes.mjs";
import { record } from "./appkit-controls.mjs";
import { gradle } from "./compose-controls.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MATERIAL = process.argv.includes("--material");
/// The design of Material Components before Material 3, in the library's older themes.
const OLDER = process.argv.includes("--older");
const LAYOUTS = process.argv.includes("--layouts");
/// The resources of the application whose layouts are cases.
export const APP = path("scripts/platforms/android-host/app/res");
const COMPOSE = process.argv.includes("--compose");
const LOOK = LAYOUTS ? "android-layouts" : COMPOSE ? "compose-styles" : MATERIAL ? (OLDER ? "android-material2" : "android-material") : "android";
const OUTPUT = path(`rules/controls/measured/${LOOK}.v1.json`);
const SOURCES = path("scripts/platforms/android-host/src/dui/host");
const LIBRARY_SOURCES = ["dui/host", "android/os", "com/google/android/material/resources"].map(
  (name) => path(`scripts/platforms/android-host/material-src/${name}`),
);
/// The one class of the library host that Compose asks for as well.
const COMPOSE_SOURCES = [path("scripts/platforms/android-host/material-src/android/os")];
const COMPOSE_HOST = path("scripts/platforms/compose-android-host");
export const ROOT = process.env.DUI_ANDROID_HOST ?? path("target/android-host");
const LIBRARY = COMPOSE ? join(ROOT, "compose") : MATERIAL ? join(ROOT, "material") : undefined;
/// The folder of the pictures and of what the host says about its views.
const DRAWN = LAYOUTS ? join(ROOT, "layouts") : LIBRARY ? join(LIBRARY, OLDER ? "older" : "drawn") : ROOT;
/// The processes that draw cases at the same time.
const SHARES = 2;
const run = promisify(execFile);

export const command = (name) => {
  if (!process.env.JAVA_HOME) throw new Error("JAVA_HOME must name a JDK 21");
  return join(process.env.JAVA_HOME, "bin", name);
};

const filesOf = (folder, kept = () => true) =>
  readdirSync(folder)
    .filter(kept)
    .map((name) => join(folder, name));

/// The classes of the libraries: their numbers, their own jars and those inside their archives.
const libraryClasses = () => [
  join(LIBRARY, "classes"),
  ...filesOf(join(LIBRARY, "files"), (name) => name.endsWith(".jar")),
  ...filesOf(join(LIBRARY, "libraries"))
    .map((folder) => join(folder, "classes.jar"))
    .filter((file) => existsSync(file)),
];

/// The faces that the composables are set in, for the host and for dui: the device's own, and one
/// of the platform's fonts that has a single face.
function composeFonts() {
  const fonts = join(DRAWN, "fonts");
  mkdirSync(fonts, { recursive: true });
  cpSync(join(ROOT, "fonts"), fonts, { recursive: true });
  cpSync(join(ROOT, "platform/data/fonts/ComingSoon.ttf"), join(fonts, "ComingSoon.ttf"));
  return fonts;
}

/// Compiles the composables against the host, in a copy of their project beside the pictures.
/// `--write-locks` writes the versions of the compiler and of what it needs into the project.
function buildComposables(classes, classpath) {
  const project = join(DRAWN, "project");
  rmSync(project, { recursive: true, force: true });
  cpSync(COMPOSE_HOST, project, { recursive: true });
  const written = join(DRAWN, "composables");
  const locks = process.argv.includes("--write-locks");
  execFileSync(
    gradle(),
    ["-p", project, "--no-daemon", "--quiet", "-Pkotlin.compiler.execution.strategy=in-process", `-Plibraries=${classes}:${classpath}`, `-Pclasses=${written}`, "write", ...(locks ? ["--write-locks"] : [])],
    { stdio: ["ignore", "inherit", "inherit"] },
  );
  if (locks) cpSync(join(project, "gradle.lockfile"), join(COMPOSE_HOST, "gradle.lockfile"));
  return written;
}

/// Compiles the host and returns the class path that starts it.
export function build() {
  const jars = filesOf(
    join(ROOT, "jars"),
    // Compose brings the newer library of its language.
    (name) => name.endsWith(".jar") && !/-(resources|runtime)-/.test(name) && !(COMPOSE && name.includes("kotlin-stdlib")),
  );
  const classpath = [...jars, ...(LIBRARY ? libraryClasses() : [])].join(":");
  const sources = [SOURCES, ...(COMPOSE ? COMPOSE_SOURCES : MATERIAL ? LIBRARY_SOURCES : [])].flatMap((folder) =>
    filesOf(folder),
  );
  const classes = join(DRAWN, "classes");
  rmSync(classes, { recursive: true, force: true });
  mkdirSync(classes, { recursive: true });
  execFileSync(
    command("javac"),
    ["-nowarn", "-XDsuppressNotes", "-d", classes, "-cp", classpath, ...sources],
    { stdio: ["ignore", "inherit", "inherit"] },
  );
  return [...(COMPOSE ? [buildComposables(classes, classpath)] : []), classes, classpath].join(":");
}

async function draw(kinds) {
  const classpath = build();
  if (!kinds) rmSync(join(DRAWN, "pictures"), { recursive: true, force: true });
  const options = [
    "-Djava.awt.headless=true",
    "-Xmx2g",
    ...(LIBRARY ? [`-Ddui.library=${LIBRARY}`, `-Ddui.design=${COMPOSE ? "DEVICE" : OLDER ? "OLDER" : "MATERIAL"}`] : []),
    ...(COMPOSE ? ["-Ddui.cases=dui.host.ComposeCases", `-Ddui.fonts=${composeFonts()}`] : []),
    ...(LAYOUTS ? [`-Ddui.app=${APP}`] : []),
    "-cp",
    classpath,
    "dui.host.Host",
    join(ROOT, "platform"),
    DRAWN,
  ];
  await Promise.all(
    Array.from({ length: SHARES }, (_, share) =>
      run(command("java"), [...options, `${share}/${SHARES}`, ...(kinds ? [kinds] : [])]),
    ),
  );
}

/// The facts of one case with what its pictures show.
function described(id, one) {
  const { scenes, ...rest } = one;
  const measured = Object.entries(scenes).map(([scheme, { colors }]) => [
    scheme,
    {
      colors,
      measured: measure(
        join(DRAWN, "pictures", `${id}-${scheme}`),
        one,
        OLDER ? OLDER_PROBES : MATERIAL ? LIBRARY_PROBES : PROBES,
      ),
    },
  ]);
  return { ...rest, scenes: Object.fromEntries(measured) };
}

function facts() {
  const shares = Array.from({ length: SHARES }, (_, share) =>
    JSON.parse(readFileSync(join(DRAWN, `facts-${share}.json`), "utf8")),
  );
  const cases = Object.assign({}, ...shares.map((share) => share.cases));
  const { system } = shares[0];
  return {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/android-host with layoutlib${COMPOSE ? ", Jetpack Compose 1.14.0-alpha01" : MATERIAL ? ", Material Components for Android 1.14.0" : ""}, Android ${system.release} (SDK ${system.sdk}, build ${system.build})`,
    system,
    colors: colorsOf(join(DRAWN, "pictures"), LAYOUTS ? "layout.dashed_stroke" : COMPOSE ? "style.flow_row" : MATERIAL ? "divider" : "text-label"),
    theme: shares[0].theme,
    cases: Object.fromEntries(
      Object.keys(cases)
        .sort()
        .map((id) => [id, described(id, cases[id])]),
    ),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const only = process.argv.indexOf("--only");
  if (!process.argv.includes("--read")) await draw(only < 0 ? undefined : process.argv[only + 1]);
  if (only < 0) record(LOOK, OUTPUT, facts());
}
