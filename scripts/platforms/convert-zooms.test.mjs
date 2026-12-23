// Screens that grow out of an element, against the frames that UIKit and SwiftUI show:
// scripts/platforms/uikit-motion.mjs records them in fixtures/native-motion/uikit-zooms.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows } = read("fixtures/native-motion/uikit-zooms.json");
const from = {
  syntax: "call",
  text: "sample",
  location: { file: "a", line: 1, column: 1, start: 0, end: 6 },
};
const convert = (facts) =>
  convertMotion(
    facts.map((fact) => ({ from, ...fact })),
    { target: "card" },
  );
const zoom = (facts, name = "a screen from a wide element, comes") =>
  convert([{ platform: "iOS", ...rows.find((row) => row.name === name).facts[0], ...facts }]);
const FRAME = 1000 / 60;
/** In points, and as a share of an opacity. */
const [NEAR, TONE] = [0.25, 0.006];

/** What the tracks of one node have at a time. */
function values(animations, target, time) {
  const tracks = animations
    .filter((animation) => animation.target === target)
    .flatMap(({ timing, tracks: all }) =>
      all.map((track) => [track.property, between(track, timing, time)]),
    );
  return Object.fromEntries(tracks);
}

const mix = (one, other, share) => one + (other - one) * share;
const numeric = ([one, other, share], read) => mix(read(one.value), read(other.value), share);

/** Where the content of a node is and where it is cut, as UIKit counts them. */
function contentAt(animations, target, time, { width, height }) {
  const { transform, clipShape, opacity } = values(animations, target, time);
  const scale = numeric(transform, ({ operations }) => operations[0].scale.x);
  const [x, y] = ["x", "y"].map((axis) =>
    numeric(transform, ({ operations }) => operations[1].translate[axis].value),
  );
  const corner = [x + (width * (1 - scale)) / 2, y + (height * (1 - scale)) / 2];
  const cut = (read) => numeric(clipShape, ({ clips }) => read(clips[0].shape.xywh)) * scale;
  const box = [
    corner[0] + cut((rect) => rect.x.value),
    corner[1] + cut((rect) => rect.y.value),
    cut((rect) => rect.width.value),
    cut((rect) => rect.height.value),
    cut((rect) => rect.round?.topLeft.x.value ?? 0),
  ];
  return {
    content: [...corner, width * scale],
    box,
    opacity: opacity ? numeric(opacity, ({ value }) => value) : 1,
  };
}

const channels = ({ value }) =>
  [1, 3, 5, 7].map(
    (at) =>
      parseInt(
        value
          .slice(1)
          .padEnd(8, "f")
          .slice(at - 1, at + 1),
        16,
      ) / 255,
  );

function groundAt(animations, id, time) {
  const { background, ...sides } = values(animations, `card/${id}`, time);
  const color = [0, 1, 2, 3].map((index) => numeric(background, (value) => channels(value)[index]));
  return {
    color,
    box:
      sides.left &&
      ["left", "top", "width", "height", "borderRadius"].map((side) =>
        numeric(sides[side], ({ value }) => value),
      ),
  };
}

const off = (one, other) => Math.max(...one.map((value, index) => Math.abs(value - other[index])));

/** What misses UIKit's frame at a time, for each part of the picture. */
function missed(animations, phase, { size, source }, frame, time) {
  const screen = contentAt(animations, "card", time, size);
  const element = contentAt(
    animations,
    `card/zoom-element-${phase === "enter" ? "before" : "after"}`,
    time,
    source,
  );
  const [under, over] = phase === "enter" ? [element, screen] : [screen, element];
  const [ground, shade] = ["zoom-ground", "zoom-shade"].map((id) => groundAt(animations, id, time));
  const places = [under.box, over.box, ground.box].map((box) => off(box, frame.box));
  const contents = [off(under.content, frame.under), off(over.content, frame.over)];
  const tones = [
    Math.abs(under.opacity - frame.under[3]),
    Math.abs(over.opacity - frame.over[3]),
    off(ground.color, frame.ground),
  ];
  // UIKit ends the fade of the shade when 1/255 is left.
  return {
    places: Math.max(...places, ...contents),
    tones: Math.max(...tones, off(shade.color.slice(3), frame.shade.slice(3)) - 0.006),
  };
}

