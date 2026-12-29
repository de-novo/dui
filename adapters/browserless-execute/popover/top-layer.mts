import { documentState, elementState } from "./state.mts";
import { rules, popover as p } from "../worker-rules.mts";
import { isFlatTreeDescendant } from "./tree.mts";

// Copy the handles before following a node or invoking application code.
// A reentrant call may replace the shared Wasm snapshot at any point.
export function stack(document: Document, mode: number = p.NONE, until: HTMLElement | null = null) {
  const { doc, nodes } = documentState(document);
  const count = rules.dui_popover_stack(doc, mode, until ? elementState(until).id : 0);
  const ids = new Uint32Array(rules.memory.buffer, rules.dui_popover_ids(), count);
  return Array.from(ids, (id) => nodes.get(id)!);
}
export function topmostPopoverAncestor(element: HTMLElement, source: Element | null) {
  let ancestor: HTMLElement | null = null;
  for (const node of stack(element.ownerDocument)) {
    if (isFlatTreeDescendant(element, node) || (source && isFlatTreeDescendant(source, node)))
      ancestor = node;
  }
  return ancestor;
}
export function add(element: HTMLElement, mode: number, ancestor: number) {
  const layer = documentState(element.ownerDocument);
  const { id } = elementState(element);
  layer.nodes.set(id, element);
  rules.dui_popover_layer(layer.doc, p.ADD, id, mode, ancestor);
}
export function remove(document: Document, element: HTMLElement, defer: boolean) {
  const { nodes, doc } = documentState(document);
  const { id } = elementState(element);
  rules.dui_popover_layer(doc, defer ? p.DEFER : p.REMOVE, id, 0, 0);
  nodes.delete(id);
}
export function flush(document: Document) {
  rules.dui_popover_layer(documentState(document).doc, p.FLUSH, 0, 0, 0);
}
