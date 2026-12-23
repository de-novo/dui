// Builds the UIKit motion host (scripts/platforms/uikit-motion-host) as a Mac Catalyst app, runs
// the cases of the fixtures in it, without a simulator, and writes down what UIKit and Core
// Animation show. Opt-in: it needs a Mac with Xcode and the Mac Catalyst SDK.
//
//   node scripts/platforms/uikit-motion.mjs            all fixtures
//   node scripts/platforms/uikit-motion.mjs layers     one of them
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { convertMotion } from "./convert-motion.mjs";
import { build, toolchain } from "./uikit-controls.mjs";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const read = (file) => JSON.parse(readFileSync(file, "utf8"));
const SOURCES = ["uikit-motion-host", "motion-host-shared"].map((name) => path(`scripts/platforms/${name}/`));
const FOUND = path("target/uikit-host/motion.json");
const FROM = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
/** One in so many frames of moving items is written down. */
const KEPT = 5;

/** A row for a frame: the step of 1/120 second and the place of each item. The animator counts
 * a step before the items first move. */
const rowsOf = ({ times, places }) =>
  times.map((time, frame) => [Math.round(time * 120) - 1, ...places.flatMap((item) => item[frame])]).filter((_, frame, { length }) => frame % KEPT === 0 || frame === length - 1);

/** The animations that the converter writes for the facts, which the tests look at with the
 * sampler of the model. */
function animationsOf({ name, platform, facts }) {
  const { animations, unresolved } = convertMotion(facts.map((fact) => ({ from: FROM, platform, ...fact })), { target: "card" });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  return animations;
}

const FIXTURES = {
  bodies: { file: "fixtures/native-motion/uikit-bodies.json", cases: ({ facts }) => facts, row: ({ facts }, found) => ({ facts, rows: rowsOf(found) }) },
  layers: { file: "fixtures/native-motion/uikit-layers.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at, animations: animationsOf(row) }) },
  tracks: { file: "fixtures/native-motion/swiftui-tracks.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at, animations: animationsOf(row) }) },
  transitions: { file: "fixtures/native-motion/uikit-transitions.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  screens: { file: "fixtures/native-motion/uikit-screens.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  contents: { file: "fixtures/native-motion/swiftui-contents.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  scrolls: { file: "fixtures/native-motion/swiftui-scrolls.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  widgets: { file: "fixtures/native-motion/uikit-widgets.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  symbols: { file: "fixtures/native-motion/uikit-symbols.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  zooms: { file: "fixtures/native-motion/uikit-zooms.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
};

const host = build("uikit-motion-host", SOURCES.flatMap((dir) => readdirSync(dir).filter((name) => name.endsWith(".swift")).map((name) => dir + name)));
const source = `Measured by scripts/platforms/uikit-motion-host under Mac Catalyst with the iPad idiom, ${toolchain()}`;
const names = process.argv.slice(2);
for (const name of names.length ? names : Object.keys(FIXTURES)) {
  const { file, cases, row } = FIXTURES[name];
  const { rows } = read(path(file));
  writeFileSync(FOUND, JSON.stringify({ [name]: rows.map(cases) }));
  execFileSync(host, [FOUND, FOUND], { stdio: "inherit" });
  const found = read(FOUND)[name];
  const lines = rows.map((given, index) => JSON.stringify(row(given, found[index])));
  writeFileSync(path(file), `{"source": ${JSON.stringify(source)},\n"rows": [\n${lines.join(",\n")}\n]}\n`);
}
