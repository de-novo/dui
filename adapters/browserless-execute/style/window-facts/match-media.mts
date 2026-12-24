// `matchMedia` (CSSOM View §4.2) by the matcher that also decides about the rules of the style sheets.
// @ts-expect-error jsdom ships no types for its own modules.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error jsdom ships no types for its own modules.
import matchesQueries from "jsdom/lib/jsdom/living/css/match/media.js";
// @ts-expect-error jsdom ships no types for its own modules.
import parser from "jsdom/lib/jsdom/living/css/parse/parser.js";
// @ts-expect-error jsdom ships no types for its own modules.
import serializer from "jsdom/lib/jsdom/living/css/serialize.js";
import { forWindow } from "./environment.mts";
import type { WindowSize } from "./environment.mts";
import { answeredQueries } from "./media-answers.mts";
import type { SelectedMedia } from "./media-answers.mts";

/** The function for one window. Nothing it depends on changes during an execution. */
export function mediaMatcher(target: Window, size: WindowSize, selected: SelectedMedia) {
  return function matchMedia(query: string) {
    const view = idlUtils.implForWrapper(target.document)._globalObject;
    const list = parser.parseGrammar(String(query), "<media-query-list>", view);
    const matches = forWindow(size, () => matchesQueries(answeredQueries(list, selected), view));
    return {
      media: serializer.serializeComponentValues(list) as string,
      matches: matches as boolean,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    };
  };
}
