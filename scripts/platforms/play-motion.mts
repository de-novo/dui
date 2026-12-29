// Existing Node comparisons keep live keyframe references and JS exceptions.
// Wasm owns playback. Supply the shared easing host and the recording host's Math.hypot.
import { eased } from "../../adapters/native-map/eased-shares.mts";
import { project } from "../../adapters/native-map/rust.mts";

type Data = Record<string, any>;
function sample(operation: string, ...args: unknown[]) {
  const reply = project("sample_motion", operation, eased, Math.hypot, TypeError, ...args);
  if (reply.failed) throw reply.error;
  return reply.value;
}

export function between(track: Data, timing: Data, time: number): [Data, Data, number] {
  return sample("between", track, timing, time);
}
export function pointAt(operations: Data[], point: number[], box: Data): number[] {
  return sample("point", operations, point, box);
}
export function progressAt(animation: Data, time: number): number {
  return sample("progress", animation, time);
}
export function valueAt(animation: Data, time: number) {
  return sample("value", animation, time);
}
export function shownAt(animations: Data[], time: number, box: Data) {
  return sample("shown", animations, time, box);
}
