// A sequence of pictures, as `animationImages` of an image view: each has the same part of the
// duration and gives way to the next at once.
import { gap } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";
import { COVERING } from "./motion-veils.mjs";

const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The node that shows the pictures over the element. `pictures` are the fills of the element
 * with each of them. */
export function pictureMotion({ platform, pictures, hasPicture, spec, trigger }) {
  if (!Array.isArray(pictures) || !pictures.length) gap("The pictures of the sequence are not known");
  // UIKit shows the sequence in place of the element's own picture.
  if (hasPicture) gap("ownPicture");
  // Both a duration and a count of 0 stand for the default: 30 pictures a second, without end.
  const { animationDuration: seconds, animationRepeatCount: count } = spec.arguments ?? {};
  const duration = seconds || pictures.length / 30;
  const given = { animationDuration: duration, ...(count ? { animationRepeatCount: count } : {}) };
  const { timing } = timingOf(platform, { type: spec.type, arguments: given });
  const last = { offset: 1, value: pictures.at(-1) };
  const keyframes = [...pictures.map((value, index) => ({ offset: index / pictures.length, value, easing: HOLD })), last];
  const part = { id: "pictures", place: "inside", style: COVERING };
  return [{ ...(trigger ? { trigger } : {}), part, timing, tracks: [{ property: "background", keyframes }] }];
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
