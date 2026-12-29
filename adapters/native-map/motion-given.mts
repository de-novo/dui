type Data = Record<string, any>;
import { clock } from "./rust.mts";
// What a motion fact says about the running application (source model §9): values that only the
// application has when an animation starts, and when it takes the animation of a layer away.
import { grouped } from "./motion-layers.mts";
import { gap, isRecord, own } from "./motion-table.mts";

/** The fact with `given` put in for every `{ reads: name }`, a value of the platform that the
 * source reads, such as the time that a system gives its delegates. */
export function withGiven({ given, ...fact }: Data) {
  const put = (value: any): any => {
    if (Array.isArray(value)) return value.map(put);
    if (!isRecord(value)) return value;
    if (typeof value.reads === "string")
      return (
        own(given, value.reads) ?? gap("Only the running application has the value", value.reads)
      );
    return Object.fromEntries(Object.entries(value).map(([name, item]: any) => [name, put(item)]));
  };
  return put(fact);
}

/** An animation that shows until it is removed after `end` seconds: the layer then has its own
 * value again. Measured with scripts/platforms/uikit-motion-host/Interrupted.swift. */
export function removedAfter({ timing, tracks, ...animation }: Data, end: any) {
  const { delayMs = 0, iterations = 1, durationMs, fill = "none" } = timing;
  const left = clock.removal_time(end, delayMs);
  if (left <= 0) return [];
  const isHeld = ["forwards", "both"].includes(fill);
  const [{ fill: _fill, ...rest }, before] = [
    timing,
    ["backwards", "both"].includes(fill) ? { fill: "backwards" } : {},
  ];
  if (
    clock.removal_cut(
      left,
      durationMs,
      iterations === "infinite" ? 0 : iterations,
      iterations === "infinite",
    )
  )
    return [
      { ...animation, timing: { ...rest, ...before, iterations: left / durationMs }, tracks },
    ];
  if (!isHeld) return [{ ...animation, timing, tracks }];
  const group = { durationMs: delayMs + left };
  const runs = tracks.map((track: any) => ({
    ...track,
    ...grouped({ timing, frames: track.keyframes }, group),
  }));
  return [
    {
      ...animation,
      timing: group,
      tracks: runs.map(({ timing: _timing, frames, ...track }: Data) => ({
        ...track,
        keyframes: frames,
      })),
    },
  ];
}
