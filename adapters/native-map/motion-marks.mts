type Data = Record<string, any>;
// Marks that a control paints itself and that come and go: the indicator of a scroller, as
// `scrollbarColor`, and the cursor of a field, as `caretColor` (source model §9).
import { faded } from "./motion-solvers.mts";
import { argumentsOf, gap, own, prepare } from "./motion-table.mts";
import { timingOf } from "./motion-timing.mts";

/** The style a mark has at a share of its opacity, from the arguments that color it. */
const MARKS: Data = {
  scrollIndicator: {
    property: "scrollbarColor",
    value: (rule: Data, values: Data, share: number) => ({
      kind: "scrollbarColor",
      thumb: faded(values[rule.thumb], share, rule.thumb),
      track: faded(values[rule.track], share, rule.track),
    }),
  },
  cursor: {
    property: "caretColor",
    value: (rule: Data, values: Data, share: number) => ({
      kind: "color",
      value: faded(values[rule.color], share, rule.color),
    }),
  },
};

/** The values with the wait of an indicator that the scroll had to show first, which stays
 * longer than one that was still there. */
function waiting({ firstShown }: Data, values: Data, isShown: any) {
  if (!firstShown || isShown) return values;
  return { ...values, [firstShown.wait]: Math.max(values[firstShown.wait], firstShown.atLeast) };
}

/** The way a mark comes and goes: one fade by a spec, `shares` with their curves, or steps that
 * repeat. */
function courseOf(platform: string, rule: Data, values: Data, filled: any) {
  if (rule.shares) return prepare("mark", { duration: rule.durationMs, steps: rule.shares });
  if (rule.fade) {
    const { timing } = timingOf(platform, filled(rule.fade, values));
    return {
      timing,
      shares: [
        { offset: 0, share: 1 },
        { offset: 1, share: 0 },
      ],
    };
  }
  const steps =
    own(rule.blink, String(values[rule.mode])) ??
    gap("The platform decides whether the cursor fades", rule.mode);
  return prepare("mark", { duration: rule.periodMs, steps, blink: true });
}

/** The animation of a mark by its rule. `trigger` starts it: for an indicator, the end of
 * the gesture that scrolls. `isShown` says that it was still there when the scroll began. */
export function markMotion(
  platform: string,
  rule: Data,
  given: any,
  { filled, trigger, isShown = false }: Data,
) {
  const values = waiting(rule, argumentsOf(rule, given), isShown);
  const { property, value } = MARKS[rule.mark];
  const { timing, shares } = courseOf(platform, rule, values, filled);
  const keyframes = shares.map(({ offset, share, easing }: Data) => ({
    offset,
    value: value(rule, values, share),
    ...(easing ? { easing } : {}),
  }));
  const starts = trigger ?? (rule.trigger && { kind: rule.trigger });
  return { ...(starts ? { trigger: starts } : {}), timing, tracks: [{ property, keyframes }] };
}
