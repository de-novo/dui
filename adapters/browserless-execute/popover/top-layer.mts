import { documentState, elementState } from "./state.mts";
import { rules, popover as p } from "../worker-rules.mts";
import { isFlatTreeDescendant } from "./tree.mts";

// Copy the handles before following a node or invoking application code.
// A reentrant call may replace the shared Wasm snapshot at any point.
function snapshot(nodes: Map<number, HTMLElement>, count: number) {
  const ids = new Uint32Array(rules.memory.buffer, rules.dui_popover_ids(), count);
  return Array.from(ids, (id) => nodes.get(id)!);
}
export function sweep(document: Document, until: number, second: boolean) {
  const { doc, nodes } = documentState(document);
  return snapshot(nodes, rules.dui_popover_sweep(doc, until, second));
}
export function topmostPopoverAncestor(element: HTMLElement, source: Element | null) {
  let ancestor: HTMLElement | null = null;
  const { doc, nodes } = documentState(element.ownerDocument);
  for (const node of snapshot(nodes, rules.dui_popover_stack(doc, p.NONE, 0))) {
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
