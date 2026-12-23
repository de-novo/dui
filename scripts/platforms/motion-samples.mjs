// Records how the frameworks move a point and a box along an arc, how their simulations run and
// what their marks, veils and pages look like on the way, in fixtures/native-motion/samples.json:
// the Compose host's `MotionKt` and the Flutter
// host's motion_test.dart sample the public classes. crates/dui-core checks the model's
// sampler against it. Opt-in, with the same variables as compose-controls.mjs and
// flutter-controls.mjs; a host that is not named keeps its samples.
//
//   DUI_GRADLE=… JAVA_HOME=… node scripts/platforms/motion-samples.mjs compose
//   DUI_FLUTTER=…            node scripts/platforms/motion-samples.mjs flutter
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as compose from "./compose-controls.mjs";
import * as flutter from "./flutter-controls.mjs";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const OUTPUT = path("fixtures/native-motion/samples.json");

/** The pixels of the sparkling ink, which the painter of ripples is checked against. */
const SPARKLE = path("fixtures/native-motion/flutter-sparkle.json");

const HOSTS = {
  compose() {
    const out = path("target/compose-host/motion.json");
    execFileSync(join(process.env.JAVA_HOME, "bin/java"), ["-cp", compose.build(compose.gradle()), "MotionKt", out]);
    return { source: compose.source(), ...read(out) };
  },
  flutter() {
    const [command, out] = [flutter.flutter(), path("target/flutter-host/motion.json")];
    const env = { ...process.env, DUI_MOTION_OUT: out, DUI_SPARKLE_OUT: SPARKLE };
    execFileSync(command, ["test", "--no-pub", "test/motion_test.dart", "test/sparkle_test.dart"], { cwd: flutter.packaged(command), stdio: ["ignore", "ignore", "inherit"], env });
    return { source: flutter.source(command), ...read(out) };
  },
};

const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const isRow = (value) => Array.isArray(value) && value.every(Number.isFinite);

/** JSON with each list of numbers on one line. */
function text(value, indent = "") {
  const inner = indent + "  ";
  if (isRow(value)) return `[${value.map((number) => Math.round(number * 1e4) / 1e4).join(", ")}]`;
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  const entries = Array.isArray(value) ? value.map((item) => text(item, inner)) : Object.entries(value).map(([key, item]) => `${JSON.stringify(key)}: ${text(item, inner)}`);
  const [open, close] = Array.isArray(value) ? "[]" : "{}";
  return `${open}\n${entries.map((entry) => inner + entry).join(",\n")}\n${indent}${close}`;
}

const samples = (() => {
  try {
    return read(OUTPUT);
  } catch {
    return {};
  }
})();
for (const host of process.argv.slice(2)) samples[host] = HOSTS[host]();
writeFileSync(OUTPUT, text(samples) + "\n");
