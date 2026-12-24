// Records which font UIKit makes of traits, attributes and the text size setting
// (scripts/platforms/apple-fonts.swift), in the iOS simulator runtime and without booting a
// device. Opt-in: it needs a Mac with Xcode and an iOS simulator runtime.
//
//   node scripts/platforms/apple-fonts.mjs            measure and compare with the files
//   node scripts/platforms/apple-fonts.mjs --write    measure and record
//
// The converter reads rules/input/native-values/apple-font-traits.v1.json; the test of the
// converter reads fixtures/native-fonts/ios.json.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { runPhone } from "./apple-values.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const SEMI_CONDENSED = 80;

/** A measured system font in words: its weight, then what else tells it from the plain one. */
function words({ weight, italic, wdth, family }) {
  if (![undefined, SEMI_CONDENSED].includes(wdth)) throw new Error(`No name for the width ${wdth}`);
  return [weight, italic && "italic", wdth && "semiCondensed", family.endsWith("Monospaced") && "mono"].filter(Boolean).join(" ");
}

const each = (record, change) => Object.fromEntries(Object.entries(record).map(([name, value]) => [name, change(value)]));
/** JSON with one line for each entry of the outer records. */
const lines = (record, depth) =>
  depth === 0
    ? JSON.stringify(record)
    : `{\n${Object.entries(record).map(([name, value]) => `${JSON.stringify(name)}: ${value && typeof value === "object" && !Array.isArray(value) ? lines(value, depth - 1) : JSON.stringify(value)}`).join(",\n")}\n}`;

function files({ system, traits, silent, metrics, cases }) {
  const source = `Measured by scripts/platforms/apple-fonts.swift, iOS ${system}`;
  const unchanging = Object.keys(silent).filter((name) => silent[name]);
  return {
    "rules/input/native-values/apple-font-traits.v1.json": lines(
      { schemaVersion: 1, source, silent: unchanging, traits: each(traits, (sets) => each(sets, words)) }, 2),
    "fixtures/native-fonts/ios.json": lines({ source, cases, metrics }, 2),
  };
}

const directory = mkdtempSync(join(tmpdir(), "apple-fonts-"));
try {
  const measured = runPhone(directory, path("scripts/platforms/apple-fonts.swift"), [], "-parse-as-library");
  for (const [file, text] of Object.entries(files(measured))) {
    if (process.argv.includes("--write")) {
      mkdirSync(dirname(path(file)), { recursive: true });
      writeFileSync(path(file), `${text}\n`);
    } else if (readFileSync(path(file), "utf8") !== `${text}\n`) {
      console.error(`${file} differs from this runtime`);
      process.exitCode = 1;
    }
  }
} finally {
  rmSync(directory, { recursive: true, force: true });
}
