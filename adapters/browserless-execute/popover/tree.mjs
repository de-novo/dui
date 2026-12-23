// Walks of the node tree, the shadow-including tree and the flat tree.
import { asWrapper } from './state.mjs';

function childNodesOf(node) {
  if (!node) return [];
  if (typeof node._children === 'function') return [...node._children()];
  return [...(node.childNodes ?? [])];
}
export function elementChildren(node) {
  return childNodesOf(node).filter((child) => child.nodeType === 1);
}
export function firstDescendantElement(element, predicate) {
  for (const child of elementChildren(element)) {
    if (predicate(child)) return child;
    const found = firstDescendantElement(child, predicate);
    if (found) return found;
  }
  return null;
}
function shadowIncludingParent(node) {
  const parent = node?.parentNode ?? null;
  if (parent) return parent;
  return node?.nodeType === 11 ? (node.host ?? null) : null;
}
function isShadowIncludingInclusiveAncestor(ancestor, node) {
  for (let current = node; current; current = shadowIncludingParent(current)) {
    if (current === ancestor) return true;
  }
  return false;
}
export function isShadowIncludingInclusiveDescendant(node, ancestor) {
  return isShadowIncludingInclusiveAncestor(ancestor, node);
}
export function isShadowIncludingDescendant(node, ancestor) {
  return node !== ancestor && isShadowIncludingInclusiveDescendant(node, ancestor);
}
export function shadowIncludingAncestors(node) {
  const ancestors = [];
  for (let current = shadowIncludingParent(node); current; current = shadowIncludingParent(current)) {
    ancestors.push(current);
  }
  return ancestors;
}
export function retarget(target, against) {
  let result = asWrapper(target);
  const other = asWrapper(against);
  while (result?.nodeType) {
    const root = result.getRootNode();
    const rootIsShadow = root?.nodeType === 11 && root.host;
    if (!rootIsShadow || (other?.nodeType && isShadowIncludingInclusiveAncestor(root, other))) return result;
    result = root.host;
  }
  return result;
}
function flatTreeParent(node) {
  if (node?.assignedSlot) return node.assignedSlot;
  const parent = node?.parentNode ?? null;
  if (parent?.nodeType === 11 && parent.host) return parent.host;
  return parent;
}
export function isFlatTreeDescendant(node, ancestor) {
  for (let current = flatTreeParent(node); current; current = flatTreeParent(current)) {
    if (current === ancestor) return true;
  }
  return false;
}
