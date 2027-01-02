// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { dom, putText, rules } from "../worker-rules.mts";

// Only the implementation behind a live wrapper knows its intrinsic
// kind. Reading the public accessor can invoke the application.
export function nodeKind(node: unknown): number {
  return rules.dui_dom_kind(idlUtils.implForWrapper(node)?.nodeType ?? 0);
}

export function isElement(node: unknown): node is Element {
  return nodeKind(node) === dom.ELEMENT;
}

export function isText(node: unknown): node is Text {
  return nodeKind(node) === dom.TEXT;
}

export function isFragment(node: unknown): node is DocumentFragment {
  return nodeKind(node) === dom.FRAGMENT;
}

export function isDocument(node: unknown): node is Document {
  return nodeKind(node) === dom.DOCUMENT;
}

export function content(node: Node | null) {
  const impl = idlUtils.implForWrapper(node);
  const kind = rules.dui_dom_kind(impl?.nodeType ?? 0);
  return rules.dui_dom_content(
    kind,
    kind === dom.ELEMENT ? putText(impl.localName) : 0,
    kind === dom.TEXT && impl.nodeValue.trim().length > 0,
  );
}

export function localName(node: Element): string {
  return idlUtils.implForWrapper(node).localName;
}

export function nodeValue(node: Node): string | null {
  return idlUtils.implForWrapper(node).nodeValue;
}

export function includeIndex(
  measuring: boolean,
  boundary: unknown,
  position: number,
  emitted: number,
) {
  return rules.dui_dom_index(measuring, Boolean(boundary), position, emitted);
}

// The HTML parser's document mode for a document, or null when jsdom does not expose it.
export function documentParsingMode(document: Document) {
  try {
    const mode = idlUtils.implForWrapper(document)?._mode;
    return mode === "quirks" || mode === "limited-quirks" || mode === "no-quirks" ? mode : null;
  } catch {
    return null;
  }
}

// Grab the native DOM operations once, after the host has created the
// document and before the page can install its own handlers. Use the
// wrappers returned by either document engine without reading them twice.
type Realm = Window & typeof globalThis;

function capture(realm: Realm) {
  function getter<T extends object, K extends keyof T>(prototype: T, key: K) {
    const get = Object.getOwnPropertyDescriptor(prototype, key)?.get;
    if (!get) throw new Error(`Missing DOM getter for ${String(key)}`);
    return (object: object): T[K] => Reflect.apply(get, object, []);
  }
  return {
    elements: realm.Document.prototype.querySelectorAll,
    closest: realm.Element.prototype.closest,
    attribute: realm.Element.prototype.getAttribute,
    owner: getter(realm.Node.prototype, "ownerDocument"),
    base: getter(realm.Node.prototype, "baseURI"),
    text: getter(realm.Node.prototype, "textContent"),
    connected: getter(realm.Node.prototype, "isConnected"),
    namespace: getter(realm.Element.prototype, "namespaceURI"),
    style: getter(realm.HTMLStyleElement.prototype, "sheet"),
    link: getter(realm.HTMLLinkElement.prototype, "sheet"),
    disabled: getter(realm.HTMLStyleElement.prototype, "disabled"),
    sheetOwner: getter(realm.StyleSheet.prototype, "ownerNode"),
    // All rule subclasses in this host inherit the CSSRule serializer.
    ruleText: getter(realm.CSSRule.prototype, "cssText"),
    sheetRules: getter(realm.CSSStyleSheet.prototype, "cssRules"),
    sheetMedia: getter(realm.StyleSheet.prototype, "media"),
    mediaText: getter(realm.MediaList.prototype, "mediaText"),
    sheetDisabled: getter(realm.StyleSheet.prototype, "disabled"),
    sheets: getter(realm.Document.prototype, "styleSheets"),
    adopted: getter(realm.Document.prototype, "adoptedStyleSheets"),
    parent: getter(realm.Node.prototype, "parentElement"),
    previous: getter(realm.Element.prototype, "previousElementSibling"),
  };
}

let native: ReturnType<typeof capture>;
export function bindObservation(realm: Realm) {
  native = capture(realm);
}

export function observedElements(
  document: Document,
  selector: "canvas" | "style, link" | "style",
): NodeListOf<Element> {
  return Reflect.apply(native.elements, document, [selector]);
}

export function observedAttribute(node: Element, name: string): string | null {
  return Reflect.apply(native.attribute, node, [name]);
}

export function observedOwner(node: Element) {
  return native.owner(node);
}

export function observedBase(node: Node | null | undefined): string | undefined {
  return node ? native.base(node) : undefined;
}

export function observedText(node: Element) {
  return native.text(node) ?? "";
}

export function inNoscript(node: Element) {
  return Boolean(Reflect.apply(native.closest, node, ["noscript"]));
}

export function observedSheet(node: Element) {
  if (native.namespace(node) === "http://www.w3.org/1999/xhtml") {
    const sheet = localName(node) === "style" ? native.style(node) : native.link(node);
    if (sheet) return sheet;
  }
  const document = native.owner(node);
  if (document) {
    for (const sheet of native.sheets(document)) {
      if (native.sheetOwner(sheet) === node) return sheet;
    }
  }
  return null;
}

export function observedDisabled(node: Element): boolean {
  return (
    native.namespace(node) === "http://www.w3.org/1999/xhtml" &&
    localName(node) === "style" &&
    native.disabled(node)
  );
}

export function observedRuleText(rule: CSSRule): string {
  return native.ruleText(rule);
}

export function observedRules(sheet: CSSStyleSheet) {
  return native.sheetRules(sheet);
}

export function observedMedia(sheet: StyleSheet) {
  return native.mediaText(native.sheetMedia(sheet));
}

export function observedSheetDisabled(sheet: StyleSheet) {
  return native.sheetDisabled(sheet);
}

export function observedAdopted(document: Document): CSSStyleSheet[] {
  return [...native.adopted(document)];
}

export function observedParent(node: Node) {
  return native.parent(node);
}

export function observedPrevious(node: Element) {
  return native.previous(node);
}

export function canvasProperties(
  node: object,
  getters: { width?: () => number; height?: () => number },
  sizes: WeakMap<object, { width: number; height: number }>,
) {
  const size = sizes.get(node);
  if (size) return { ...size, connected: false };
  const html =
    isElement(node) &&
    native.namespace(node) === "http://www.w3.org/1999/xhtml" &&
    localName(node) === "canvas";
  return {
    width: html && getters.width ? Reflect.apply(getters.width, node, []) : undefined,
    height: html && getters.height ? Reflect.apply(getters.height, node, []) : undefined,
    connected: native.connected(node),
  };
}

export { dom };
