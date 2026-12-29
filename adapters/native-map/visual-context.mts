// Live bindings of the Apple view, direction and edge rules. The host has the
// Unicode property tables for writing systems.
import { project } from "./rust.mts";
import { around, type Rules } from "./appearance.mts";
import { place, plan } from "./observations.mts";
const RIGHT_TO_LEFT =
  /^[^\p{L}]*[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}]/u;
const ports = { place, plan, rtl: (value: string) => RIGHT_TO_LEFT.test(value) };
export const grayOf = ([r, g, b, a]: Iterable<number>) => project("visual_gray", [r, g, b, a]);
export const {
  applePlaceRules,
  transformedColorRules,
  directionRules,
  edgeRules,
}: Record<string, Rules> = around("platforms.tables", undefined, "visual", ports);
