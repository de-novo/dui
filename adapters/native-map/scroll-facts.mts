// Live bindings of the scroll, layout and measured rules.
import { around, type Rules } from "./appearance.mts";
import { placed, display, measurement } from "./observations.mts";

export const {
  carouselRules,
  scrollRules,
  composeRules,
  androidParentRules,
  insetRules,
  pairRules,
  toolbarRules,
  composeDefaultRules,
  appleAnchorRules,
}: Record<string, Rules> = around("scroll.tables", undefined, { display, placed, measurement });
