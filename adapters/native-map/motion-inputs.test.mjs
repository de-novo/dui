// Frozen before moving motion dispatch to Rust. Compare concrete curve
// values, field order and the original wording of negative cases.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "../../scripts/platforms/convert-motion.mjs";
import { curveOf } from "./motion-solvers.mts";
import { argumentsOf, MotionGap, ruleOf } from "./motion-table.mts";
import { milliseconds, timingOf } from "./motion-timing.mts";

test("named and parameterized curves keep ordered points and unresolved reasons", () => {
  const file = new URL("../../crates/dui-native-map/tests/motion_curves.jsonl", import.meta.url);
  for (const row of readFileSync(file, "utf8").trim().split("\n")) {
    const [, [platform, spec], expected] = JSON.parse(row);
    const read = () => curveOf(platform, spec);
    if (expected.gap) assert.throws(read, { name: "Error", message: expected.gap });
    else assert.equal(JSON.stringify(read()), JSON.stringify(expected.result), row);
  }
});

test("renamed inputs preserve the original reference, including an explicitly absent override", () => {
  const value = { callback: () => "猫" };
  const rule = { rename: { incoming: "child" }, defaults: { child: "fallback", flag: true }, switches: { flag: { child: "on", another: 2 } } };
  assert.equal(argumentsOf(rule, { incoming: value }).child, value);
  assert.deepEqual(argumentsOf(rule, { incoming: undefined }), { child: undefined, flag: true, another: 2 });
  assert.deepEqual(Object.keys(argumentsOf(rule, { incoming: value })), ["child", "flag", "another"]);
  assert.throws(() => argumentsOf(rule, { ["__proto__"]: 0, "起点": 1 }), /argument: __proto__, 起点/);
  assert.equal(ruleOf("iOS", "curves", "constructor"), undefined);
});

test("unknown motion in the middle retains its source and does not consume a target id", () => {
  const change = (easing, line) => ({
    platform: "Compose", motion: "animate", input: "alpha", values: { from: 0, to: 1 },
    spec: { type: "tween", arguments: { easing } },
    from: { syntax: "modifier", text: "α", location: { file: "動き.kt", line, column: 2, start: 1, end: 3 } },
  });
  const missing = change("不明", 7);
  const result = convertMotion([change("LinearEasing", 4), missing, change("FastOutSlowInEasing", 8)], { target: "card" });
  assert.deepEqual(result.animations.map(({ id, location }) => [id, location.line]), [["card/motion-1", 4], ["card/motion-2", 8]]);
  assert.deepEqual(result.unresolved, [{ ...missing.from, reason: "The curve is not known: 不明" }]);
});

test("delays within an alternating repeat preserve their own unsupported reason", () => {
  const tween = { type: "tween", arguments: { durationMillis: 250, delayMillis: 50, easing: "LinearEasing" } };
  const repeat = (repeatMode) => timingOf("Compose", { type: "repeatable", arguments: { iterations: 2, animation: tween, repeatMode } });
  assert.equal(repeat("RepeatMode.Restart").timing.easing.start, 1 / 6);
  assert.throws(() => repeat("RepeatMode.Reverse"), MotionGap);
});

test("malformed path data and unpaired surrogates are motion gaps", () => {
  const path = (pathData) => curveOf("Android", { type: "pathInterpolator", arguments: { pathData } });
  assert.throws(() => path("📘"), MotionGap);
  assert.throws(() => path("M0 0L1 1M0 0"), /one contour/);
  assert.throws(() => curveOf("Compose", "\ud800"), MotionGap);
  assert.deepEqual(path("M0 0L1 1"), { kind: "points", points: [{ input: 0, output: 0 }, { input: 1, output: 1 }] });
});

test("unset arguments do not restore defaults, even in nested curves", () => {
  const elastic = (period) => ({ type: "ElasticOutCurve", arguments: { period } });
  assert.equal(curveOf("Flutter", "ElasticOutCurve").period, 0.4);
  for (const value of [undefined, () => {}, 1n, NaN]) {
    const nested = { type: "FlippedCurve", arguments: { curve: elastic(value) } };
    assert.throws(() => curveOf("Flutter", nested), /A motion value is not known: period/);
    assert.throws(() => milliseconds("Flutter", { type: "Duration", arguments: { seconds: value } }, "ms"), /The duration is not known: seconds/);
  }
  const cycle = elastic(1);
  cycle.arguments.period = cycle;
  assert.throws(() => curveOf("Flutter", cycle), MotionGap);
});

test("an invalid easing mode retains the source spelling in the diagnostic", () => {
  for (const [mode, label] of [[0, "0"], [true, "true"], [null, "null"], [{}, "[object Object]"], [undefined, "undefined"]]) {
    const spec = { type: "PowerEase", arguments: { EasingMode: mode } };
    assert.throws(() => curveOf("WinUI", spec), { message: "The easing mode is not known: " + label });
  }
});
