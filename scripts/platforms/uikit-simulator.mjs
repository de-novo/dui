// Builds the host for an iOS simulator (scripts/platforms/uikit-simulator-host), runs it once
// and writes down what UIKit shows there and Mac Catalyst does not. Opt-in: it needs a Mac with Xcode
// and an installed iOS runtime. It makes a simulator of its own, without a window, and deletes
// it at the end. Nothing of dui's default path runs it.
//
//   node scripts/platforms/uikit-simulator.mjs [--type=TYPE] [--steps=NAME,NAME] [--from=FILE]
//
// With --steps it measures only those again and keeps the others of an earlier run, which leaves its
// file in target/uikit-simulator. With --from it only writes the fixture, from such a file.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { path, read, writeRows } from "./motion-host.mjs";
import { toolchain } from "./uikit-controls.mjs";

const HOST = path("scripts/platforms/uikit-simulator-host/Host.xcodeproj");
const FOLDER = path("target/uikit-simulator/");
const APP = "dui.simulator-host";
const FIXTURE = path("fixtures/native-motion/uikit-simulator.json");
/** What the app measures, by the names in its main.swift. */
const STEPS = ["snaps", "pages", "pagesRightToLeft", "flash", "zooms", "sections", "keyboard", "alongside", "tilts", "focus", "touches"];
/** The most seconds that a build, the start of the device or the drags may take, and any other
 * step. */
const [LONGEST, SHORT] = [540, 90];

const simctl = (...given) => execFileSync("xcrun", ["simctl", ...given], { encoding: "utf8", timeout: (given[0] === "bootstatus" ? LONGEST : SHORT) * 1000 }).trim();
/** `env` begins with `TEST_RUNNER_`, which Xcode takes off for the test. */
const xcodebuild = (given, env = {}) => execFileSync("xcodebuild", ["-quiet", ...given], { stdio: "inherit", timeout: LONGEST * 1000, env: { ...process.env, ...env } });

function build() {
  xcodebuild(["build-for-testing", "-project", HOST, "-scheme", "App", "-destination", "generic/platform=iOS Simulator", "-derivedDataPath", FOLDER, "-jobs", "2", "ARCHS=arm64"]);
}

/** The newest iOS runtime that is installed. */
function runtime() {
  const found = JSON.parse(simctl("list", "runtimes", "--json")).runtimes.filter(({ platform, isAvailable }) => platform === "iOS" && isAvailable);
  if (!found.length) throw new Error("No iOS runtime is installed");
  return found.at(-1);
}

/** Runs the finger of Touch.swift on a device and adds what the app wrote to the file. */
function measured(device, steps, to) {
  simctl("bootstatus", device, "-b");
  const products = `${FOLDER}/Build/Products`;
  const run = readdirSync(products).find((name) => name.endsWith(".xctestrun"));
  try {
    xcodebuild(["test-without-building", "-xctestrun", `${products}/${run}`, "-destination", `id=${device}`, "-parallel-testing-enabled", "NO", "-collect-test-diagnostics", "never"], { TEST_RUNNER_STEPS: steps.join(",") });
  } finally {
    const seen = readFileSync(`${simctl("get_app_container", device, APP, "data")}/Documents/out.json`, "utf8");
    writeFileSync(to, JSON.stringify({ ...(existsSync(to) ? read(to) : {}), ...JSON.parse(seen) }));
  }
}

function measure(type, steps) {
  mkdirSync(FOLDER, { recursive: true });
  build();
  const { identifier } = runtime();
  const device = simctl("create", "dui-uikit-simulator", `com.apple.CoreSimulator.SimDeviceType.${type}`, identifier);
  const file = `${FOLDER}/${type}.json`;
  try {
    measured(device, steps, file);
  } finally {
    try {
      simctl("shutdown", device);
    } finally {
      simctl("delete", device);
    }
  }
  return file;
}

/** One in so many places of an item that snaps is written down. */
const KEPT = 5;
const some = (places) => places.filter((_, index, { length }) => index % KEPT === 0 || index === length - 1);
/** The longest that a page turns, in seconds. */
const TURN = 0.35;
/** How wide the scroll view under the finger is. */
const WIDTH = 300;

