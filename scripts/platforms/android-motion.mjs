// Lets the movements of Android's own framework run in the reference host
// (scripts/platforms/android-host, dui.host.Motion) on a clock that the host moves, and records
// where things are at each time in fixtures/native-motion/android.json. Opt-in, with the same
// setup as android-controls.mjs. Times are in milliseconds from the call that starts the
// movement; the framework begins one or two frames later, as on a device.
//
//   JAVA_HOME=… node scripts/platforms/android-motion.mjs            compare with the record
//   JAVA_HOME=… node scripts/platforms/android-motion.mjs --write    record
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { ROOT, build, command } from "./android-controls.mjs";

const OUTPUT = fileURLToPath(new URL("../../fixtures/native-motion/android.json", import.meta.url));

function measured() {
  const file = join(ROOT, "motion.json");
  const options = ["-Djava.awt.headless=true", "-Xmx2g", "-cp", build(), "dui.host.Motion", join(ROOT, "platform"), file];
  execFileSync(command("java"), options, { stdio: ["ignore", "ignore", "inherit"] });
  return JSON.parse(readFileSync(file, "utf8"));
}

/// JSON with one movement on each line.
function written({ release, takes }) {
  const lines = Object.entries(takes).map(([name, take]) => `    ${JSON.stringify(name)}: ${JSON.stringify(take)}`);
  const source = `Android ${release}, scripts/platforms/android-host (dui.host.Motion): the framework's own classes, run by layoutlib`;
  return `{\n  "source": ${JSON.stringify(source)},\n  "takes": {\n${lines.join(",\n")}\n  }\n}\n`;
}

const text = written(measured());
if (process.argv.includes("--write")) writeFileSync(OUTPUT, text);
const same = readFileSync(OUTPUT, "utf8") === text;
console.log(`android motion: ${same ? "same as recorded" : "differs from the recorded file"}`);
if (!same) process.exitCode = 1;
