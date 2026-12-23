// Changes that follow an element through a scroll view: `scrollTransition` of SwiftUI as an
// animation on the view timeline of the element, whose progress the scroll position gives.
import { curveOf, flipped } from "./motion-curves.mjs";
import { argumentsOf, gap, isNode, own, ruleOf } from "./motion-table.mjs";

const AXES = { vertical: "y", horizontal: "x" };

/** The part of the way through the view in which the element comes in, by the rule of its
 * threshold: as much of it as must be `visible`, or its way to the middle. */
function comingIn(platform, threshold, size, viewport) {
  const name = isNode(threshold) ? threshold.type : threshold;
  const rule = ruleOf(platform, "thresholds", String(name).replace(/^\./, "")) ?? gap("The threshold is not known", String(name));
  if (rule.share !== undefined) return rule.share;
  const visible = argumentsOf(rule, threshold.arguments)[rule.visible];
  if (!(visible >= 0 && visible <= 1)) gap("The threshold is not known", String(visible));
  return (visible * size) / (size + viewport);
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
  const easing = curveOf(platform, given[rule.easing]);
  const curve = (value) => (value.kind === "linear" ? {} : { easing: value });
  const { topLeading, identity, bottomTrailing } = values;
  return {
    timeline: { kind: "view", axis: own(AXES, axis) ?? gap("The axis is not known", axis) },
    timing: { durationMs: 1000, fill: "both" },
    frames: [
      { offset: 0, value: bottomTrailing, ...curve(easing) },
      { offset: way, value: identity },
      { offset: 1 - way, value: identity, ...curve(flipped(easing)) },
      { offset: 1, value: topLeading },
    ],
  };
}
