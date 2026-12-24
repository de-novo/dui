// The values of Flutter's animation objects at the moment on show.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";
import { convertCase } from "../../scripts/platforms/surroundings-proofs.mjs";
import { changeRules } from "./content-rules.mjs";
import { isAnimation, stoppedValue } from "./stopped-animations.mjs";

const rules = changeRules("flutter").animations;
const made = (type, args) => ({ type: `animation.${type}`, arguments: args });
const at = (value) => made("AlwaysStoppedAnimation", { value });
const valueOf = (value) => stoppedValue(rules, value);

test("an animation is the value that it has at the moment on show", () => {
  for (const name of ["Animation", "AnimationController", "AlwaysStoppedAnimation", "ProxyAnimation", "CurvedAnimation"]) assert.equal(valueOf(made(name, { value: 0.4 })), 0.4);
  assert.deepEqual(["animation.kAlwaysCompleteAnimation", "kAlwaysDismissedAnimation"].map(valueOf), [1, 0]);
  assert.equal(valueOf(made("ReverseAnimation", { parent: at(0.3) })), 0.7);
  assert.equal(valueOf(made("ProxyAnimation", { parent: at(0.3) })), 0.3);
});

test("an animation of two others takes what its class says", () => {
  const [first, next] = [at(0.2), at(0.6)];
  assert.equal(valueOf(made("AnimationMean", { left: first, right: next })), 0.4);
  assert.equal(valueOf(made("AnimationMax", { first, next })), 0.6);
  assert.equal(valueOf(made("AnimationMin", { first, next })), 0.2);
  assert.equal(valueOf(made("TrainHoppingAnimation", { currentTrain: first, nextTrain: next })), 0.2);
  assert.equal(valueOf(made("TrainHoppingAnimation", { currentTrain: next })), 0.6);
});

test("a curve bends the value of its parent, and another one on the way back", () => {
  const bent = (share, more) => valueOf(made("CurvedAnimation", { parent: at(share), curve: "Curves.easeIn", ...more }));
  assert.ok(Math.abs(bent(0.5) - 0.315357) < 1e-5);
  assert.deepEqual([0, 1].map((share) => bent(share)), [0, 1]);
  assert.equal(bent(0.5, { reverseCurve: "Curves.linear" }), bent(0.5));
  assert.equal(bent(0.5, { reverseCurve: "Curves.linear", status: "AnimationStatus.reverse" }), 0.5);
  assert.equal(valueOf(made("CurvedAnimation", { parent: at(0.75), curve: made("Interval", { begin: 0.5, end: 1 }) })), 0.5);
  assert.throws(() => bent(0.5, { curve: "Curves.none" }), /curve/i);
});

test("a tween with an animation lies between its ends, and one alone is no value", () => {
  const tween = { begin: 10, end: 20 };
  assert.equal(valueOf(made("Tween", { ...tween, parent: at(0.25) })), 12.5);
  assert.equal(isAnimation(rules, made("Tween", tween)), false);
});

test("a widget and a style read the value, and say so when it is not known", () => {
  const icon = (progress) => convertWidget("flutter", { type: "material.AnimatedIcon", arguments: { icon: "AnimatedIcons.menu_close", progress } });
  assert.deepEqual(icon(at(1)), icon(1));
  assert.equal(icon(at(1)).open, undefined);
  assert.ok(icon(made("AnimationController", {})).open);
  const [faded, open] = [{ parent: { api: "animation.AnimationController", args: { value: 0.4 } } }, { parent: { api: "animation.AnimationController", args: {} } }].map((args) => convertCase({ platform: "Flutter", facts: [["widgets.FadeTransition.opacity", { api: "animation.ReverseAnimation", args }]], around: [] })[0]);
  assert.equal(Object.fromEntries(faded.style).opacity.value, 0.6);
  assert.match(open.open[0], /AnimationController has at the moment on show/);
});
