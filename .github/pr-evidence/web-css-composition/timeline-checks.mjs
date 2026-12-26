// The CSS name, actual timeline and animation effect are three distinct facts.
import assert from "node:assert/strict";

export const controls = [
  "no-animation",
  "reset",
  "midpoint",
  "delay-none",
  "delay-backwards",
  "delay-both",
  "reverse",
];
const bound = ["present", "wrong", "no-range"];
const clock = ["reset", "midpoint"];

function close(actual, expected) {
  assert.ok(
    Number.isFinite(actual) && Math.abs(actual - expected) < 1e-6,
    `expected ${expected}, got ${actual}`,
  );
}

function geometry(actual) {
  assert.deepEqual([actual.height, actual.content], [100, 300]);
  assert.deepEqual(
    actual.samples.map((s) => s.offset),
    [0, 50, 100, 150, 200],
  );
}

function unbound(s) {
  assert.equal(s.name, "--Read");
  for (const key of ["driver", "current", "source", "subject", "axis"])
    assert.equal(s[key], null, key);
}

function open(row, reason) {
  assert.deepEqual(row.animations, []);
  assert.match(row.notes, /Open/);
  assert.match(row.notes, reason);
}

// The first frame comes from the typed keyframes of the same CSS effect,
// independently checked by the paused document timeline below.
export function endpoints(present) {
  const [track] = present.animations[0].tracks;
  assert.equal(track.property, "opacity");
  assert.deepEqual(
    track.keyframes.map((k) => k.offset),
    [0, 1],
  );
  const [from, to] = track.keyframes.map((k) => k.value.value);
  assert.notEqual(from, to);
  return { from, to };
}

export function checkOriginal(row, actual, { from }) {
  geometry(actual);
  const { family, phase, animations, samples } = row;
  const scoped = family === "scope" && phase !== "omitted";
  assert.equal(
    actual.scope,
    scoped ? (phase === "blocked" ? "--Other" : "--Read") : "none",
  );
  const range =
    phase === "wrong"
      ? ["0%", "50%"]
      : phase === "no-range"
        ? ["normal", "normal"]
        : ["25%", "75%"];
  if (bound.includes(phase)) {
    assert.equal(animations.length, 1);
    assert.equal(samples.length, 5);
  } else {
    open(
      row,
      phase === "inset" ? /inset needs geometry/ : /no matching named timeline/,
    );
    assert.deepEqual(samples, []);
  }
  for (const [i, s] of actual.samples.entries()) {
    assert.deepEqual([s.start, s.end], range);
    if (!bound.includes(phase) && phase !== "inset") {
      unbound(s);
      assert.equal(s.opacity, from);
      continue;
    }
    const scroll = family === "scroll";
    assert.equal(s.name, "--Read");
    assert.equal(s.driver, scroll ? "ScrollTimeline" : "ViewTimeline");
    assert.equal(s.source, "parent");
    assert.equal(s.subject, scroll ? null : "child");
    assert.equal(s.axis, "y");
    assert.ok(s.current?.endsWith("%"));
    const progress = Number(s.current.slice(0, -1)) / 100;
    if (phase === "inset") {
      // The reference has an 80px visibility range and a 300px subject.
      // Rust deliberately reports this geometry-dependent case as open.
      const along = (s.offset + 90) / 380;
      close(progress, along);
      close(s.opacity, Math.max(0, Math.min(1, (along - 0.25) / 0.5)));
    } else {
      assert.equal(s.offset, samples[i].offset);
      close(progress, samples[i].progress);
      close(s.opacity, samples[i].opacity);
    }
  }
}

export function checkEffect(row, actual) {
  const { phase } = row;
  const removed = phase === "no-animation";
  const delayed = phase.startsWith("delay-");
  for (const s of actual.samples) {
    assert.equal(s.count, removed ? 0 : 1);
    assert.equal(s.animation, removed ? "none" : "fade");
    // A missing animation has no timeline object to query. An existing
    // animation with an unresolved name has an explicitly null timeline.
    const held =
      !removed &&
      !bound.includes(phase) &&
      phase !== "inset" &&
      !clock.includes(phase);
    assert.equal(s.nullTimeline, held);
    assert.equal(s.state, clock.includes(phase) ? "paused" : "running");
    if (removed) assert.equal(s.animationTime, null);
    if (held || clock.includes(phase)) assert.equal(s.animationTime, "0");
    assert.equal(s.direction, phase === "reverse" ? "reverse" : "normal");
    assert.equal(s.fill, delayed ? phase.slice(6) : "both");
    assert.equal(
      s.delay,
      delayed ? "1s" : phase === "midpoint" ? "-0.5s" : "0s",
    );
    if (removed || phase === "delay-none") assert.equal(s.progress, null);
    else close(s.progress, s.opacity); // Linear fade from 0 to 1.
  }
}

// An unresolved named driver never becomes a clock in the converter.
// Only a shorthand reset supplies the two independent clock samples.
export function checkControl(row, actual, { from, to }) {
  geometry(actual);
  const { phase, animations, opacity } = row;
  assert.equal(actual.scope, "none");
  const reset = clock.includes(phase);
  if (reset || phase === "no-animation") {
    assert.equal(animations.length, reset ? 1 : 0);
    assert.equal(row.notes, "[]");
    if (reset) {
      assert.equal(animations[0].timeline, undefined);
      assert.equal(animations[0].timing.paused, true);
    }
    assert.equal(opacity.length, 2);
  } else {
    open(row, /no matching named timeline/);
    assert.equal(opacity, null);
  }
  for (const s of actual.samples) {
    if (reset) {
      assert.equal(s.name, "auto");
      assert.equal(s.driver, "DocumentTimeline");
      assert.ok(s.current !== null && Number.isFinite(Number(s.current)));
      assert.deepEqual([s.axis, s.source, s.subject], [null, null, null]);
      assert.deepEqual([s.start, s.end], ["normal", "normal"]);
    } else {
      unbound(s);
      assert.deepEqual([s.start, s.end], ["25%", "75%"]);
    }
    if (opacity) for (const value of opacity) close(s.opacity, value);
    if (phase === "no-animation" || phase === "delay-none")
      assert.equal(s.opacity, 0.2);
    else if (phase === "reverse") assert.equal(s.opacity, to);
    else if (phase === "midpoint") close(s.opacity, (from + to) / 2);
    else assert.equal(s.opacity, from);
  }
}
