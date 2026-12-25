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
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const HOST = path("scripts/platforms/ios-panels-host/");
/// Every Swift file of the application; `caseIds` reads the cases from the same list.
const SOURCES = [
  "Cases", "Sheets", "Bars", "Columns", "Popovers", "Knobs", "StatusBar", "PasteButtons", "GlassGrounds", "Interactions", "LaunchScenes", "ScreenEdges",
  "Files", "SystemParts", "main",
].map((file) => `${HOST}${file}.swift`);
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

/// The cases of a kind: `Panel` stands over a page, `Scene` is an application of its own.
const caseIds = (kind) => [...SOURCES.map((file) => readFileSync(file, "utf8")).join("\n").matchAll(new RegExp(`${kind}Case\\(id: "([^"]+)"`, "g"))].map(([, id]) => id);

const pictureOf = (id, scheme) => `${TARGET}screens/${id}-${scheme}.png`;

/// How long the simulator may take to open the application. Now and then the command never answers,
/// also when the application is there.
const OPENS = { tries: 3, timeout: 60_000 };

const TAKE = `${TARGET}take.png`;
function picture(device) {
  run("xcrun", ["simctl", "io", device, "screenshot", "--type", "png", TAKE]);
  return readFileSync(TAKE);
}

/// The application on a device, which shows one panel after the other.
class Host {
  #device;
  #documents;
  #questions = 0;
  #isOpen = false;

  constructor(device, data) {
    [this.#device, this.#documents] = [device, `${data}/Documents`];
    mkdirSync(this.#documents, { recursive: true });
  }

  #file(name, end) {
    return `${this.#documents}/${name}.${end}`;
  }

  /// Asks for a panel by its name; the application reads the file when it has a new number.
  #ask(name) {
    for (const end of ["json", "txt"]) rmSync(this.#file(name, end), { force: true });
    writeFileSync(`${this.#documents}/next.txt`, `${(this.#questions += 1)} ${name}`);
    renameSync(`${this.#documents}/next.txt`, this.#file("ask", "txt"));
  }

  /// Opens the application until it wrote this file, with the panel it starts with, if any.
  #open(file, panel) {
    rmSync(this.#file("ask", "txt"), { force: true });
    this.#isOpen = false;
    for (let left = OPENS.tries; left > 0 && !this.#isOpen; left -= 1) {
      rmSync(file, { force: true });
      try {
        run("xcrun", ["simctl", "launch", "--terminate-running-process", this.#device, APP], { timeout: OPENS.timeout, env: { ...process.env, SIMCTL_CHILD_DUI_PANEL: panel ?? "" } });
      } catch (error) {
        if (error.code !== "ETIMEDOUT") throw error;
      }
      for (let count = 0; count < 20 && !this.#isOpen; count += 1) {
        this.#isOpen = existsSync(file);
        if (!this.#isOpen) wait(500);
      }
    }
    if (!this.#isOpen) throw new Error("the application did not open");
  }

  /// Shows a panel of the application that is open. Returns its picture and how often it was taken.
  show(name, empty) {
    if (!this.#isOpen) this.#open(this.#file("page", "json"));
    this.#ask(name);
    return this.#still(name, empty);
  }

  /// Starts the application as a case of its own, which nothing can follow.
  start(name, empty) {
    this.#open(this.#file(name, "json"), name);
    this.#isOpen = false;
    return this.#still(name, empty);
  }

  /// Takes pictures until two in a row are the same and not `empty`.
  #still(name, empty) {
    const [facts, thrown] = ["json", "txt"].map((end) => this.#file(name, end));
    let last;
    for (let count = 1; count <= 20; count += 1) {
      wait(700);
      const now = picture(this.#device);
      if (last?.equals(now) && !(empty && now.equals(empty)) && existsSync(facts)) return { now, count, facts };
      if (existsSync(thrown)) {
        this.#isOpen = false;
        throw new Error(`UIKit threw: ${readFileSync(thrown, "utf8")}`);
      }
      last = now;
    }
    // The next panel begins in an application that is opened anew.
    this.#isOpen = false;
    throw new Error(!existsSync(facts) ? "it did not open" : empty && last.equals(empty) ? "it opened and drew nothing" : "its picture never stood still");
  }
}

/// Opens one case and takes its picture. Returns how often it was taken.
function take(host, id, scheme, empty) {
  try {
    const { count, facts } = caseIds("Scene").includes(id) ? host.start(id, empty) : host.show(id, empty);
    copyFileSync(facts, `${TARGET}screens/${id}.json`);
    renameSync(TAKE, pictureOf(id, scheme));
    return count;
  } catch (error) {
    // What it shows then may say why.
    if (existsSync(TAKE)) copyFileSync(TAKE, `${TARGET}missed-${id}-${scheme}.png`);
    throw error;
  }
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
  const host = new Host(device, data);
  const missed = `${TARGET}missed.txt`;
  rmSync(missed, { force: true });
  const isWanted = (id, scheme) => (!only || only.includes(id)) && !(process.argv.includes("--missing") && existsSync(pictureOf(id, scheme)));
  // The same clock and a full battery in every picture.
  run("xcrun", ["simctl", "status_bar", device, "override", "--time", "9:41", "--dataNetwork", "wifi", "--wifiBars", "3", "--cellularMode", "active", "--cellularBars", "4", "--batteryState", "discharging", "--batteryLevel", "100"]);
  for (const scheme of ["light", "dark"]) {
    const wanted = [...caseIds("Panel"), ...caseIds("Scene")].filter((id) => isWanted(id, scheme));
    if (!wanted.length) continue;
    run("xcrun", ["simctl", "ui", device, "appearance", scheme]);
    // The page without a panel, which a panel that is late still shows.
    const { now: empty } = host.show("page");
    for (const id of wanted) {
      try {
        console.log(`${id} ${scheme}: ${take(host, id, scheme, empty)} pictures`);
      } catch (error) {
        // Written at once: a run that is cut short still says why.
        appendFileSync(missed, `${id} ${scheme}: ${error.message.split("\n")[0]}\n`);
      }
    }
  }
  if (existsSync(missed)) console.log(`not taken:\n${readFileSync(missed, "utf8")}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
