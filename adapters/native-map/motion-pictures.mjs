// A sequence of pictures, as `animationImages` of an image view: each has the same part of the
// duration and gives way to the next at once, or as the drawable `<animation-list>` of Android
// (rules/input/motion.v1.json names `AnimationDrawable` under `sources`).
import { gap } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";
import { COVERING } from "./motion-veils.mjs";

const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The pictures as the background, each for its share of the whole. */
function pictureTrack(pictures, lengths) {
  const whole = lengths.reduce((sum, length) => sum + length, 0);
  const starts = lengths.map((_, index) => lengths.slice(0, index).reduce((sum, length) => sum + length, 0) / whole);
  const last = { offset: 1, value: pictures.at(-1) };
  return { property: "background", keyframes: [...pictures.map((value, index) => ({ offset: starts[index], value, easing: HOLD })), last] };
}

/** An `<animation-list>`: each picture has a time of its own, and the list starts again at once
 * or, with `oneshot`, stays at its last picture. */
function listed(pictures, { durations, oneshot = false }) {
  if (durations?.length !== pictures.length || !durations.every((duration) => duration >= 0)) gap("The time of each picture is not known");
  const durationMs = durations.reduce((sum, duration) => sum + duration, 0);
  if (!durationMs) gap("The time of each picture is not known");
  return { timing: { durationMs, ...(oneshot ? {} : { iterations: "infinite" }), fill: "forwards" }, tracks: [pictureTrack(pictures, durations)] };
}

/** The sequence of pictures of an element. `pictures` are the fills of the element with each of
 * them. They take the place of its background, or lie in a node over the element. */
export function pictureMotion({ platform, pictures, hasPicture, asBackground, spec, trigger }) {
  if (!Array.isArray(pictures) || !pictures.length) gap("The pictures of the sequence are not known");
  // UIKit shows the sequence in place of the element's own picture.
  if (hasPicture) gap("ownPicture");
  const given = spec.arguments ?? {};
  const where = { ...(trigger ? { trigger } : {}), ...(asBackground ? {} : { part: { id: "pictures", place: "inside", style: COVERING } }) };
  if (spec.type === "animation-list") return [{ ...where, ...listed(pictures, given) }];
  // Both a duration and a count of 0 stand for the default: 30 pictures a second, without end.
  const { animationDuration: seconds, animationRepeatCount: count } = given;
  const duration = seconds || pictures.length / 30;
  const { timing } = timingOf(platform, { type: spec.type, arguments: { animationDuration: duration, ...(count ? { animationRepeatCount: count } : {}) } });
  return [{ ...where, timing, tracks: [pictureTrack(pictures, pictures.map(() => 1))] }];
}

/** The part of a control that grows with its progress, by the time or where it stands. */
export function progressMotion(platform, { progress }, values) {
  const { property, from, to, duration, at } = progress;
  const unit = "pt";
  const keyframes = [from, to].map((value, offset) => ({ offset, value: { kind: "length", value, unit } }));
  const share = values[at] ?? 0;
  if (!(share >= 0 && share <= 1)) gap("A motion value is not known", at);
  const durationMs = (values[duration] ?? 1) * 1000;
  const isStill = values[duration] === undefined || values.isRunning === false;
  const timing = { durationMs, ...(share ? { delayMs: -share * durationMs } : {}), ...(isStill ? { paused: true } : {}), fill: "both" };
  return { timing, tracks: [{ property, keyframes }] };
}
