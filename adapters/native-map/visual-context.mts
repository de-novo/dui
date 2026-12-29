// Bind JS callbacks to the active SDK objects and use the host Unicode
// property tables for writing systems.
import { project } from "./rust.mts";
import { Missing } from "./missing-fact.mts";
import { view } from "./appearance.mts";
import { place, plan } from "./observations.mts";
const RIGHT_TO_LEFT =
  /^[^\p{L}]*[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}]/u;
const ports = { place, plan, rtl: (value: string) => RIGHT_TO_LEFT.test(value) };
export const grayOf = ([r, g, b, a]: Iterable<number>) => project("visual_gray", [r, g, b, a]);
function operation(name: string) {
  return (context: object) => {
    const result = project("visual_context", name, context, ports);
    if (result.error) throw new Missing(result.error);
    if (!("edit" in result)) return result;
    const { edit, ...out } = result;
    return {
      ...out,
      change: (fact: object) => project("visual_edit", name, context, ports, edit, fact),
    };
  };
}
export const applePlaceRules = {
  scenePadding: operation("scenePadding"),
  unclipped: operation("unclipped"),
  borderType: operation("borderType"),
  disabledText: operation("disabledText"),
  highlightedText: operation("highlightedText"),
  barButtonFont: operation("barButtonFont"),
  viewShadow: operation("viewShadow"),
  strokeOutset: operation("strokeOutset"),
  marginInsets: view("marginInsets", 0),
  naturalSide: operation("naturalSide"),
  languageSide: operation("languageSide"),
  renderingAttribute: operation("renderingAttribute"),
};
export const transformedColorRules = {
  transformedColor: operation("transformedColor"),
};
export const directionRules = {
  ownSides: operation("ownSides"),
  ownOrder: operation("ownOrder"),
  ownColumns: operation("ownColumns"),
  ownPicture: operation("ownPicture"),
  ownOffset: operation("ownOffset"),
  scrollbarSide: operation("scrollbarSide"),
};
export const edgeRules = {
  constraints: operation("constraints"),
  guides: operation("guides"),
  anchors: operation("anchors"),
};
