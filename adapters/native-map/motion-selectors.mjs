// An Android `<animated-selector>` as the state of its view changes between two of its items:
// the drawable of the `<transition>` from the one to the other runs, and the other item's own
// drawable shows when it ends. Facts from AnimatedStateListDrawable.java
// (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/AnimatedStateListDrawable.java);
// the code is dui's own.
//
// The fact has the `transitions` in the order of the file, each `{ fromId, toId, reversible,
// drawable }`, and `fromId` and `toId` of the change. A drawable is an animated vector's fact, with
// its `nodes`. `shown` names the root nodes of the three pictures, `from` and `to` of the items and
// `transition`, which the adapter makes: the transition's picture takes the place of the first
// item's while it runs.
import { gap, isRecord } from "./motion-table.mjs";
import { vectorMotion } from "./motion-vectors.mjs";

const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The transition of a change, and whether it runs backwards. A reversible transition also goes
 * from its `toId` to its `fromId`, backwards; one written later for the same two items takes the
 * place of an earlier one (AnimatedStateListState.addTransition). */
export function chosen(transitions, fromId, toId) {
  const found = new Map();
  for (const transition of transitions) {
    found.set(`${transition.fromId}>${transition.toId}`, { transition, reversed: false });
    if (transition.reversible === true || transition.reversible === "true") found.set(`${transition.toId}>${transition.fromId}`, { transition, reversed: true });
  }
  return found.get(`${fromId}>${toId}`);
}

/** Whether a picture is shown, at once from `at` ms of `total`. */
function shownTrack(visible, at, total) {
  const value = (on) => ({ kind: "keyword", value: on ? "visible" : "hidden" });
  if (at <= 0 || at >= total) return { property: "visibility", keyframes: [0, 1].map((offset) => ({ offset, value: value(at <= 0 ? visible : !visible) })) };
  return { property: "visibility", keyframes: [{ offset: 0, value: value(!visible), easing: HOLD }, { offset: at / total, value: value(visible) }, { offset: 1, value: value(visible) }] };
}

/** The animations of a change of an animated selector. Without a transition between the two
 * items, the other item's picture shows at once, which is no motion. */
export function selectorMotion(fact, options, animate) {
  if (!Array.isArray(fact.transitions)) gap("The transitions of the selector are not known");
  if (fact.fromId === undefined || fact.toId === undefined) gap("The items that the state of the view goes between are a fact of the change");
  const found = chosen(fact.transitions, fact.fromId, fact.toId);
  if (!found) return [];
  const { drawable } = found.transition;
  if (!isRecord(drawable) || drawable.motion !== "animatedVector") gap("The drawable of the transition is not an animated vector", drawable?.type);
  const runs = vectorMotion({ ...drawable, platform: fact.platform, from: fact.from, trigger: fact.trigger, reversed: found.reversed }, options, animate);
  const ends = runs.map(({ timing }) => (timing.delayMs ?? 0) + timing.durationMs * (timing.iterations === "infinite" ? Infinity : (timing.iterations ?? 1)));
  const total = Math.max(...ends);
  if (!Number.isFinite(total)) gap("A transition without end shows its drawable as long as the state stays");
  const { shown } = fact;
  if (!shown?.from || !shown?.to || !shown?.transition) gap("selectorPictures");
  const swap = (node, track) => ({ node, ...(fact.trigger ? { trigger: fact.trigger } : {}), timing: { durationMs: total, fill: "forwards" }, tracks: [track] });
  return [
    swap(shown.from, shownTrack(false, 0, total)),
    swap(shown.transition, { ...shownTrack(true, 0, total), keyframes: shownTrack(false, total, total).keyframes.map((keyframe, index) => ({ ...keyframe, value: { kind: "keyword", value: index === 0 ? "visible" : "hidden" }, ...(index === 0 ? { easing: HOLD } : {}) })) }),
    swap(shown.to, shownTrack(true, total, total)),
    ...runs,
  ];
}
