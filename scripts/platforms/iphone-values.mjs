// Builds the host of value-cases/ for an iPhone and draws the cases on a simulator of its own,
// which it makes without a window and deletes at the end. Mac Catalyst has other materials,
// another spacing of small letters and whole points for every frame, so only these pictures
// say what an iPhone does. Opt-in: it needs a Mac with Xcode and an installed iOS runtime.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const APP = "dui.iphone-values";
/// An iPhone with two pixels for a point, the scale of the comparison.
const TYPE = "com.apple.CoreSimulator.SimDeviceType.iPhone-SE-3rd-generation";
/// The most seconds that the start of the device or the cases may take, and anything else.
const [LONGEST, SHORT] = [540, 90];

const run = (command, args, seconds = SHORT) => execFileSync(command, args, { encoding: "utf8", timeout: seconds * 1000, stdio: ["ignore", "pipe", "inherit"] }).trim();
const simctl = (args, seconds) => run("xcrun", ["simctl", ...args], seconds);

/// Builds the sources as an application of the simulator and returns its bundle.
export function build(sources) {
  const bundle = path("target/iphone-values/iphone-values.app");
  mkdirSync(bundle, { recursive: true });
  copyFileSync(path("scripts/platforms/iphone-value-host/Info.plist"), `${bundle}/Info.plist`);
  run("xcrun", ["--sdk", "iphonesimulator", "swiftc", "-Onone", "-j", "2", "-target", "arm64-apple-ios26.0-simulator", ...sources, "-o", `${bundle}/iphone-values`], LONGEST);
  run("codesign", ["--sign", "-", "--force", bundle]);
  return bundle;
}

/// Runs the application once with these arguments.
export function draw(bundle, args) {
  const runtimes = JSON.parse(simctl(["list", "runtimes", "--json"])).runtimes.filter(({ platform, isAvailable }) => platform === "iOS" && isAvailable);
  if (!runtimes.length) throw new Error("No iOS runtime is installed");
  const device = simctl(["create", "dui-iphone-values", TYPE, runtimes.at(-1).identifier]);
  try {
    simctl(["bootstatus", device, "-b"], LONGEST);
    simctl(["install", device, bundle]);
    process.stderr.write(simctl(["launch", "--console", device, APP, ...args], LONGEST));
  } finally {
    try {
      simctl(["shutdown", device]);
    } finally {
      simctl(["delete", device]);
    }
  }
}
