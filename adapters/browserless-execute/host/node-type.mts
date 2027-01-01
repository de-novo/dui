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

export { dom };
