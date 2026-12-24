// Runs the UIKit reference host (scripts/platforms/uikit-host) in the runtime of an iPhone and
// records what it measures in rules/controls/measured/uikit-phone.v1.json. No device is started:
// `simctl spawn --standalone` runs the host alone in the files of a simulator. There UIKit answers
// for its layout, fonts and colors, and the layers draw themselves. Nothing draws glass and blur,
// and a view that needs a running app stops the process; `unanswered` names those cases.
// Opt-in: it needs a Mac with Xcode and an iOS simulator. The pictures stay in
// target/uikit-phone/pictures.
//
//   node scripts/platforms/uikit-phone.mjs            measure and compare with the file
//   node scripts/platforms/uikit-phone.mjs --write    measure and record
//   … --only a,b                                      draw the cases with these names to target/uikit-phone/some, record nothing
//
// uikit-tints.mjs draws the cases of the same host in an app with a tint of its own.
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compact, record, swiftSources } from "./appkit-controls.mjs";
import { toolchain } from "./uikit-controls.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const OUTPUT = path("rules/controls/measured/uikit-phone.v1.json");
const HOST = path("scripts/platforms/uikit-host/");
const TARGET = path("target/uikit-phone/");
/// Processes that draw at once, each its share of the cases.
const PARTS = 4;
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 28 });

/// Builds sources for the simulator of an iPhone and returns the executable.
function build(name, sources) {
  mkdirSync(TARGET, { recursive: true });
  const executable = TARGET + name;
  run("xcrun", ["--sdk", "iphonesimulator", "swiftc", "-Onone", "-j", "2", "-target", "arm64-apple-ios26.0-simulator", ...sources, "-o", executable]);
  return executable;
}

/// An iPhone whose runtime is installed.
function phone() {
  const { devices } = JSON.parse(run("xcrun", ["simctl", "list", "devices", "available", "--json"]));
  const found = Object.entries(devices).flatMap(([runtime, list]) => (runtime.includes("iOS") ? list : [])).find(({ name }) => name.startsWith("iPhone"));
  if (!found) throw new Error("no iPhone simulator is installed");
  return found.udid;
}

/// Runs the host alone; resolves with its output and whether it came to its end.
const alone = (device, args) =>
  new Promise((resolve, reject) => {
    const child = spawn("xcrun", ["simctl", "spawn", "--standalone", device, ...args]);
    const output = { stdout: "", stderr: "" };
    for (const name of ["stdout", "stderr"]) child[name].on("data", (data) => (output[name] += data));
    child.on("error", reject);
    child.on("close", (code) => resolve({ ...output, ended: code === 0 }));
  });

/// The facts of some cases, and the names of those that stopped the host twice: some stop it only now
/// and then. The host goes through them in its own order, so after a stop it goes on with the last
/// it began, or with the ones behind it.
async function measured({ device, executable }, folder, names, tint) {
  const [stopped, unanswered] = [new Set(), []];
  rmSync(folder, { recursive: true, force: true });
  for (let left = names; left.length; ) {
    const { stderr, ended } = await alone(device, [executable, folder, "--scales", "3", "--cases", left.join(","), ...(tint ? ["--tint", tint] : [])]);
    if (ended) break;
    const last = [...stderr.matchAll(/^case (.+)$/gm)].at(-1)?.[1];
    if (!last) throw new Error(`the host did not start: ${stderr.slice(-400)}`);
    const isSecond = stopped.has(last);
    if (isSecond) unanswered.push(last);
    stopped.add(last);
    left = left.slice(left.indexOf(last) + (isSecond ? 1 : 0));
  }
  const lines = readFileSync(`${folder}/cases.jsonl`, "utf8").trim().split("\n");
  const told = new Map(lines.map((line) => JSON.parse(line)).map((one) => [`${one.name} ${one.id}`, one]));
  return { cases: [...told.values()].filter(({ name }) => !unanswered.includes(name)), unanswered, folder };
}

/// How much wider UIKit sets each letter of the system font than the Mac does, by font size.
async function spacing(device) {
  const source = path("scripts/platforms/uikit-spacing.swift");
  const mac = `${TARGET}spacing-mac`;
  run("xcrun", ["--sdk", "macosx", "swiftc", source, "-o", mac]);
  const { stdout } = await alone(device, [build("spacing", [source])]);
  const [narrow, wide] = [run(mac, []), stdout].map((text) => JSON.parse(text));
  const wider = Object.entries(wide).map(([size, width]) => [size, Math.round((width - narrow[size]) * 1e4) / 1e4]);
  return Object.fromEntries(wider.filter(([, by]) => by !== 0));
}

/// What the host says of the system, which is no case.
async function general({ device, executable }, target, tint) {
  const folder = `${target}general`;
  await alone(device, [executable, folder, "--scales", "3", "--cases", "none", ...(tint ? ["--tint", tint] : [])]);
  return JSON.parse(readFileSync(`${folder}/facts.json`, "utf8"));
}

/// The host, built for an iPhone that is installed.
export const phoneHost = () => ({ device: phone(), executable: build("uikit-host", swiftSources(HOST)) });

/// What the host measures: every case, or those whose name has one of `only`, in an app with the
/// `tint` when there is one. The pictures come to stand in `target`.
export async function drawn(host, target, { only, tint } = {}) {
  const listed = (await alone(host.device, [host.executable, "--list"])).stdout.trim().split("\n");
  const names = listed.filter((name) => !only || only.some((part) => name.includes(part)));
  const shares = Array.from({ length: PARTS }, (_, part) => names.filter((_, at) => at % PARTS === part)).filter((share) => share.length);
  mkdirSync(target, { recursive: true });
  const parts = await Promise.all(shares.map((share, at) => measured(host, `${target}part-${at}`, share, tint)));
  const found = parts.flatMap(({ cases }) => cases).sort((a, b) => listed.indexOf(a.name) - listed.indexOf(b.name));
  rmSync(`${target}pictures`, { recursive: true, force: true });
  mkdirSync(`${target}pictures`);
  for (const { folder } of parts) {
    for (const name of readdirSync(`${folder}/pictures`)) renameSync(`${folder}/pictures/${name}`, `${target}pictures/${name}`);
  }
  const { system, colors } = await general(host, target, tint);
  const cases = compact({ cases: found.map(({ id, facts }) => ({ id, ...facts })) });
  return { system, colors, unanswered: parts.flatMap(({ unanswered }) => unanswered).sort(), cases };
}

async function main() {
  const at = process.argv.indexOf("--only");
  const only = at < 0 ? undefined : process.argv[at + 1].split(",");
  const host = phoneHost();
  const target = only ? `${TARGET}some/` : TARGET;
  const { system, colors, unanswered, cases } = await drawn(host, target, { only });
  // A run that only compares keeps the date of the recorded one.
  const date = process.argv.includes("--write") || only ? new Date().toISOString().slice(0, 10) : JSON.parse(readFileSync(OUTPUT, "utf8")).measured;
  const document = {
    schemaVersion: 1,
    source: `Measured by scripts/platforms/uikit-host in the runtime of an iPhone, ${toolchain()}`,
    measured: date,
    system: { ...system, spacing: await spacing(host.device) },
    colors,
    unanswered,
    cases,
  };
  if (!only) return record("uikit-phone", OUTPUT, document);
  writeFileSync(`${target}facts.json`, JSON.stringify(document, null, 1));
  console.log(`${Object.keys(cases).length} cases, not answered: ${unanswered.join(", ") || "none"}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
