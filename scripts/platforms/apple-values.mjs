// Records what Apple's SDK resolves its named colors, fonts and text styles to, in
// `rules/input/native-values/apple-measured.v1.json`. Opt-in: it needs a Mac with Xcode and
// an installed iOS simulator runtime, which it uses without booting a device.
//
//   node scripts/platforms/apple-values.mjs            measure and compare with the file
//   node scripts/platforms/apple-values.mjs --write    measure and record
//   ... --mac                                          only macOS, and keep what iOS has
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const OUTPUT = new URL("../../rules/input/native-values/apple-measured.v1.json", import.meta.url);
const SOURCE = fileURLToPath(new URL("apple-values.swift", import.meta.url));
const run = (command, args) => execFileSync(command, args, { encoding: "utf8", maxBuffer: 1 << 26 });

// The color names come from the recorded file, so a new SDK color is added there first.
const recorded = JSON.parse(readFileSync(OUTPUT, "utf8"));
const names = (platform, type) =>
  Object.keys(recorded.platforms[platform].colors)
    .filter((key) => key.startsWith(type + "."))
    .map((key) => key.slice(type.length + 1).replace(/\[\d+\]$/, ""));

function measureMac(directory, names) {
  const binary = join(directory, "mac");
  run("xcrun", ["--sdk", "macosx", "swiftc", "-target", "arm64-apple-macos26.0", SOURCE, "-o", binary]);
  const list = [...new Set(names)].join(",");
  const plain = JSON.parse(run(binary, [list, "--css-weights"]));
  // Another accent color shows which system colors follow the user's setting.
  const red = JSON.parse(run(binary, [list, "-AppleAccentColor", "0", "-AppleHighlightColor", "1 0.73 0.72 Red"]));
  plain.accentDependent = Object.keys(plain.colors)
    .filter((key) => JSON.stringify(plain.colors[key]) !== JSON.stringify(red.colors[key]))
    .sort();
  return plain;
}

/** Builds a Swift source for the iOS runtime and returns the JSON it prints, without booting a device. */
export function runPhone(directory, source, args, ...options) {
  const binary = join(directory, "ios");
  run("xcrun", ["--sdk", "iphonesimulator", "swiftc", "-target", "arm64-apple-ios26.0-simulator", ...options, source, "-o", binary]);
  const { devices } = JSON.parse(run("xcrun", ["simctl", "list", "devices", "available", "--json"]));
  const device = Object.entries(devices).find(([runtime, list]) => runtime.includes("iOS") && list.length)?.[1][0];
  if (!device) throw new Error("No iOS simulator device is installed");
  return JSON.parse(run("xcrun", ["simctl", "spawn", "--standalone", device.udid, binary, ...args]));
}

const measurePhone = (directory, names) => runPhone(directory, SOURCE, [[...new Set(names)].join(",")]);

// Drops every variant that equals what a reader finds without it.
export function compactVariants(variants) {
  const output = {};
  for (const [key, value] of Object.entries(variants)) {
    const parts = key.split("/");
    const general = [];
    for (let k = parts.length - 1; k > 0; k--)
      general.push(parts.slice(0, k).join("/"), [parts[0], ...parts.slice(k + 1)].join("/"));
    const found = general.map((name) => output[name]).find(Boolean) ?? (key === "dark" ? output.light : undefined);
    if (JSON.stringify(found) !== JSON.stringify(value)) output[key] = value;
  }
  return output;
}

function record(measured) {
  const { system, colors, accentDependent, ...rest } = measured;
  return {
    system,
    colors: Object.fromEntries(
      Object.entries(colors)
        // A color that some appearance puts outside sRGB is not recorded at all.
        .filter(([key, variants]) => {
          const count = key.startsWith("UIKit") ? 8 : key.startsWith("AppKit") ? 4 : 2;
          return Object.keys(variants).length === count;
        })
        .map(([key, variants]) => [key, compactVariants(variants)]),
    ),
    ...(accentDependent ? { accentDependent } : {}),
    ...rest,
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const directory = mkdtempSync(join(tmpdir(), "apple-values-"));
  try {
    const result = {
      ...recorded,
      platforms: {
        iOS: process.argv.includes("--mac") ? recorded.platforms.iOS : record(measurePhone(directory, names("iOS", "UIKit.UIColor"))),
        macOS: record(measureMac(directory, names("macOS", "AppKit.NSColor"))),
      },
    };
    const text = JSON.stringify(result, null, 1).replace(/\[\s+(-?[\d.]+(?:,\s+-?[\d.]+)*)\s+\]/g, (all) => all.replace(/\s+/g, " ")) + "\n";
    if (process.argv.includes("--write")) writeFileSync(OUTPUT, text);
    else if (readFileSync(OUTPUT, "utf8") !== text) {
      console.error("rules/input/native-values/apple-measured.v1.json differs from this SDK");
      process.exitCode = 1;
    }
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
