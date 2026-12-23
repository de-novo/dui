// Marks that a control paints itself and that come and go: the indicator of a scroller, as
// `scrollbarColor`, and the cursor of a field, as `caretColor` (source model §9).
import { argumentsOf, gap, own } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";

/** `#rrggbb` or `#rrggbbaa` at a share of its own opacity. */
function faded(color, share, what) {
  const [, rgb, alpha = "ff"] = String(color).match(/^#([0-9a-f]{6})([0-9a-f]{2})?$/i) ?? gap("A motion value is not known", what);
  const left = Math.round(parseInt(alpha, 16) * share);
  return `#${rgb}${left === 255 ? "" : left.toString(16).padStart(2, "0")}`.toLowerCase();
}

const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The style a mark has at a share of its opacity, from the arguments that color it. */
const MARKS = {
  scrollIndicator: {
    property: "scrollbarColor",
    value: (rule, values, share) => ({ kind: "scrollbarColor", thumb: faded(values[rule.thumb], share, rule.thumb), track: faded(values[rule.track], share, rule.track) }),
  },
  cursor: {
    property: "caretColor",
    value: (rule, values, share) => ({ kind: "color", value: faded(values[rule.color], share, rule.color) }),
  },
};

/** The way a mark comes and goes: one fade by a spec, or steps that repeat. */
function courseOf(platform, rule, values, filled) {
  if (rule.fade) {
    const { timing } = timingOf(platform, filled(rule.fade, values));
    return { timing, shares: [{ offset: 0, share: 1 }, { offset: 1, share: 0 }] };
  }
  const steps = own(rule.blink, String(values[rule.mode])) ?? gap("The platform decides whether the cursor fades", rule.mode);
  const shares = [...steps.map(([offset, share]) => ({ offset, share, easing: HOLD })), { offset: 1, share: steps[0][1] }];
  return { timing: { durationMs: rule.periodMs, iterations: "infinite" }, shares };
}

/** The animation of a mark by its rule. `trigger` starts it: for an indicator, the end of
 * the gesture that scrolls. */
export function markMotion(platform, rule, given, { filled, trigger }) {
  const values = argumentsOf(rule, given);
  const { property, value } = MARKS[rule.mark];
  const { timing, shares } = courseOf(platform, rule, values, filled);
  const keyframes = shares.map(({ offset, share, easing }) => ({ offset, value: value(rule, values, share), ...(easing ? { easing } : {}) }));
  const starts = trigger ?? (rule.trigger && { kind: rule.trigger });
  return { ...(starts ? { trigger: starts } : {}), timing, tracks: [{ property, keyframes }] };
}
