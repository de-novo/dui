import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { nativeMotion } from "../../adapters/native-map/motion-facts.mjs";
import { fit } from "./gtk-motion.mjs";

const facts = JSON.parse(readFileSync(new URL("../../rules/controls/measured/gtk-motion.v1.json", import.meta.url), "utf8"));
const EASINGS = { linear: undefined, "ease-out-3": { kind: "flipped", easing: { kind: "power", exponent: 3 } } };

function animationsOf(type, given, backwards = false) {
  const { animations, unresolved } = nativeMotion([{ platform: "GTK", motion: "widget", type, arguments: given, backwards, from: { location: null } }], { target: "card" });
  assert.deepEqual(unresolved, []);
  return animations;
}
const reasonOf = (type, given) => nativeMotion([{ platform: "GTK", motion: "widget", type, arguments: given, from: { location: null } }], { target: "card" }).unresolved[0]?.reason;
const track = (animation, property) => animation?.tracks?.find((one) => one.property === property);

test("a series of samples names the easing it follows", () => {
  const samples = (curve) => Array.from({ length: 40 }, (_, at) => ({ at: 5 + at * 10, value: 100 * curve(Math.min(at / 30, 1)) }));
  const found = (curve) => fit([samples(curve)], [200, 300]);
  assert.deepEqual(found((at) => at), { easing: "linear", duration: 300, off: 0 });
  assert.deepEqual(found((at) => 1 - (1 - at) ** 3), { easing: "ease-out-3", duration: 300, off: 0 });
});

test("a revealer resizes and fades as GTK was seen to", () => {
  for (const [name, moves] of Object.entries(facts.revealer)) {
    const [, type, way] = name.match(/^(.*)-(show|hide)$/);
    const phase = way === "show" ? "enter" : "exit";
    const found = animationsOf("GtkRevealer", { "transition-type": type, "transition-duration": 400 }).filter(({ trigger }) => trigger.phase === phase);
    const [sized, faded] = [found.find(({ geometry }) => geometry), found.find((one) => track(one, "opacity"))];
    assert.deepEqual([Boolean(sized), Boolean(faded)], [Boolean(moves.width ?? moves.height), Boolean(moves.opacity)], name);
    for (const { timing } of found) assert.deepEqual([timing.durationMs, timing.easing], [400, EASINGS[(moves.width ?? moves.height ?? moves.opacity).easing]], name);
    if (!sized) continue;
    const end = sized.geometry[way === "show" ? "from" : "to"];
    assert.deepEqual(end, { width: moves.width ? 0 : 1, height: moves.height ? 0 : 1 }, name);
    const held = (move) => (move ? { start: 0, end: 1 }[move.held] : 0.5);
    assert.deepEqual(sized.geometry.anchor, { x: held(moves.width), y: held(moves.height) }, name);
  }
});

/** Which way a page goes from its place, or comes to it, on both axes. */
function seenWay(moves, page, end) {
  return ["x", "y"].map((axis) => Math.sign(moves[`${page} ${axis}`]?.[end] ?? 0));
}
function convertedWay(animation) {
  const value = track(animation, "transform")?.keyframes.find((frame) => frame.value)?.value;
  const { x, y } = value?.operations[0].translate ?? { x: { value: 0 }, y: { value: 0 } };
  return [Math.sign(x.value), Math.sign(y.value)];
}

test("the pages of a stack move as GTK was seen to move them", () => {
  for (const [name, moves] of Object.entries(facts.stack)) {
    const [, type, way] = name.match(/^(.*)-(forward|back|size)$/);
    if (way === "size") continue;
    const found = animationsOf("GtkStack", { "transition-type": type }, way === "back");
    const [enter, exit] = ["enter", "exit"].map((phase) => found.find(({ trigger }) => trigger.phase === phase));
    const [shown, left] = way === "back" ? ["first", "second"] : ["second", "first"];
    assert.deepEqual(convertedWay(enter), seenWay(moves, shown, "from"), name);
    assert.deepEqual(convertedWay(exit), seenWay(moves, left, "to"), name);
    assert.deepEqual([track(enter, "opacity"), track(exit, "opacity")].every(Boolean), Boolean(moves.page), name);
    for (const { timing } of found) assert.deepEqual([timing.durationMs, timing.easing], [facts.defaults.stack, EASINGS[Object.values(moves)[0].easing]], name);
  }
});

test("a page that covers or uncovers another one lies above it", () => {
  const [over, under] = [animationsOf("GtkStack", { "transition-type": "over-up" }), animationsOf("GtkStack", { "transition-type": "GTK_STACK_TRANSITION_TYPE_UNDER_UP" })];
  assert.deepEqual(over.map((one) => [one.trigger.phase, Boolean(track(one, "zIndex"))]), [["enter", true], ["exit", false]]);
  // The page below stays until the one above has come.
  assert.deepEqual(track(over[1], "opacity").keyframes.map(({ value }) => value.value), [1, 1]);
  assert.deepEqual(under.map((one) => [one.trigger.phase, Boolean(track(one, "zIndex"))]), [["exit", true]]);
});

test("a stack takes the size of its new page slowly only where GTK does", () => {
  const sized = (given) => animationsOf("GtkStack", { "transition-duration": 1000, ...given }).filter(({ trigger }) => trigger.kind === "change").length;
  assert.equal(sized({ "transition-type": "crossfade" }), 0);
  for (const type of ["none", "crossfade", "slide_left"]) assert.equal(sized({ "transition-type": type, "interpolate-size": true }), facts.stack[`${type}-size`].width ? 1 : 0, type);
});

test("a turn in depth and an unknown name are named", () => {
  assert.match(reasonOf("GtkRevealer", { "transition-type": "swing-down" }), /perspective/);
  assert.match(reasonOf("GtkStack", { "transition-type": "rotate-left" }), /perspective/);
  assert.match(reasonOf("GtkStack", { "transition-type": "wobble" }), /not known: wobble/);
});
