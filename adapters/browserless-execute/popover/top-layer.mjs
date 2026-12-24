// The top layer of a document and the popovers that show in it.
import { documentState, elementState, isHtmlElement } from './state.mjs';
import { isFlatTreeDescendant } from './tree.mjs';

export function showingPopoverList(document, mode) {
  return documentState(document).topLayer.filter((element) => {
    const state = elementState(element);
    return isHtmlElement(element) && state.openedInPopoverMode === mode && state.visibility === 'showing';
  });
}
export function topmostAutoOrHintPopover(document) {
  const hint = showingPopoverList(document, 'hint');
  if (hint.length) return hint.at(-1);
  const auto = showingPopoverList(document, 'auto');
  return auto.length ? auto.at(-1) : null;
}
export function removeImmediately(document, element) {
  const state = documentState(document);
  state.topLayer = state.topLayer.filter((entry) => entry !== element);
  state.pendingTopLayerRemoval = state.pendingTopLayerRemoval.filter((entry) => entry !== element);
}
export function addToTopLayer(document, element) {
  const state = documentState(document);
  if (state.topLayer.includes(element)) removeImmediately(document, element);
  state.topLayer.push(element);
}
export function requestTopLayerRemoval(document, element) {
  const state = documentState(document);
  if (!state.topLayer.includes(element) || state.pendingTopLayerRemoval.includes(element)) return;
  state.pendingTopLayerRemoval.push(element);
}
export function processTopLayerRemovals(document) {
  const state = documentState(document);
  for (const element of state.pendingTopLayerRemoval) removeImmediately(document, element);
}
export function topmostPopoverAncestor(newPopover, source) {
  const document = newPopover.ownerDocument;
  const combined = [
    ...showingPopoverList(document, 'auto'),
    ...showingPopoverList(document, 'hint'),
  ];
  let popoverAncestorIndex = -1;
  let sourceAncestorIndex = -1;
  combined.forEach((popover, index) => {
    if (isFlatTreeDescendant(newPopover, popover)) popoverAncestorIndex = index;
    if (source && isFlatTreeDescendant(source, popover)) sourceAncestorIndex = index;
  });
  const ancestorIndex = Math.max(popoverAncestorIndex, sourceAncestorIndex);
  return ancestorIndex === -1 ? null : combined[ancestorIndex];
}
