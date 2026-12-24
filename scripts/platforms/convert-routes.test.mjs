// The pages of Flutter's page routes: which transition the route takes from its theme and the
// platform, how long it runs each way, and how the page below follows the route above it.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { convertMotion } from "./convert-motion.mjs";
import { rows } from "./flutter-routes.mjs";

const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "Flutter", ...fact }], { target: "card" });
const route = (fact) => convert({ motion: "route", ...fact });
const widget = (type, given = {}) => convert({ motion: "widget", type, arguments: given }).animations;
const lengths = ({ animations }) => animations.map(({ trigger, timing }) => [trigger.phase, timing.durationMs]);

test("a Material page on Android fades forwards, as its theme's default builder does", () => {
  const pushed = route({ type: "MaterialPageRoute", side: "pushed", targetPlatform: "android" });
  assert.deepEqual(pushed.unresolved, []);
  assert.deepEqual(pushed.animations, widget("FadeForwardsPageTransitionsBuilder", { duration: 450 }));
});

test("a route that overrides its lengths runs each way for its own", () => {
  const pushed = route({ type: "MaterialPageRoute", side: "pushed", targetPlatform: "android", arguments: { transitionDuration: 600, reverseTransitionDuration: 200 } });
  assert.deepEqual(new Set(lengths(pushed).map(String)), new Set(["enter,600", "exit,200"]));
});

test("the theme's builders replace the defaults, and a platform it leaves out falls back", () => {
  const pageTransitionsTheme = { builders: { android: { type: "ZoomPageTransitionsBuilder", arguments: { backgroundColor: "#00ff00" } } } };
  const zoomed = route({ type: "MaterialPageRoute", side: "pushed", targetPlatform: "android", pageTransitionsTheme });
  assert.deepEqual(zoomed.animations, widget("ZoomPageTransitionsBuilder", { backgroundColor: "#00ff00", duration: 300 }));
  // On macOS the route takes its length from the Cupertino builder and its picture from the zoom.
  const mac = route({ type: "MaterialPageRoute", side: "pushed", targetPlatform: "macOS", pageTransitionsTheme: { builders: { linux: "ZoomPageTransitionsBuilder" } } });
  assert.match(mac.unresolved[0].reason, /color/);
  const ios = route({ type: "MaterialPageRoute", side: "pushed", targetPlatform: "iOS", pageTransitionsTheme: { builders: {} } });
  assert.deepEqual(ios.animations, widget("CupertinoPageTransition", { duration: 500 }));
});

test("a Cupertino page always slides for 500 ms, and a full-screen dialog rises", () => {
  assert.deepEqual(route({ type: "CupertinoPageRoute", side: "pushed", targetPlatform: "android" }).animations, widget("CupertinoPageTransition", { duration: 500 }));
  assert.deepEqual(route({ type: "CupertinoPageRoute", side: "pushed", targetPlatform: "android", fullscreenDialog: true }).animations, widget("CupertinoFullscreenDialogTransition", { duration: 500 }));
});

test("the page below follows the route above by its own builder or the one handed down", () => {
  const below = (type, next) => route({ type, side: "below", targetPlatform: "android", next }).animations;
  assert.deepEqual(below("MaterialPageRoute", { type: "MaterialPageRoute" }), widget("FadeForwardsPageTransitionsBuilder.delegatedTransition", { duration: 450 }));
  assert.deepEqual(below("MaterialPageRoute", { type: "CupertinoPageRoute" }), widget("CupertinoPageTransition.delegatedTransition", { duration: 500 }));
  assert.deepEqual(below("CupertinoPageRoute", { type: "MaterialPageRoute" }), widget("FadeForwardsPageTransitionsBuilder.delegatedTransition", { duration: 450 }));
  assert.deepEqual(below("MaterialPageRoute", { type: "MaterialPageRoute", fullscreenDialog: true }), []);
});

test("the page below goes as long as the route above comes, and comes back as long as it goes", () => {
  const below = route({ type: "MaterialPageRoute", side: "below", targetPlatform: "android", next: { type: "MaterialPageRoute", arguments: { transitionDuration: 600, reverseTransitionDuration: 200 } } });
  assert.deepEqual(new Set(lengths(below).map(String)), new Set(["exit,600", "enter,200"]));
});

test("a route without its platform, or of a class of the application, stays unresolved", () => {
  assert.match(route({ type: "MaterialPageRoute", side: "pushed" }).unresolved[0].reason, /platform the application runs on/);
  assert.match(route({ type: "MyRoute", side: "pushed", targetPlatform: "android" }).unresolved[0].reason, /no motion rule/);
  assert.match(route({ type: "MaterialPageRoute", side: "below", targetPlatform: "android" }).unresolved[0].reason, /route above/);
});

test("the recorded pages of Flutter's routes are converted as they are now", () => {
  const recorded = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/flutter-routes.json", import.meta.url), "utf8"));
  assert.deepEqual(rows({ ...recorded.taken, stepMs: recorded.stepMs, width: recorded.width }), recorded.rows);
});
