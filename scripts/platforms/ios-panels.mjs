// Takes the pictures of the panels that iOS itself lays out: colors, fonts, files, sharing,
// text formats. Opt-in: it needs a Mac with Xcode and a simulator that is booted already, named
// by DUI_SIMULATOR; it boots, creates and downloads none. The simulator needs no window. Its
// status bar is that of the device, which must speak English: iOS writes the words of its panels in
// the language of the device, and a new one takes that of the Mac.
//
//   DUI_SIMULATOR=<udid> node scripts/platforms/ios-panels.mjs [--only id,id] [--built] [--missing]
//
// --built installs the application as it was built before; --missing leaves out the pictures
// that are there.
//
// Other processes draw most of these panels, so the picture is one of the whole screen. A
// picture counts when two in a row are the same and show more than the empty page. They stay in target/ios-panels.
import { execFileSync } from "node:child_process";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const HOST = path("scripts/platforms/ios-panels-host/");
/// Every Swift file of the application; `caseIds` reads the cases from the same list.
const SOURCES = ["Cases.swift", "Sheets.swift", "Bars.swift", "Columns.swift", "Popovers.swift", "Knobs.swift", "StatusBar.swift", "LaunchScenes.swift", "ScreenEdges.swift", "Files.swift", "SystemParts.swift", "main.swift"].map((file) => `${HOST}${file}`);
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

const caseIds = () => [...SOURCES.map((file) => readFileSync(file, "utf8")).join("\n").matchAll(/(?:Panel|Scene)Case\(id: "([^"]+)"/g)].map(([, id]) => id);

const pictureOf = (id, scheme) => `${TARGET}screens/${id}-${scheme}.png`;

/// How long the simulator may take to open the application, which it now and then never answers for.
const OPENS = { tries: 3, timeout: 60_000 };

/// Opens the application anew, with a panel when `env` names one.
function open(device, env = {}) {
  for (let left = OPENS.tries; left > 0; left -= 1) {
    try {
      run("xcrun", ["simctl", "launch", "--terminate-running-process", device, APP], { env: { ...process.env, ...env }, timeout: OPENS.timeout });
      return;
    } catch (error) {
      if (error.code !== "ETIMEDOUT" || left === 1) throw error;
    }
  }
}

/// A picture of the page without a panel, which a panel that is late still shows.
function emptyPage(device) {
  open(device);
  let last;
  for (let count = 1; count <= 20; count += 1) {
    wait(700);
    const now = picture(device);
    if (last?.equals(now)) return now;
    last = now;
  }
  throw new Error("the empty page never stood still");
}

const TAKE = `${TARGET}take.png`;
function picture(device) {
  run("xcrun", ["simctl", "io", device, "screenshot", "--type", "png", TAKE]);
  return readFileSync(TAKE);
}

/// Opens one panel and takes its picture. Returns how often it was taken.
function take(device, data, id, scheme, empty) {
  const [facts, thrown] = ["json", "txt"].map((end) => `${data}/Documents/${id}.${end}`);
  for (const file of [facts, thrown]) rmSync(file, { force: true });
  open(device, { SIMCTL_CHILD_DUI_PANEL: id });
  let last;
  for (let count = 1; count <= 20; count += 1) {
    wait(700);
    const now = picture(device);
    if (last?.equals(now) && !now.equals(empty) && existsSync(facts)) {
      copyFileSync(facts, `${TARGET}screens/${id}.json`);
      renameSync(TAKE, pictureOf(id, scheme));
      return count;
    }
    if (existsSync(thrown)) throw new Error(`UIKit threw: ${readFileSync(thrown, "utf8")}`);
    last = now;
  }
  // What it shows then may say why.
  copyFileSync(TAKE, `${TARGET}missed-${id}-${scheme}.png`);
  throw new Error(!existsSync(facts) ? "it did not open" : last.equals(empty) ? "it opened and drew nothing" : "its picture never stood still");
}

/// The recorded words are English ones.
function checkLanguage(device) {
  const [first] = run("xcrun", ["simctl", "spawn", device, "defaults", "read", "-g", "AppleLanguages"]).match(/[a-z]{2}(?=[-"\s,)])/) ?? [];
  if (first !== "en") throw new Error(`the simulator speaks ${first}, not English: set AppleLanguages and boot it again`);
}

function main() {
  const device = process.env.DUI_SIMULATOR;
  if (!device) throw new Error("DUI_SIMULATOR must name a booted simulator");
  checkLanguage(device);
  const at = process.argv.indexOf("--only");
  const only = at < 0 ? undefined : process.argv[at + 1].split(",");
  mkdirSync(`${TARGET}screens`, { recursive: true });
  run("xcrun", ["simctl", "install", device, process.argv.includes("--built") ? `${TARGET}ios-panels.app` : build()]);
  const data = run("xcrun", ["simctl", "get_app_container", device, APP, "data"]).trim();
  const missed = `${TARGET}missed.txt`;
  rmSync(missed, { force: true });
  const isWanted = (id, scheme) => (!only || only.includes(id)) && !(process.argv.includes("--missing") && existsSync(pictureOf(id, scheme)));
  // The same clock and a full battery in every picture.
  run("xcrun", ["simctl", "status_bar", device, "override", "--time", "9:41", "--dataNetwork", "wifi", "--wifiBars", "3", "--cellularMode", "active", "--cellularBars", "4", "--batteryState", "discharging", "--batteryLevel", "100"]);
  for (const scheme of ["light", "dark"]) {
    const wanted = caseIds().filter((id) => isWanted(id, scheme));
    if (!wanted.length) continue;
    run("xcrun", ["simctl", "ui", device, "appearance", scheme]);
    const empty = emptyPage(device);
    for (const id of wanted) {
      try {
        console.log(`${id} ${scheme}: ${take(device, data, id, scheme, empty)} pictures`);
      } catch (error) {
        // Written at once: a run that is cut short still says why.
        appendFileSync(missed, `${id} ${scheme}: ${error.message.split("\n")[0]}\n`);
      }
    }
  }
  if (existsSync(missed)) console.log(`not taken:\n${readFileSync(missed, "utf8")}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
