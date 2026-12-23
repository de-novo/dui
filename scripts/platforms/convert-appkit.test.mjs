// AppKit's own transitions, rows, pages, symbols and pictures against what the AppKit motion host
// saw of them: scripts/platforms/appkit-motion.mjs records fixtures/native-motion/appkit-motion.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between, progressAt, shownAt } from "./play-motion.mjs";
import { symbolDifferences } from "./symbol-looks.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const recorded = read("fixtures/native-motion/appkit-motion.json");
const { gaps } = read("rules/input/motion.v1.json");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };

function converted({ name, phase, facts }, platform = "macOS", target = "card") {
  const { animations, unresolved } = convertMotion(facts.map((fact) => ({ from, ...fact, platform })), { target });
  assert.deepEqual(unresolved, [], name);
  return phase && target === "card" ? animations.filter(({ trigger }) => trigger?.phase === phase) : animations;
}

const ALIKE = { layers: "uikit-layers", tracks: "swiftui-tracks", contents: "swiftui-contents", customs: "swiftui-customs", glass: "swiftui-glass", texts: "swiftui-texts", scrolls: "swiftui-scrolls" };

test("what the Mac shows as UIKit does converts alike", () => {
  for (const [group, file] of Object.entries(ALIKE)) {
    const { rows } = read(`fixtures/native-motion/${file}.json`);
    assert.equal(recorded.same[group], rows.length, group);
    // convert-glass.test.mjs and convert-glyphs.test.mjs make the facts of the rows that have none.
    for (const row of rows.filter(({ facts }) => facts)) assert.deepEqual(converted(row), converted(row, "iOS"), row.name);
  }
});

const REST = { opacity: 1, brightness: 1, cut: 0 };
/** How far each value may be off. A picture finds a corner to a part of a point. */
const NEAR = { corners: 0.1, opacity: 0.012, brightness: 0.001, cut: 0.1 };
/** A timer of AppKit begins up to 10 ms before the clock of the layers and is up to three
 * pictures behind, and it moves views by whole and half points. */
const [EARLY, LATE] = [10, 50];

function off(animations, time, seen, size, near) {
  const shown = shownAt(animations, time, size);
  const away = (name) => (name === "corners" ? Math.max(...seen.corners.flat().map((value, index) => Math.abs(value - shown.corners.flat()[index]))) : Math.abs(shown[name] - (Array.isArray(seen[name]) ? seen[name][0] : (seen[name] ?? REST[name]))));
  const names = Object.keys(near).filter((name) => name !== "corners" || seen.corners);
  return names.filter((name) => away(name) > near[name]).map((name) => `${name} at ${time}: ${JSON.stringify(shown[name])}, not ${JSON.stringify(seen[name])}`);
}

test("contents of a layer and views of AppKit look as it shows them", () => {
  for (const row of [...recorded.transitions, ...recorded.views.filter(({ facts }) => facts[0].motion === "transition")]) {
    const animations = converted(row);
    for (const [time, seen] of row.at) {
      const near = { ...NEAR, corners: row.tolerance ?? NEAR.corners };
      const times = row.timer ? Array.from({ length: EARLY + LATE + 1 }, (_, late) => time + EARLY - late) : [time];
      const found = times.map((at) => off(animations, Math.max(at, 0), seen, row.facts[0].size, row.timer ? { ...near, corners: 2, opacity: 0.03 } : near));
      assert.deepEqual(found.sort((one, other) => one.length - other.length)[0], [], row.name);
      if (seen.zPosition === undefined) continue;
      const [x, y, sigma, opacity] = seen.shadow ?? [];
      const shadow = seen.shadow && `${x}px ${-y || 0}px ${sigma * 2}px 0px #000000${Math.round(opacity * 255).toString(16)}`;
      assert.equal(shownAt(animations, time, row.facts[0].size).shadow, shadow, row.name);
      assert.ok(animations.some(({ tracks }) => tracks.some(({ property }) => property === "zIndex")), row.name);
    }
  }
});

test("a selection that floats goes to the chosen item", () => {
  const [row] = recorded.views.filter(({ facts }) => facts[0].motion === "change");
  const [animation] = converted(row);
  assert.deepEqual(animation.geometry, { changes: "position" });
  for (const [time, { corners }] of row.at) {
    const { width, height } = row.facts[0].size;
    const left = 1 - progressAt(animation, time);
    const place = [row.from[0] * left - width / 2, row.from[1] * left - height / 2];
    place.forEach((value, axis) => assert.ok(Math.abs(corners[0][axis] - value) < 0.1, `${time}: ${corners[0]}, not ${place}`));
  }
});

/** AppKit puts the symbol on its own grid. */
const NEAR_SYMBOL = { scale: 0.016, opacity: 0.12, degrees: 0.8, x: 0.07, y: 0.07 };

test("symbols look as AppKit shows them", () => {
  for (const row of recorded.symbols.filter(({ stays }) => !stays)) {
    // An image view of AppKit puts the old symbol where the new one begins, which is a speck here.
    const names = row.only ?? Object.keys(NEAR_SYMBOL);
    const { layers, runs } = row.facts[0];
    const near = layers || runs ? undefined : Object.fromEntries(names.map((name) => [name, NEAR_SYMBOL[name]]));
    assert.deepEqual(symbolDifferences(row, converted(row, "macOS", "symbol"), { first: -2, last: 1, near, behind: 1 }), [], row.name);
  }
});

