// Keep live realm objects in weak maps. Rust owns the document stack, ordered
// by numeric identity. Only current top-layer entries need strong references.
// @ts-expect-error jsdom does not publish wrapper utilities.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { isElement, observedAttribute } from "../host/node-type.mts";
import { rules, putUnits, popoverModes } from "../worker-rules.mts";
export type Realm = Window & typeof globalThis;
export interface Host {
  window: Realm;
  enqueueTask(callback: () => void): number;
  cancelTask(id: number): unknown;
  markVisibilityChanged(): void;
}
export type Define = (name: string, value: unknown) => void;
interface PopoverState {
  id: number;
  readonly showing: boolean;
  previous: Element | null;
  source: Element | null;
  toggle: { task: number; state: number } | null;
}
interface Layer {
  doc: number;
  nodes: Map<number, HTMLElement>;
}
const elements = new WeakMap<HTMLElement, PopoverState>();
const documents = new WeakMap<Document, Layer>();
let next = 1;
export function asWrapper<T>(node: T): T {
  return node ? (idlUtils.tryWrapperForImpl(node) ?? node) : node;
}
export function isHtmlElement(node: unknown): node is HTMLElement {
  return isElement(node) && node.namespaceURI === "http://www.w3.org/1999/xhtml";
}
export function elementState(element: HTMLElement): PopoverState {
  element = asWrapper(element);
  let state = elements.get(element);
  if (!state) {
    state = {
      id: next++,
      get showing(): boolean {
        return !!rules.dui_popover_visible(documentState(element.ownerDocument).doc, this.id);
      },
      previous: null,
      source: null,
      toggle: null,
    };
    elements.set(element, state);
  }
  return state;
}
export function documentState(document: Document): Layer {
  document = asWrapper(document);
  let layer = documents.get(document);
  if (!layer) {
    layer = { doc: rules.dui_popover_document(), nodes: new Map() };
    documents.set(document, layer);
  }
  return layer;
}
export function mode(element: unknown) {
  const node = asWrapper(element);
  if (!isHtmlElement(node)) return 0;
  const attr = observedAttribute(node, "popover");
  if (attr === null) return 0;
  putUnits(attr);
  return rules.dui_popover_mode();
}
export function popoverAttributeState(element: unknown) {
  return popoverModes[mode(element)];
}
export function popoverOpen(element: unknown) {
  const node = asWrapper(element);
  return isHtmlElement(node) && mode(node) !== 0 && elementState(node).showing;
}
export function implementation(node: Element): {
  _isModal?: boolean;
  _invalidateSelectorState?(): void;
} {
  return idlUtils.tryImplForWrapper(node);
}
