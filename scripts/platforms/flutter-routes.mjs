// Records how the pages of Flutter's Material page routes move on Android in
// fixtures/native-motion/flutter-routes.json: the Flutter host's routes_test.dart reads where the
// page that comes and the page below it are, and how opaque each is, every 25 ms of a push and a
// pop, for the default route and a route with lengths of its own. Each row has the `route` fact
// of one page and its converted animations; crates/dui-core/tests/native_motion.rs samples them.
// The pages are 400 wide, the card of the test 100, so a place is a quarter of the page's.
// Opt-in, with the variable of flutter-controls.mjs:
//
//   DUI_FLUTTER=… node scripts/platforms/flutter-routes.mjs [TAKEN.json]
//
// With TAKEN.json, the rows are made again from that output of routes_test.dart.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { convertMotion } from "./convert-motion.mjs";
import * as flutter from "./flutter-controls.mjs";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const OUTPUT = path("fixtures/native-motion/flutter-routes.json");
const FROM = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const CARD = 100;

/** How far Flutter's own curve may be from the model's: `Cubic` stops its bisection once the time
 * it finds is within 0.001 of the asked one (`_cubicErrorBound`, animation/curves.dart). In the
 * second part of `Curves.easeInOutCubicEmphasized` that is 0.001 of its 0.833 of the time, at a
 * slope of at most (0.82 - 0.4) / (0.208333 - 0.166666) = 10.08, so 0.0084 of the way: 0.21 of
 * the card's slide of 25. */
const TOLERANCE = 0.001 * (1 - 0.166666) * ((0.82 - 0.4) / (0.208333 - 0.166666)) * 25;

/** The routes of the host, as the adapter gives them. */
const ROUTES = {
  plain: { type: "MaterialPageRoute" },
  timed: { type: "MaterialPageRoute", arguments: { transitionDuration: 600, reverseTransitionDuration: 200 } },
};

function animationsOf(name, fact) {
  const { animations, unresolved } = convertMotion([{ from: FROM, platform: "Flutter", ...fact }], { target: "card" });
  if (unresolved.length) throw new Error(`${name}: ${unresolved[0].reason}`);
  return animations;
}

/** The rows of one page of one case: the page that comes on a push and goes on a pop, and the
 * page below, which goes on a push and comes back on a pop. */
function rowsOf(taken, name, route) {
  const sides = [
    ["top", { side: "pushed", ...route }, { push: "enter", pop: "exit" }],
    ["below", { side: "below", type: "MaterialPageRoute", next: route }, { push: "exit", pop: "enter" }],
  ];
  return sides.flatMap(([page, fact, phases]) =>
    ["push", "pop"].map((way) => {
      const facts = [{ motion: "route", targetPlatform: "android", ...fact }];
      const at = taken[name][way]
        .map((sample, index) => [index * taken.stepMs, sample[page]])
        .filter(([, { x }]) => x !== null)
        .map(([time, { x, opacity }]) => [time, { matrix: [1, 0, 0, 1, (x / taken.width) * CARD, 0], opacity }]);
      const label = `the ${page === "top" ? "page" : "page below"} of a ${name} Material route on a ${way}`;
      return { name: label, platform: "Flutter", phase: phases[way], facts, tolerance: TOLERANCE, animations: animationsOf(label, facts[0]), at };
    }),
  );
}

/** The rows of what routes_test.dart took. */
export const rows = (taken) => Object.entries(ROUTES).flatMap(([name, route]) => rowsOf(taken, name, route));

/** What routes_test.dart takes. */
function take() {
  const [command, out] = [flutter.flutter(), path("target/flutter-host/routes.json")];
  execFileSync(command, ["test", "--no-pub", "test/routes_test.dart"], { cwd: flutter.packaged(command), stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, DUI_ROUTES_OUT: out } });
  return { ...JSON.parse(readFileSync(out, "utf8")), source: `${flutter.source(command)}, routes_test.dart` };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const taken = process.argv[2] ? JSON.parse(readFileSync(process.argv[2], "utf8")) : take();
  const lines = rows(taken).map((row) => "    " + JSON.stringify(row));
  writeFileSync(OUTPUT, `{\n  "source": ${JSON.stringify(taken.source)},\n  "stepMs": ${taken.stepMs},\n  "width": ${taken.width},\n  "taken": ${JSON.stringify({ plain: taken.plain, timed: taken.timed })},\n  "rows": [\n${lines.join(",\n")}\n  ]\n}\n`);
}
