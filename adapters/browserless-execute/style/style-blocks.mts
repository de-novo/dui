// When the text of a style element is parsed. Libraries write one element rule by rule: each write
// makes the text longer, and the DOM engine parses all of it again. Here a sheet is parsed as soon
// as someone looks at it or at a computed style, and otherwise once when the script has ended.
// @ts-expect-error jsdom has no types of its internal modules.
import SheetListImpl from "jsdom/lib/jsdom/living/css/StyleSheetList-impl.js";
// @ts-expect-error jsdom has no types of its internal modules.
import DocumentImpl from "jsdom/lib/jsdom/living/nodes/Document-impl.js";
// @ts-expect-error jsdom has no types of its internal modules.
import StyleElementImpl from "jsdom/lib/jsdom/living/nodes/HTMLStyleElement-impl.js";

interface StyleElement {
  _isOnStackOfOpenElements: boolean;
  _ownerDocument: { _defaultView: object | null; _clearStyleCache(): void };
  _eventListeners: Record<string, unknown[]> | null;
  isConnected: boolean;
  getRootNode(): object;
}
type Steps = (this: StyleElement) => void;

const written = new Set<StyleElement>();
let parse: Steps;

function parseWritten() {
  if (written.size === 0) return;
  const elements = [...written];
  // Parsing looks at the sheets itself.
  written.clear();
  for (const element of elements) parse.call(element);
}

/** A sheet of a shadow tree has other readers, and a listener hears of every version. */
function canWait(element: StyleElement): boolean {
  const document = element._ownerDocument;
  return (
    element.isConnected &&
    !element._isOnStackOfOpenElements &&
    document._defaultView !== null &&
    element.getRootNode() === document &&
    !element._eventListeners?.load?.length
  );
}

/** Parses what waits before anyone gets `field` of an object of the DOM engine. */
function parseBefore(prototype: object, field: string) {
  const slot = Symbol(field);
  Object.defineProperty(prototype, field, {
    configurable: true,
    get(this: Record<symbol, unknown>) {
      parseWritten();
      return this[slot];
    },
    set(this: Record<symbol, unknown>, value: unknown) {
      this[slot] = value;
    },
  });
}

export function parseStyleBlocksWhenRead() {
  const element: { _childrenChangedSteps: Steps } = StyleElementImpl.implementation.prototype;
  parse = element._childrenChangedSteps;
  element._childrenChangedSteps = function () {
    if (!written.has(this) && !canWait(this)) {
      parse.call(this);
      return;
    }
    if (written.size === 0) queueMicrotask(parseWritten);
    written.add(this);
    this._ownerDocument._clearStyleCache();
  };
  parseBefore(element, "sheet");
  parseBefore(SheetListImpl.implementation.prototype, "_list");
  // The computed styles of a document start from these.
  const document = DocumentImpl.implementation.prototype;
  parseBefore(document, "_styleCache");
  parseBefore(document, "_styleSheetCache");
}
