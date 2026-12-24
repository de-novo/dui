// Changes that follow an element through a scroll view: `scrollTransition` of SwiftUI as an
// animation on the view timeline of the element, whose progress the scroll position gives.
import { curveOf, flipped } from "./motion-curves.mjs";
import { argumentsOf, gap, isNode, own, ruleOf } from "./motion-table.mjs";

const AXES = { vertical: "y", horizontal: "x" };

/** The rule of a threshold and what the source gives to it. */
function thresholdOf(platform, threshold) {
  const name = String(isNode(threshold) ? threshold.type : threshold).replace(/^\./, "");
  const rule = ruleOf(platform, "thresholds", name) ?? gap("The threshold is not known", name);
  return { rule, given: argumentsOf(rule, isNode(threshold) ? threshold.arguments : undefined) };
}

/** The part of the way through the view in which the element comes in: as much of it as must be
 * visible and some points more, or the way to the middle, which no points change. */
function comingIn(platform, threshold, size, viewport, more = 0) {
  const { rule, given } = thresholdOf(platform, threshold);
  if (rule.share !== undefined) return rule.share;
  if (rule.inset) {
    const by = given[rule.inset];
    if (!Number.isFinite(by)) gap("The inset of the threshold is not known");
    return comingIn(platform, given[rule.of], size, viewport, more + by);
  }
  const visible = given[rule.visible];
  if (!(visible >= 0 && visible <= 1)) gap("The threshold is not known", String(visible));
  return (visible * size + more) / (size + viewport);
}

/** The keyframes of one input over the whole way of the element through the view, and the
 * timeline they are on. `values` has one for each phase: before the element is all there, while
 * it is, and when it goes away. */
export function scrolled(fact) {
  const { platform, configuration, size, viewport, axis = "vertical", values } = fact;
  const rule = ruleOf(platform, "scrolls", String(isNode(configuration) ? configuration.type : configuration).replace(/^\./, "")) ?? gap("The scroll transition is not known");
  if (rule.open) gap(rule.open);
  if (![size, viewport].every((length) => length > 0)) gap("The sizes of the element and of its scroll view are not known");
  const given = argumentsOf(rule, configuration.arguments);
  const way = comingIn(platform, given[rule.threshold], size, viewport);
  if (way > 0.5) gap("An element that leaves the view before it is all there has no measured phase");
  const timed = { timeline: { kind: "view", axis: own(AXES, axis) ?? gap("The axis is not known", axis) }, timing: { durationMs: 1000, fill: "both" } };
  const { topLeading, identity, bottomTrailing } = values;
  // Without a way to come in, the element is never seen as there: it keeps the phase of its start.
  if (way <= 0) return { ...timed, frames: [0, 1].map((offset) => ({ offset, value: bottomTrailing })) };
  const easing = curveOf(platform, given[rule.easing]);
  const curve = (value) => (value.kind === "linear" ? {} : { easing: value });
  return {
    ...timed,
    frames: [
      { offset: 0, value: bottomTrailing, ...curve(easing) },
      { offset: way, value: identity },
      { offset: 1 - way, value: identity, ...curve(flipped(easing)) },
      { offset: 1, value: topLeading },
    ],
  };
}
