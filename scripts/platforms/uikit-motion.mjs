// Builds the UIKit motion host (scripts/platforms/uikit-motion-host) as a Mac Catalyst app, runs
// the cases of fixtures/native-motion/uikit-bodies.json in it, without a simulator, and writes
// down where UIKit has the items. Opt-in: it needs a Mac with Xcode and the Mac Catalyst SDK.
//
//   node scripts/platforms/uikit-motion.mjs
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { build, toolchain } from "./uikit-controls.mjs";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const BODIES = path("fixtures/native-motion/uikit-bodies.json");
const FOUND = path("target/uikit-host/motion.json");
/** One in so many frames is written down. */
const KEPT = 5;

/** A row for a frame: the step of 1/120 second and the place of each item. The animator counts
 * a step before the items first move. */
const rowsOf = ({ times, places }) =>
  times.map((time, frame) => [Math.round(time * 120) - 1, ...places.flatMap((item) => item[frame])]).filter((_, frame, { length }) => frame % KEPT === 0 || frame === length - 1);

function text({ source, bodies }) {
  const body = ({ rows, ...facts }) => `{"facts": ${JSON.stringify(facts)},\n  "rows": [${rows.map((row) => JSON.stringify(row)).join(", ")}]}`;
  return `{"source": ${JSON.stringify(source)},\n"bodies": [\n${bodies.map(body).join(",\n")}\n]}\n`;
}

const bodies = JSON.parse(readFileSync(BODIES, "utf8")).bodies.map(({ facts }) => facts);
const HOST = path("scripts/platforms/uikit-motion-host/");
const sources = readdirSync(HOST).filter((name) => name.endsWith(".swift")).map((name) => HOST + name);
const host = build("uikit-motion-host", sources);
writeFileSync(FOUND, JSON.stringify({ bodies }));
execFileSync(host, [FOUND, FOUND], { stdio: "inherit" });
const found = JSON.parse(readFileSync(FOUND, "utf8")).bodies;
const source = `Measured by scripts/platforms/uikit-motion-host under Mac Catalyst with the iPad idiom, ${toolchain()}`;
writeFileSync(BODIES, text({ source, bodies: bodies.map((facts, index) => ({ ...facts, rows: rowsOf(found[index]) })) }));
