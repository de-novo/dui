// When the text of a style element is parsed. Libraries write one element rule by rule: each write
// makes the text longer, and the DOM engine parses all of it again. Here a sheet is parsed as soon
// as someone looks at it or at a computed style, and otherwise once when the script has ended.
// @ts-expect-error jsdom has no types of its internal modules.
import SheetListImpl from "jsdom/lib/jsdom/living/css/StyleSheetList-impl.js";
// @ts-expect-error jsdom has no types of its internal modules.
import DocumentImpl from "jsdom/lib/jsdom/living/nodes/Document-impl.js";
// @ts-expect-error jsdom has no types of its internal modules.
import StyleElementImpl from "jsdom/lib/jsdom/living/nodes/HTMLStyleElement-impl.js";

type SheetOwner = Element & { sheet?: CSSStyleSheet | null; disabled?: boolean };

/** Capture the original DOM handles while aliases and duplicate links are still distinct. */
export function initialSheetOwners(nodes: SheetOwner[]) {
  return new WeakMap(
    nodes.map(
      (node) =>
        [
          node,
          {
            disabled: Boolean(node.sheet?.disabled ?? node.disabled),
            initialHref: node.localName === "link" ? node.getAttribute("href") : undefined,
            initialBaseURI: node.localName === "link" ? node.baseURI : undefined,
            initialOwnerCount: nodes.length,
          },
        ] as const,
    ),
  );
}

/** Ask the DOM parser for source locations only when a style element is possible. */
export function trackStyleLocations(html: string) {
  return /<style/i.test(html);
}

type OwnerDocument = {
  nodeLocation(node: Element): {
    startTag?: { endOffset: number };
    endTag?: { startOffset: number };
  } | null;
};

/** The host reports UTF-16 positions. Preserve the original UTF-8 bytes, including
 * CRLF, even when the DOM has normalized the text or the same text occurs elsewhere. */
export function styleSourceRanges(dom: OwnerDocument, html: string) {
  let offset = 0;
  let bytes = 0;
  return (node: Element) => {
    const location = dom.nodeLocation(node);
    const start = location?.startTag?.endOffset;
    const end = location?.endTag?.startOffset;
    if (start === undefined || end === undefined || end <= start) return {};
    const sourceStartByte =
      start < offset
        ? Buffer.byteLength(html.slice(0, start))
        : bytes + Buffer.byteLength(html.slice(offset, start));
    offset = end;
    bytes = sourceStartByte + Buffer.byteLength(html.slice(start, end));
    return { sourceStartByte, sourceEndByte: bytes };
  };
}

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
