// Live bindings of the Apple view, direction and edge rules.
import { project } from "./rust.mts";
import { around, type Rules } from "./appearance.mts";
import { place, plan } from "./observations.mts";
const ports = { place, plan };
export const grayOf = ([r, g, b, a]: Iterable<number>) => project("visual_gray", [r, g, b, a]);
export const {
  applePlaceRules,
  transformedColorRules,
  directionRules,
  edgeRules,
}: Record<string, Rules> = around("platforms.tables", undefined, "visual", ports);
