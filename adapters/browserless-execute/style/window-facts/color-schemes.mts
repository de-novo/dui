// The preferred color scheme of the reader, for `color-scheme`, `light-dark()` and system colors
// (CSS Color Adjustment 1 §2). The DOM engine prefers light.
// @ts-expect-error jsdom ships no types for its own modules.
import schemes from "jsdom/lib/jsdom/living/css/utils/color-scheme.js";
// @ts-expect-error jsdom ships no types for its own modules.
import resolver from "jsdom/lib/jsdom/living/css/resolve.js";
// @ts-expect-error jsdom ships no types for its own modules.
import styleStates from "jsdom/lib/jsdom/living/css/utils/style.js";

type Scheme = "light" | "dark";
type Keywords = { value: unknown; 0?: { value: string }[] } | null;

const engineElementScheme = schemes.getElementColorScheme;
const enginePageScheme = schemes.getPageColorScheme;
const supportsDark = (support: Keywords) =>
  Boolean(support?.[0]?.some?.(({ value }) => value === "dark"));

export function preferColorScheme(preferred: Scheme) {
  // A frame prefers what the element that holds it uses.
  const preference = (view: any): Scheme =>
    view._document._parentDocument === null ? preferred : elementScheme(view._frameElement);
  const elementScheme = (element: any): Scheme => {
    const support: Keywords = resolver.getSpecifiedValue("color-scheme", element);
    const view = element.ownerDocument.defaultView;
    if (support?.value === "normal") return pageScheme(view)[0];
    if (supportsDark(support) && preference(view) === "dark") return "dark";
    return engineElementScheme(element);
  };
  const pageScheme = (view: any): [Scheme, boolean?] => {
    const answer = enginePageScheme(view);
    const { pageColorSchemes } = styleStates.getDocumentStyleState(view._document);
    return supportsDark(pageColorSchemes) && preference(view) === "dark" ? ["dark"] : answer;
  };
  schemes.getElementColorScheme = elementScheme;
  schemes.getPageColorScheme = pageScheme;
}
