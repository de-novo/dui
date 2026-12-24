// What the framework's own classes did on the Android host (android-motion.mjs). These are the
// facts that its reference does not state, or that differ from the constants it publishes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { progressAt } from "./play-motion.mjs";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const halfCosine = (share) => (1 - Math.cos(Math.PI * share)) / 2;
const decelerate = (share) => 1 - (1 - share) ** 2;
const share = (time, start, length) => Math.min(Math.max((time - start) / length, 0), 1);

/** Every frame of a column is `expected(time)`, to within `tolerance`. */
function follows(name, column, expected, tolerance, rows = () => true) {
  const { columns, frames } = takes[name];
  const at = columns.indexOf(column);
  assert.ok(at > 0, `${name} has ${column}`);
  for (const frame of frames.filter(rows)) assert.ok(Math.abs(frame[at] - expected(frame[0])) <= tolerance, `${name} ${column} at ${frame[0]}: ${frame[at]}, not ${expected(frame[0])}`);
}

test("the clock of the host keeps the wait of an animator", () => {
  follows("animator-startDelay", "translateX", (time) => halfCosine(share(time, 320, 300)), 0.001);
});

test("animateLayoutChanges fades and moves at once, without the waits its class has", () => {
  // The view fades from the first frame on, not after 300 ms, and the next one moves meanwhile.
  follows("animateLayoutChanges-enter", "alpha", (time) => halfCosine(share(time, 20, 300)), 0.001);
  follows("animateLayoutChanges-exit", "alpha", (time) => 1 - halfCosine(share(time, 20, 300)), 0.001, ([time]) => time < 320);
  follows("animateLayoutChanges-enter", "nextTop", (time) => 20 * decelerate(share(time, 43, 300)), 0.5);
  follows("animateLayoutChanges-exit", "nextTop", (time) => 20 - 20 * decelerate(share(time, 43, 300)), 0.5);
});

test("the bar of a scroller stays longer when the scroll has to show it first", () => {
  const fade = (wait) => (time) => 1 - share(time, wait, 250);
  const shown = (frame) => frame[1] > 0 && frame[0] > 0;
  follows("scrollbar", "alpha", fade(750), 0.005, shown);
  // The Material themes wait for 400 ms, the older ones for 300.
  follows("scrollbar-again", "alpha", fade(400), 0.005, shown);
});

test("ChangeBounds moves only its targets, and their content is laid out once", () => {
  const { frames } = takes["changeBounds-target"];
  // The view grows from 20 to 60; the one under it is at its last place from the first frame on.
  assert.deepEqual(frames.slice(1).map((frame) => frame[6]).every((top) => top === 60), true);
  follows("changeBounds", "nextTop", (time) => 20 + 40 * halfCosine(share(time, 40, 300)), 0.5);
  for (const name of ["changeBounds-text", "changeBounds-text-resizeClip"]) {
    const { columns, frames: rows } = takes[name];
    const [lines, width, scale] = ["lines", "textWidth", "scale"].map((column) => columns.indexOf(column));
    assert.ok(rows.slice(1).every((row) => row[lines] === 3 && row[width] === 40 && row[scale] === 1), name);
  }
  // With `resizeClip` the view keeps the larger size and is cut.
  follows("changeBounds-text-resizeClip", "width", () => 100, 0, ([time]) => time > 0 && time < 340);
  follows("changeBounds-text-resizeClip", "clip", (time) => 100 - 60 * halfCosine(share(time, 40, 300)), 0.6, ([time]) => time > 0 && time < 340);
});

test("an endless progress bar runs its level at one speed", () => {
  const wave = (behavior, length) => (time) => {
    const round = time / length;
    const part = round % 1;
    return behavior === "cycle" && Math.floor(round) % 2 ? 1 - part : part;
  };
  for (const name of ["indeterminate-repeat", "indeterminate-cycle-1000"]) {
    const { given } = takes[name];
    const expected = wave(given.indeterminateBehavior, given.indeterminateDuration);
    // The level shown is one frame of a hundredth of a second behind at most, once per round.
    const turn = (time) => (time / given.indeterminateDuration) % 1;
    follows(name, "level", expected, 0.03, ([time]) => time > 0 && turn(time) > 0.04 && turn(time) < 0.96);
  }
});

