// `matchMedia` (CSSOM View §4.2) by the matcher that also decides about the rules of the style sheets.
// @ts-expect-error jsdom ships no types for its own modules.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom ships no types for its own modules.
import matchesQueries from "jsdom/lib/jsdom/living/css/match/media.js";
// @ts-expect-error jsdom ships no types for its own modules.
import parser from "jsdom/lib/jsdom/living/css/parse/parser.js";
// @ts-expect-error jsdom ships no types for its own modules.
import serializer from "jsdom/lib/jsdom/living/css/serialize.js";
import { forWindow, viewportSize } from "./environment.mts";
import type { WindowSize } from "./environment.mts";
import { answeredQueries } from "./media-answers.mts";
import type { SelectedMedia } from "./media-answers.mts";

/** Keep existing query results live when the selected replay resizes the main window. */
export function mediaMatcher(target: Window, size: WindowSize, selected: SelectedMedia) {
  return function matchMedia(query: string) {
    const view = idlUtils.implForWrapper(target.document)._globalObject;
    const list = parser.parseGrammar(String(query), "<media-query-list>", view);
    const measure = (box: WindowSize) =>
      forWindow(box, () => matchesQueries(answeredQueries(list, selected), view)) as boolean;
    const primary = target === target.top;
    let last = primary ? viewportSize() : size;
    let matches = measure(last);
    return {
      media: serializer.serializeComponentValues(list) as string,
      get matches() {
        if (primary && last !== viewportSize()) {
          last = viewportSize();
          matches = measure(last);
        }
        return matches;
      },
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    };
  };
}
