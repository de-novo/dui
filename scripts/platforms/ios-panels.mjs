// Takes the pictures of the panels that iOS itself lays out: colors, fonts, files, sharing,
// text formats. Opt-in: it needs a Mac with Xcode and a simulator that is booted already, named
// by DUI_SIMULATOR; it boots, creates and downloads none. The simulator needs no window. Its
// status bar and its language are those of the device.
//
//   DUI_SIMULATOR=<udid> node scripts/platforms/ios-panels.mjs [--only id,id]
//
// Other processes draw most of these panels, so the picture is one of the whole screen. A
// picture counts when two in a row are the same. They stay in target/ios-panels.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const HOST = path("scripts/platforms/ios-panels-host/");
/// Every Swift file of the application; `caseIds` reads the cases from the same list.
const SOURCES = ["Cases.swift", "main.swift"].map((file) => `${HOST}${file}`);
const TARGET = path("target/ios-panels/");
const APP = "dui.reference.ios-panels";
const run = (command, args, options = {}) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "pipe"], ...options });
const wait = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

/// Builds the application that opens the panels.
export function build() {
  const bundle = `${TARGET}ios-panels.app`;
  mkdirSync(bundle, { recursive: true });
  copyFileSync(`${HOST}Info.plist`, `${bundle}/Info.plist`);
  run("xcrun", ["--sdk", "iphonesimulator", "swiftc", "-Onone", "-j", "2", "-target", "arm64-apple-ios26.0-simulator", ...SOURCES, "-o", `${bundle}/ios-panels`]);
  run("codesign", ["--sign", "-", "--force", bundle]);
  return bundle;
}

const caseIds = () => [...SOURCES.map((file) => readFileSync(file, "utf8")).join("\n").matchAll(/PanelCase\(id: "([^"]+)"/g)].map(([, id]) => id);

/// Opens one panel and takes its picture. Returns how often it was taken.
function take(device, data, id, scheme) {
  const facts = `${data}/Documents/${id}.json`;
  rmSync(facts, { force: true });
  run("xcrun", ["simctl", "launch", "--terminate-running-process", device, APP], { env: { ...process.env, SIMCTL_CHILD_DUI_PANEL: id } });
  const picture = `${TARGET}screens/${id}-${scheme}.png`;
  let last;
  for (let count = 1; count <= 20; count += 1) {
    wait(700);
    run("xcrun", ["simctl", "io", device, "screenshot", "--type", "png", picture]);
    const now = readFileSync(picture);
    if (last?.equals(now) && existsSync(facts)) {
      copyFileSync(facts, `${TARGET}screens/${id}.json`);
      return count;
    }
    last = now;
  }
  throw new Error("its picture never stood still, or it did not open");
}

function main() {
  const device = process.env.DUI_SIMULATOR;
  if (!device) throw new Error("DUI_SIMULATOR must name a booted simulator");
  const at = process.argv.indexOf("--only");
  const only = at < 0 ? undefined : process.argv[at + 1].split(",");
  mkdirSync(`${TARGET}screens`, { recursive: true });
  run("xcrun", ["simctl", "install", device, process.argv.includes("--built") ? `${TARGET}ios-panels.app` : build()]);
  const data = run("xcrun", ["simctl", "get_app_container", device, APP, "data"]).trim();
  const missed = [];
  for (const scheme of ["light", "dark"]) {
    run("xcrun", ["simctl", "ui", device, "appearance", scheme]);
    for (const id of caseIds().filter((one) => !only || only.includes(one))) {
      try {
        console.log(`${id} ${scheme}: ${take(device, data, id, scheme)} pictures`);
      } catch (error) {
        missed.push(`${id} ${scheme}: ${error.message.split("\n")[0]}`);
      }
    }
  }
  writeFileSync(`${TARGET}missed.txt`, missed.join("\n"));
  if (missed.length) console.log(`not taken:\n${missed.join("\n")}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