/** A drag past an edge: how far the finger and the content are past it while it holds, the speed
 * in points a second at which it lets go, and the way back in seconds. */
function bounce({ height, thrown, steps }) {
  const way = Math.abs(thrown[0]) > Math.abs(thrown[1]) ? 0 : 1;
  const past = (row) => -row[1 + way];
  const start = past(steps[0]);
  const free = steps.findIndex(([, , , tracks], index) => index > 0 && !tracks && steps[index - 1][3]);
  const held = steps.slice(0, free).filter((row) => row[3] && past(row) > 0);
  return {
    side: ["left", "top"][way],
    length: way ? height : WIDTH,
    held: held.map((row) => [row[5 + way] + start, past(row)]).filter(([pulled], index, all) => pulled !== all[index - 1]?.[0]),
    speed: 0 - thrown[way] * 1000,
    back: steps.slice(free).map((row) => [Number((row[0] - steps[free][0]).toFixed(4)), past(row)]),
  };
}

/** What a view of the application got beside a transition, and where it was shown. */
const beside = ({ name, around: { animations, steps } }) => ({ name, animations: animations.filter(({ key }) => key === "position").map(({ delay: _late, ...one }) => one), steps });

/** A pinch: the scale that the fingers ask for and the zoom that shows, and the way back into the
 * limits. UIKit counts the scale anew when the zoom begins and when the fingers are gone. */
function pinch({ steps, released }) {
  const [SCALE, ZOOM, SHOWN] = [10, 9, 11];
  const start = steps.findIndex((row) => row[ZOOM] !== 1);
  const free = steps.findIndex((row, index) => index > start && row[SCALE] === 1);
  const { duration, bezier } = released.find(({ key }) => key === "transform");
  return { to: steps[free][ZOOM], held: steps.slice(start, free).map((row) => [row[SCALE], row[ZOOM]]), shown: steps[free][SHOWN], duration, bezier };
}

/** The rows of the fixture, by what they measure. */
const GROUPS = {
  snaps: ({ snaps }) => snaps.map((row) => ({ ...row, places: some(row.places) })),
  pages: (found) =>
    ["pages", "pagesRightToLeft"].flatMap((name) => {
      const { rightToLeft, ...ways } = found[name];
      return Object.entries(ways).map(([way, steps]) => ({ way, rightToLeft, steps: steps.filter(([time, ...both]) => time < TURN && both.every(({ length }) => length)) }));
    }),
  flash: ({ flash }) => flash.map(([time, opacity]) => [time, opacity]),
  zooms: ({ zooms }) => zooms,
  keyboard: ({ keyboard }) => keyboard,
  tilts: ({ tilts }) => tilts,
  bounces: ({ touches }) => touches.filter(({ thrown }) => thrown.length).map(bounce),
  sections: ({ sections = [] }) => sections,
  alongside: ({ alongside }) => alongside.map(beside),
  pinches: ({ touches }) => touches.filter(({ released }) => released.length).map(pinch),
};

/** What materials show, which an iPhone is asked for and which is a file of its own:
 *   node scripts/platforms/uikit-simulator.mjs --type=iPhone-17 --steps=materials,knobs */
const MATERIALS = path("fixtures/native-materials/iphone.json");

const { values } = parseArgs({ options: { type: { type: "string", default: "iPad-Pro-11-inch-M5-12GB" }, steps: { type: "string", default: STEPS.join(",") }, from: { type: "string" } } });
const found = read(values.from ?? measure(values.type, values.steps.split(",")));
const source = `Measured by scripts/platforms/uikit-simulator-host on an iOS ${runtime().version} simulator, ${values.type}, ${toolchain()}`;
if (values.steps === "materials,knobs") writeRows(MATERIALS, source, { vibrancies: found.vibrancies, materials: found.materials, knobs: found.knobs });
else writeRows(FIXTURE, source, Object.fromEntries(Object.entries(GROUPS).map(([name, rows]) => [name, rows(found)])));