test("a marquee rests after a run, not before it", () => {
  const { given, frames } = takes["marquee-1"];
  const way = given.content + given.container / 3;
  const run = (way / 30) * 1000;
  follows("marquee-1", "scroll", (time) => Math.min(Math.max(time - 10, 0) * 0.03, way), 0.4, (frame) => frame[3] === 1);
  const last = frames.filter((frame) => frame[3] === 1).at(-1)[0];
  assert.ok(Math.abs(last - (run + 1200)) <= 200, `${last}, not ${run + 1200}`);
});

test("the pictures show the stretch and the glow of a pulled edge", () => {
  const strength = (distance) => 0.016 * (distance + 1 - Math.exp((-distance * Math.E) / 0.33));
  for (const pulled of ["0.1", "0.5", "1.0"]) {
    const { frames, given: { container: [, height] } } = takes[`stretch-picture-${pulled}`];
    const s = strength(Number(pulled));
    for (const [content, shown] of frames) {
      const rest = 1 - shown / height;
      const from = height * (1 / (1 + s) - rest / (1 + s * (0.3 + 0.7 * rest)));
      assert.ok(Math.abs(from - content) < 0.3, `${pulled}: ${shown} shows ${from}, not ${content}`);
    }
  }
  for (const pulled of ["0.1", "0.5"]) {
    const { frames, given: { container: [width], scale, alpha, light } } = takes[`glow-picture-${pulled}`];
    const radius = 1.2 * width;
    for (const [across, depth] of frames) {
      const slice = (Math.sqrt(radius ** 2 - (across - width / 2) ** 2) - (Math.sqrt(3) / 2) * radius) * scale;
      assert.ok(Math.abs(slice - depth) < 0.3, `${pulled}: ${depth} deep at ${across}, not ${slice}`);
    }
    assert.ok(Math.abs(light - alpha) < 0.003);
  }
});

test("only the item of a spinner is narrowed, by its own width in pixels", () => {
  for (const [text, , scale] of takes["narrowed-spinner"].frames) {
    const box = Math.ceil(text);
    const over = (text + 1 - box) / box;
    const expected = over > 0 && over <= 0.07 ? 1 - over - 0.005 : 1;
    assert.ok(Math.abs(scale - expected) <= 0.001, `${text}: ${scale}, not ${expected}`);
  }
  assert.ok(takes["narrowed-view"].frames.every(([, , scale]) => scale === 1));
});

test("what the converter writes runs like the framework", () => {
  const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
  const converted = (type, more) => {
    const fact = { from, platform: "Android", motion: "widget", type, ...more };
    const { animations, unresolved } = convertMotion([fact], { target: "card" });
    assert.deepEqual(unresolved, []);
    return animations;
  };
  // The host starts a fade with its first frame, and a move with the frame after that.
  const [enter, exit, move] = converted("animateLayoutChanges");
  const ran = (animation, start) => (time) => progressAt(animation, time - start);
  follows("animateLayoutChanges-enter", "alpha", ran(enter, 20), 0.001);
  follows("animateLayoutChanges-exit", "alpha", (time) => 1 - ran(exit, 20)(time), 0.001, ([time]) => time < 320);
  follows("animateLayoutChanges-enter", "nextTop", (time) => 20 * ran(move, 43)(time), 0.5);
  follows("animateLayoutChanges-exit", "nextTop", (time) => 20 - 20 * ran(move, 43)(time), 0.5);

  for (const [take, isShown] of [["scrollbar", undefined], ["scrollbar-again", true]]) {
    const [bar] = converted("scrollbars", { arguments: { scrollbarThumbVertical: "#123456" }, isShown });
    follows(take, "alpha", (time) => 1 - progressAt(bar, time), 0.005, ([time, state]) => state > 0 && time > 0);
  }

  for (const name of ["indeterminate-repeat", "indeterminate-cycle-1000"]) {
    const { given } = takes[name];
    const picture = { type: "clip", arguments: { gravity: "left", clipOrientation: "horizontal" } };
    const [bar] = converted("indeterminate", { arguments: given, picture });
    const { durationMs, iterations, direction } = bar.timing;
    assert.equal(iterations, "infinite");
    const level = (time) => {
      const share = progressAt(bar, time % durationMs);
      return direction === "alternate" && Math.floor(time / durationMs) % 2 ? 1 - share : share;
    };
    follows(name, "level", level, 0.03, ([time]) => time > 0 && (time / durationMs) % 1 > 0.04 && (time / durationMs) % 1 < 0.96);
  }
});