/** What the effect over the screen below has at a time: its blur, its saturation and its color. */
function effectAt(animations, time) {
  const { backdropBlur, background } = values(animations, "card/zoom-effect", time);
  const [blur, saturation] = [
    ({ operations }) => operations[0].radius.value,
    ({ operations }) => operations[1].amount,
  ].map((read) => numeric(backdropBlur, read));
  return { blur, saturation, alpha: numeric(background, (value) => channels(value)[3]) };
}

test("the effect over the screen below goes as far as the box", () => {
  const most = { light: [30, 1.8, 0x4d / 255], dark: [20, 1.8, 0xba / 255] };
  for (const { name, platform, phase, facts, at } of rows.filter(({ byPlace }) => byPlace)) {
    const { animations } = convert(facts.map((fact) => ({ platform, ...fact })));
    const ofPhase = animations.filter(({ trigger }) => trigger.phase === phase);
    const [, , color] =
      most[facts[0].transition.arguments.dimmingVisualEffect.arguments.style.split(".").at(-1)];
    const times = Array.from({ length: 6000 }, (_, index) => index / 10);
    const boxes = times.map((time) => groundAt(ofPhase, "zoom-ground", time).box);
    // These frames are found by where the box is, and not by their time.
    for (const [, { box, effect }] of at) {
      const misses = boxes.map((one) => off(one, box));
      const { blur, saturation, alpha } = effectAt(
        ofPhase,
        times[misses.indexOf(Math.min(...misses))],
      );
      assert.ok(
        off(
          [blur / 30, saturation - 1, alpha],
          [effect[0] / 30, effect[1] - 1, effect[2] * color],
        ) < TONE,
        `${name}: ${[blur, saturation, alpha / color]}, not ${effect}`,
      );
    }
  }
});

test("the screens and elements are where the platform shows them", () => {
  for (const { name, platform, phase, facts, at } of rows.filter(({ byPlace }) => !byPlace)) {
    const { animations, unresolved } = convert(facts.map((fact) => ({ platform, ...fact })));
    assert.deepEqual(unresolved, [], name);
    const ofPhase = animations.filter(({ trigger }) => trigger.phase === phase);
    // The first frame is a part of a frame after the start; which one, the place itself says.
    const starts = Array.from({ length: 1000 }, (_, index) => (index / 500) * FRAME);
    const misses = starts.map((start) => missed(ofPhase, phase, facts[0], at[0][1], start).places);
    const start = starts[misses.indexOf(Math.min(...misses))];
    for (const [time, frame] of at.slice(1)) {
      const { places, tones } = missed(ofPhase, phase, facts[0], frame, start + time);
      assert.ok(places < NEAR, `${name} at ${time}: ${places} points away`);
      assert.ok(tones < TONE, `${name} at ${time}: a tone ${tones} away`);
    }
  }
});

test("the nodes that UIKit adds lie around the screen and copy the element", () => {
  const { parts } = zoom({});
  assert.deepEqual(
    parts.map(({ id, place, copyOf }) => [id, place, copyOf]),
    [
      ["card/zoom-shade", "before", undefined],
      ["card/zoom-ground", "before", undefined],
      ["card/zoom-element-before", "before", "element"],
      ["card/zoom-element-after", "after", "element"],
    ],
  );
});

test("the element itself is hidden while its copy moves", () => {
  const [{ tracks }] = zoom({
    transition: { type: "UIViewController.Transition.zoom.source" },
  }).animations;
  assert.deepEqual(
    [tracks[0].property, ...tracks[0].keyframes.map(({ value }) => value.value)],
    ["opacity", 0, 0],
  );
});

test("a zoom without its element or its size, or with an effect over the screen below, is a gap", () => {
  const reason = (facts) => zoom(facts).unresolved[0].reason;
  assert.equal(
    reason({ source: undefined }),
    "The element that the screen grows from is not known",
  );
  assert.equal(reason({ size: undefined }), "The size of the element is not known");
  const over = (style) => ({
    type: "UIViewController.Transition.zoom",
    arguments: { dimmingVisualEffect: { type: "UIBlurEffect", arguments: { style } } },
  });
  assert.ok(
    reason({ transition: over("UIBlurEffect.Style.systemMaterial") }).startsWith(
      gaps.dimmingMaterial,
    ),
  );
  assert.match(reason({ transition: over("UIBlurEffect.Style.regular") }), /colorScheme/);
});
