// Builds the UIKit motion host (scripts/platforms/uikit-motion-host) as a Mac Catalyst app, runs
// the cases of the fixtures in it, without a simulator, and writes down what UIKit and Core
// Animation show. Opt-in: it needs a Mac with Xcode and the Mac Catalyst SDK.
//
//   node scripts/platforms/uikit-motion.mjs            all fixtures
//   node scripts/platforms/uikit-motion.mjs layers     one of them
import { convertMotion } from "../../adapters/native-map/offline-styles.mts";
import { clock, path, read, shownBy, sourcesOf, writeRows } from "./motion-host.mjs";
import { build, toolchain } from "./uikit-controls.mjs";

const FROM = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
/** One in so many frames of moving items is written down. */
const KEPT = 5;

/** A row for a frame: the step of 1/120 second and the place of each item. The animator counts
 * a step before the items first move. */
const rowsOf = ({ times, places }) =>
  times.map((time, frame) => [Math.round(time * 120) - 1, ...places.flatMap((item) => item[frame])]).filter((_, frame, { length }) => frame % KEPT === 0 || frame === length - 1);

/** Whether the animator showed every step. A busy Mac skips some, and then their times are wrong. */
const isWhole = ({ times }) => times.every((time, frame) => frame === 0 || (time - times[frame - 1]) * 120 < 1.5);
const TRIES = 20;

/** What the host shows of the cases, where those that are not whole are shown again. */
async function wholeBy(show, cases, whole) {
  const found = await show(cases);
  for (let count = 0; count < TRIES; count++) {
    const broken = found.flatMap((one, index) => (whole(one) ? [] : [index]));
    if (!broken.length) return found;
    const again = await show(broken.map((index) => cases[index]));
    broken.forEach((index, place) => (found[index] = again[place]));
  }
  throw new Error("The Mac is too busy to show every step");
}

/** The animations that the converter writes for the facts, which the tests look at with the
 * sampler of the model. */
function animationsOf({ name, platform, facts }) {
  const { animations, unresolved } = convertMotion(facts.map((fact) => ({ from: FROM, platform, ...fact })), { target: "card" });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  return animations;
}

/** The row with what an animation of the application gave in the fact for it. */
function withSamples(row, { at, samples }) {
  const given = ({ type, arguments: values }) => ({ type, arguments: type === "CustomAnimation" ? { samples } : { ...values, animation: given(values.animation) } });
  const sampled = { ...row, facts: row.facts.map((fact) => ({ ...fact, spec: given(fact.spec) })), at };
  return { ...sampled, animations: animationsOf(sampled) };
}

const FIXTURES = {
  bodies: { whole: isWhole, file: "fixtures/native-motion/uikit-bodies.json", cases: ({ facts }) => facts, row: ({ facts }, found) => ({ facts, rows: rowsOf(found) }) },
  layers: { file: "fixtures/native-motion/uikit-layers.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at, animations: animationsOf(row) }) },
  tracks: { file: "fixtures/native-motion/swiftui-tracks.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at, animations: animationsOf(row) }) },
  transitions: { file: "fixtures/native-motion/uikit-transitions.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  screens: { file: "fixtures/native-motion/uikit-screens.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  contents: { file: "fixtures/native-motion/swiftui-contents.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  customs: { file: "fixtures/native-motion/swiftui-customs.json", cases: (row) => row, row: withSamples },
  glass: { file: "fixtures/native-motion/swiftui-glass.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  texts: { held: true, file: "fixtures/native-motion/swiftui-texts.json", cases: (row) => row, row: (row, { glyphs, at }) => ({ ...row, glyphs, at }) },
  scrolls: { file: "fixtures/native-motion/swiftui-scrolls.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  widgets: { file: "fixtures/native-motion/uikit-widgets.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  symbols: { file: "fixtures/native-motion/uikit-symbols.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  running: { held: true, file: "fixtures/native-motion/uikit-running.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  interrupted: { held: true, file: "fixtures/native-motion/uikit-interrupted.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  carets: { alone: true, file: "fixtures/native-motion/uikit-carets.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  places: { file: "fixtures/native-motion/swiftui-scroll-places.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  phases: { held: true, file: "fixtures/native-motion/swiftui-phases.json", cases: (row) => row, row: (row, { begins, at }) => ({ ...row, begins, at }) },
  followed: { held: true, file: "fixtures/native-motion/swiftui-followed.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
  // UIKit zooms by the time of the machine.
  zooms: { alone: true, file: "fixtures/native-motion/uikit-zooms.json", cases: (row) => row, row: (row, { at }) => ({ ...row, at }) },
};

const folder = path("target/uikit-host/");
const host = build("uikit-motion-host", sourcesOf("uikit-motion-host"));
const source = `Measured by scripts/platforms/uikit-motion-host under Mac Catalyst with the iPad idiom, ${toolchain()}`;
const names = process.argv.slice(2);
for (const name of names.length ? names : Object.keys(FIXTURES)) {
  const { file, cases, row, alone, held, whole = () => true } = FIXTURES[name];
  const { rows } = read(path(file));
  const library = held && clock("arm64-apple-ios26.0-macabi", folder);
  const found = await wholeBy((given) => shownBy(host, name, given, { folder, alone, held: library }), rows.map(cases), whole);
  writeRows(path(file), source, { rows: rows.map((given, index) => row(given, found[index])) });
}
