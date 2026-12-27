// Web Animations 1 §4–5. Only independent, linear replacement tracks with
// explicit endpoints are safe to sample without resolving underlying values.
interface Frame {
  offset: number;
  easing?: string;
  composite?: string;
  values: [string, unknown][];
}

interface Effect {
  easing: string;
  composition: string;
  timing: {
    durationMs: number;
    delayMs: number;
    endDelayMs: number;
    iterations: number | "infinite";
    iterationStart: number;
    direction: string;
    fill: string;
  };
}

function opacity(raw: unknown) {
  if (typeof raw !== "number" && typeof raw !== "string") return;
  const text = String(raw).trim();
  if (!/^[+-]?(?:\d+|\d*\.\d+)(?:e[+-]?\d+)?%?$/i.test(text)) return;
  const n = text.endsWith("%") ? Number(text.slice(0, -1)) / 100 : Number(text);
  return n >= 0 && n <= 1 ? n : undefined;
}

export function opacityTrack(frames: Frame[], effect: Effect) {
  const { durationMs, delayMs, endDelayMs, iterations, iterationStart, direction, fill } = effect.timing;
  if (effect.easing !== "linear" || effect.composition !== "replace" ||
      endDelayMs !== 0 || iterationStart !== 0 || durationMs <= 0 || !Number.isFinite(delayMs) ||
      (iterations !== "infinite" && (!Number.isSafeInteger(iterations) || iterations <= 0)) ||
      frames.length > 256 || frames[0]?.offset !== 0 || frames.at(-1)?.offset !== 1) return;
  const points: { offset: number; value: number }[] = [];
  for (const { values, offset, easing, composite } of frames) {
    if ((easing !== undefined && easing !== "linear") ||
        (composite !== undefined && composite !== "auto" && composite !== "replace") ||
        offset <= (points.at(-1)?.offset ?? -1)) return;
    const value = opacity(values.find(([name]) => name === "opacity")?.[1]);
    if (value === undefined) return;
    points.push({ offset, value });
  }
  return (localMs: number) => {
    const active = localMs - delayMs;
    const count = iterations === "infinite" ? Infinity : iterations;
    const after = active >= durationMs * count;
    if (active < 0 && fill !== "backwards" && fill !== "both") return;
    if (after && fill !== "forwards" && fill !== "both") return;
    const overall = Math.max(0, active / durationMs);
    const iteration = after ? count - 1 : Math.floor(overall);
    const fraction = after ? 1 : overall - iteration;
    const reverse = direction === "reverse" ||
      (direction === "alternate" && iteration % 2 === 1) ||
      (direction === "alternateReverse" && iteration % 2 === 0);
    const progress = reverse ? 1 - fraction : fraction;
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1]!;
      const b = points[i]!;
      if (progress > b.offset) continue;
      const mix = (progress - a.offset) / (b.offset - a.offset);
      return String(Number((a.value + mix * (b.value - a.value)).toPrecision(6)));
    }
  };
}
