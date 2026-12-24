// The scroll story of the first screen. Progress runs from 0 (top of the page) to 1 (end of the
// pinned stage). Change the pacing here; the drawing code only receives the resulting 0–1 values.
export type Range = readonly [start: number, end: number];

const SCENES = {
  claimLeaves: [0.1, 0.26],
  smokeClears: [0.05, 0.47],
  lettersGather: [0.6, 0.87],
  answerArrives: [0.87, 0.97],
} satisfies Record<string, Range>;

export const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

/** Position of `value` inside [start, end], as 0–1. */
export const ramp = (value: number, [start, end]: Range) =>
  clamp01((value - start) / (end - start));

/** Smoothstep. */
export const ease = (t: number) => t * t * (3 - 2 * t);

export function sceneAt(progress: number) {
  return {
    claim: 1 - ramp(progress, SCENES.claimLeaves),
    cleared: ease(ramp(progress, SCENES.smokeClears)),
    gathered: ramp(progress, SCENES.lettersGather),
    answer: ramp(progress, SCENES.answerArrives),
  };
}
