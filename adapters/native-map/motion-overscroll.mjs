// What a platform shows at the edge of a scroller that is scrolled past its end (source model
// §9): a glow over the content, or a stretch of it.
import { glowMotion } from "./motion-glow.mjs";
import { stretchMotion } from "./motion-stretch.mjs";
import { argumentsOf, gap, isNode, own } from "./motion-table.mjs";

const OPPOSITE = { top: "bottom", bottom: "top", left: "right", right: "left" };

/** The side of the box that the content ran into. The leading one is where scrolling starts. */
function sideOf({ direction, shown }, values, side) {
  if (!direction || !["leading", "trailing"].includes(side)) return own(OPPOSITE, side) ? side : gap("The side is not known", side);
  if (shown && values[shown[side]] === false) return undefined;
  const towards = String(values[direction]).replace(/^.*\./, "");
  const end = { down: "bottom", up: "top" }[towards] ?? towards;
  if (!own(OPPOSITE, end)) gap("A motion value is not known", direction);
  return side === "leading" ? OPPOSITE[end] : end;
}

/** Whether the effect that the application chose draws at all. */
function isDrawn({ effect, effects }, values) {
  if (!effect || values[effect] === undefined) return true;
  const chosen = values[effect];
  if (chosen === null) return false;
  const drawn = isNode(chosen) ? own(effects, chosen.type) : undefined;
  if (drawn === undefined) gap("custom", effect);
  return drawn && isDrawn({ effect, effects }, { [effect]: chosen.arguments?.[effect] });
}

/** Android stretches the content from one version on and glows before it. */
function stretches({ glow, stretch, since }, apiLevel) {
  if (!glow || !stretch) return !!stretch;
  return apiLevel === undefined ? gap("overscrollKind") : apiLevel >= since;
}

/** The animations at the edge for `impact`: the `side`, and the `velocity` of the fling that
 * ran into it, or of the finger that let go of content `pulled` past it. */
export function overscrollMotion(platform, rule, given, { impact, apiLevel, trigger = { kind: "gesture" } }) {
  const values = argumentsOf(rule, given);
  if (!isDrawn(rule, values)) return [];
  const stretched = stretches(rule, apiLevel);
  if (!impact) gap("The speed that the edge takes up is known only in playback");
  const side = sideOf(rule, values, impact.side);
  if (!side) return [];
  if (!stretched) {
    if (impact.pulled !== undefined) gap("The glow under a finger depends on its whole way, which is known only in playback");
    return [glowMotion(platform, rule.glow, values, { side, trigger, velocity: impact.velocity })];
  }
  const { velocity = 0, length, pulled } = impact;
  if (rule.stretch === "distance" && !length) gap("The length of the scroller that the speed is measured against is not known");
  return [stretchMotion(rule.stretch, { side, trigger, velocity: pulled === undefined ? Math.abs(velocity) : velocity, length, pulled })];
}
