// Builds the host for an iOS simulator (scripts/platforms/uikit-simulator-host), runs it once
// and writes down what UIKit shows there and Mac Catalyst does not. Opt-in: it needs a Mac with Xcode
// and an installed iOS runtime. It makes a simulator of its own, without a window, and deletes
// it at the end. Nothing of dui's default path runs it.
//
//   node scripts/platforms/uikit-simulator.mjs [--type=TYPE] [--from=FILE]
//
// With --from it only writes the fixture, from what an earlier run left in target/uikit-simulator.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import { parseArgs } from "node:util";
import { path, read, writeRows } from "./motion-host.mjs";
import { toolchain } from "./uikit-controls.mjs";

const HOST = path("scripts/platforms/uikit-simulator-host/Host.xcodeproj");
const FOLDER = path("target/uikit-simulator/");
const APP = "dui.simulator-host";
const FIXTURE = path("fixtures/native-motion/uikit-simulator.json");
/** The most seconds that a build, the start of the device or the drags may take, and any other
 * step. */
const [LONGEST, SHORT] = [540, 90];

const simctl = (...given) => execFileSync("xcrun", ["simctl", ...given], { encoding: "utf8", timeout: (given[0] === "bootstatus" ? LONGEST : SHORT) * 1000 }).trim();
const xcodebuild = (...given) => execFileSync("xcodebuild", ["-quiet", ...given], { stdio: "inherit", timeout: LONGEST * 1000 });

function build() {
  xcodebuild("build-for-testing", "-project", HOST, "-scheme", "App", "-destination", "generic/platform=iOS Simulator", "-derivedDataPath", FOLDER, "-jobs", "2", "ARCHS=arm64");
}

/** The newest iOS runtime that is installed. */
function runtime() {
  const found = JSON.parse(simctl("list", "runtimes", "--json")).runtimes.filter(({ platform, isAvailable }) => platform === "iOS" && isAvailable);
  if (!found.length) throw new Error("No iOS runtime is installed");
  return found.at(-1);
}

/** Runs the finger of Touch.swift on a device and copies what the app wrote. */
function measured(device, to) {
  simctl("bootstatus", device, "-b");
  const products = `${FOLDER}/Build/Products`;
  const run = readdirSync(products).find((name) => name.endsWith(".xctestrun"));
  try {
    xcodebuild("test-without-building", "-xctestrun", `${products}/${run}`, "-destination", `id=${device}`, "-parallel-testing-enabled", "NO");
  } finally {
    cpSync(`${simctl("get_app_container", device, APP, "data")}/Documents/out.json`, to);
  }
}

function measure(type) {
  mkdirSync(FOLDER, { recursive: true });
  build();
  const { identifier } = runtime();
  const device = simctl("create", "dui-uikit-simulator", `com.apple.CoreSimulator.SimDeviceType.${type}`, identifier);
  const file = `${FOLDER}/${type}.json`;
  try {
    measured(device, file);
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
};

const { values } = parseArgs({ options: { type: { type: "string", default: "iPad-Pro-11-inch-M5-12GB" }, from: { type: "string" } } });
const found = read(values.from ?? measure(values.type));
const source = `Measured by scripts/platforms/uikit-simulator-host on an iOS ${runtime().version} simulator, ${values.type}, ${toolchain()}`;
writeRows(FIXTURE, source, Object.fromEntries(Object.entries(GROUPS).map(([name, rows]) => [name, rows(found)])));
