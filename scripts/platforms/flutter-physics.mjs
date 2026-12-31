// Records where the content of a Flutter scroll view goes once the finger lets go, in
// fixtures/native-motion/flutter-physics.json: the Flutter host's physics_test.dart runs
// `createBallisticSimulation` of each physics, and each row has the facts that the adapter gives.
// Opt-in, with the variable of flutter-controls.mjs:
//
//   DUI_FLUTTER=… node scripts/platforms/flutter-physics.mjs
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import * as flutter from "./flutter-controls.mjs";
import { convertMotion } from "../../adapters/native-map/offline-styles.mts";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const OUTPUT = path("fixtures/native-motion/flutter-physics.json");
const FROM = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };

/** A list of 1000 points past its viewport of 400, on a screen of one pixel to a point that shows a
 * frame each 16 ms, as the host samples it. */
const view = { extents: [0, 1000], viewport: 400, pixelRatio: 1, refreshRate: 62.5 };
const physics = (call, from, velocity, given) => ({ call, values: { from }, velocity, ...(given ? { arguments: given } : {}), ...view });

/** The facts of each sampled case. */
export const CASES = {
  ClampingScrollPhysics: physics("ClampingScrollPhysics", 100, 2000),
  "ClampingScrollPhysics.slow": physics("ClampingScrollPhysics", 100, 10),
  "ClampingScrollPhysics.past": physics("ClampingScrollPhysics", -50, 0),
  "ClampingScrollPhysics.edge": physics("ClampingScrollPhysics", 900, 3000),
  RangeMaintainingScrollPhysics: physics("RangeMaintainingScrollPhysics", 100, 2000, { parent: { type: "ClampingScrollPhysics" } }),
  AlwaysScrollableScrollPhysics: physics("AlwaysScrollableScrollPhysics", 100, 2000, { parent: { type: "BouncingScrollPhysics" } }),
  NeverScrollableScrollPhysics: physics("NeverScrollableScrollPhysics", 100, 2000),
  BouncingScrollPhysics: physics("BouncingScrollPhysics", 100, 2000),
  "BouncingScrollPhysics.short": physics("BouncingScrollPhysics", 100, 800),
  "BouncingScrollPhysics.slow": physics("BouncingScrollPhysics", 100, 10),
  "BouncingScrollPhysics.back": physics("BouncingScrollPhysics", 100, -3000),
  "BouncingScrollPhysics.past": physics("BouncingScrollPhysics", -60, 0),
  "BouncingScrollPhysics.fast": physics("BouncingScrollPhysics", 100, 2000, { decelerationRate: "ScrollDecelerationRate.fast" }),
  PageScrollPhysics: physics("PageScrollPhysics", 430, 500),
  "PageScrollPhysics.slow": physics("PageScrollPhysics", 230, 0),
};

function animationsOf(name, fact) {
  const { animations, unresolved } = convertMotion([{ from: FROM, platform: "Flutter", ...fact }], { target: "card" });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  return animations;
}

function measure() {
  const command = flutter.flutter();
  const out = path("target/flutter-host/physics.json");
  execFileSync(command, ["test", "--no-pub", "test/physics_test.dart"], { cwd: flutter.packaged(command), stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, DUI_PHYSICS_OUT: out } });
  return { source: flutter.source(command), ...JSON.parse(readFileSync(out, "utf8")) };
}

/** How far a place may be off: the keyframes of a simulation keep its way to within 0.05
 * (motion/native/release.rs), and the host writes places to four decimals. */
const NEAR = 0.06;

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { source, stepMs, cases } = measure();
  const rows = Object.entries(CASES).map(([name, fact]) => {
    const measured = cases[name] ?? (() => { throw new Error(`the host did not sample ${name}`); })();
    const places = measured.moves ? measured.places : [fact.values.from];
    const facts = [{ motion: "started", input: "widgets.Positioned.top", unit: "dp", ...fact }];
    return { name, platform: "Flutter", facts, moves: measured.moves, animations: animationsOf(name, facts[0]), tolerance: NEAR, at: places.map((place, step) => [step * stepMs, { top: place }]) };
  });
  const lines = rows.map((row) => "    " + JSON.stringify(row));
  writeFileSync(OUTPUT, `{\n  "source": ${JSON.stringify(`${source}, physics_test.dart`)},\n  "rows": [\n${lines.join(",\n")}\n  ]\n}\n`);
}