test("NSImageView leaves a symbol scaled when the effect is removed", () => {
  const [row] = recorded.symbols.filter(({ stays }) => stays);
  assert.deepEqual(converted(row, "macOS", "symbol"), []);
  for (const [frame, [{ scale }]] of row.at) assert.ok(Math.abs(scale - row.stays) < 0.005, `${frame}: ${scale}`);
});

test("a scroller flashes for a second and a quarter", () => {
  const [row] = recorded.clocks;
  const [{ timing, tracks }] = converted(row);
  const alpha = ({ value }) => Number.parseInt(value.thumb.slice(7).padEnd(2, "f"), 16) / 255;
  const shown = (time) => {
    const [one, other, share] = between(tracks[0], timing, Math.min(time, timing.durationMs));
    return alpha(one) + (alpha(other) - alpha(one)) * share;
  };
  const farthest = (late) => Math.max(...row.at.map(([time, { opacity }]) => Math.abs(shown(time + late) - opacity)));
  const lates = Array.from({ length: 50 }, (_, late) => late);
  assert.ok(Math.min(...lates.map(farthest)) < 0.06, `${Math.min(...lates.map(farthest))}`);
});

test("an animated image shows each picture for its time", () => {
  for (const row of recorded.clocks.slice(1)) {
    const [{ timing, tracks }] = converted(row);
    const offsets = tracks[0].keyframes.map(({ offset }) => offset * timing.durationMs);
    const { loopCount } = row.facts[0].spec.arguments;
    assert.equal(timing.iterations, loopCount || "infinite");
    for (const [index, shown] of row.at.filter(([index]) => typeof index === "number" && index < offsets.length - 1)) {
      const late = shown - (offsets[index + 1] - offsets[index]);
      assert.ok(late > -3 && late < 15, `${row.name}, picture ${index}: ${shown} ms`);
    }
  }
});

/** A picture of the window server, in ms. */
const PICTURE = 1000 / 120;
/** The server widens the frame of a window to whole points on each side. */
const NEAR_FRAME = 2;

/** When a value that goes from 0 towards 1 first gets to `goal`. */
function reached(value, goal) {
  let late = 0;
  while (value(late) < goal) late += 1;
  let early = Math.max(late - 1, 0);
  for (let turn = 0; turn < 30; turn += 1) {
    const middle = (early + late) / 2;
    [early, late] = value(middle) < goal ? [middle, late] : [early, middle];
  }
  return late;
}

test("a popover grows from its arrow and goes back as the window server draws it", () => {
  for (const row of recorded.popovers) {
    const [width, height] = row.frame;
    const cornersAt = (x, y, w, h) => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].map(([left, top]) => [left - width / 2, top - height / 2]);
    for (const [phase, all] of Object.entries(row.at)) {
      const animations = converted({ ...row, phase });
      const look = (time) => shownAt(animations, time, { width, height });
      const share = (opacity) => (phase === "enter" ? opacity : 1 - opacity);
      // Near its end a value stays for many pictures, or comes by twice.
      const seen = all.filter(([, opacity]) => share(opacity) > 0 && share(opacity) < 0.985);
      const times = seen.map(([, opacity]) => reached((time) => share(look(time).opacity), share(opacity)));
      seen.forEach(([, , ...frame], index) => {
        const { corners } = look(times[index]);
        const far = Math.max(...cornersAt(...frame).flat().map((value, axis) => Math.abs(value - corners.flat()[axis])));
        assert.ok(far <= NEAR_FRAME, `${row.name}, ${phase} at ${times[index]}: ${far}`);
      });
      // The clock of the host says when it asked, not when the server drew. The values tell that:
      // they lie whole pictures apart. At most one was drawn between two pictures.
      const apart = times.map((time) => (time - times[0]) / PICTURE).filter((count) => Math.abs(count - Math.round(count)) > 0.02);
      assert.ok(seen.length > 15 && apart.length <= 1, `${row.name}, ${phase}: ${apart} of ${seen.length}`);
      if (phase === "exit") continue;
      const wide = Array.from({ length: 60 }, (_, count) => look(count * PICTURE).corners).map(([left, right]) => right[0] - left[0]);
      const past = Math.max(...wide) - Math.max(...all.map(([, , , , seenWidth]) => seenWidth));
      assert.ok(Math.abs(past) <= NEAR_FRAME, `${row.name}: ${past}`);
    }
  }
});

test("a popover without the side of its arrow is asked for it", () => {
  const { unresolved } = convertMotion([{ from, platform: "macOS", motion: "widget", type: "NSPopover.animates", arguments: {} }], { target: "card" });
  assert.match(unresolved[0].reason, /anchor/);
});

test("AppKit's own facts are asked for", () => {
  const reason = (fact) => convertMotion([{ from, platform: "macOS", motion: "transition", ...fact }], { target: "card" }).unresolved[0].reason;
  const push = { type: "CATransition.push", arguments: { subtype: "fromTop" } };
  assert.equal(reason({ transition: push, spec: { type: "CAMediaTiming" } }), gaps.flippedSide);
  assert.match(reason({ transition: "NSPageController.TransitionStyle.stackBook" }), /colorScheme/);
});
