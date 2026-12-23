// Generated vectors bound to the exact slot of a removed empty icon placeholder.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { window } from '../host/sandbox.mjs';
import { elementProvenance, shippedPaths } from '../provenance/elements.mjs';
import { hasShadowTree } from './shipped-elements.mjs';

// Bind a generated decorative vector to the exact slot of a removed
// empty inline placeholder. Never transfer the placeholder's identity.
export const iconSlots = new WeakMap();
export const iconSiblings = new WeakMap();
const vectorWitnesses = new WeakMap();
const vectorNamespace = 'http://www.w3.org/2000/svg';
export function emptyIconSlot(node) {
  return node instanceof window.HTMLElement && ['i', 'span'].includes(node.localName) &&
    !node.firstChild && !hasShadowTree(node) && node.attributes.length === 1 &&
    !!node.getAttribute('class')?.trim() && idlUtils.implForWrapper(node)?._isValue == null;
}
function newVectorNode(node, name) {
  return node?.namespaceURI === vectorNamespace && node.localName === name &&
    node.ownerDocument === window.document && !shippedPaths.has(node) &&
    elementProvenance.get(node)?.mechanism === 'createElementNS' && !hasShadowTree(node);
}
function vectorAtSlot(slot) {
  const { parent, old, before } = slot;
  if (old.parentNode || !emptyIconSlot(old) || !parent.isConnected || hasShadowTree(parent) ||
      parent.childNodes.length > 256) return;
  let i = 0, svg;
  for (const node of parent.childNodes) {
    if (node.nodeType === 8) continue;
    const pair = before[i++];
    if (!pair) return;
    if (pair[0] === old) svg = node;
    else if (pair[0] !== node || pair[1] !== node.nodeValue) return;
  }
  if (i !== before.length || !newVectorNode(svg, 'svg') || svg.childNodes.length !== 1 ||
      !newVectorNode(svg.firstChild, 'path') || svg.firstChild.firstChild) return;
  return svg;
}
export function witnessVectors(records) {
  const added = new Set();
  for (const r of records) for (const node of r.addedNodes) {
    if (newVectorNode(node, 'svg') && !generatedInsertions.has(node) && node.parentElement === r.target)
      added.add(node);
  }
  if (!added.size) return;
  for (const r of records) for (const node of r.removedNodes) {
    const slot = iconSlots.get(node);
    if (!slot || r.target !== slot.parent) continue;
    const svg = vectorAtSlot(slot);
    if (!svg || !added.delete(svg)) continue;
    const witness = { slot, svg, path: svg.firstChild };
    vectorWitnesses.set(svg, witness);
    vectorWitnesses.set(svg.firstChild, witness);
  }
}
export function vectorReplacement(node) {
  const w = vectorWitnesses.get(node);
  if (!w || vectorAtSlot(w.slot) !== w.svg || w.svg.firstChild !== w.path) return;
  return shippedPaths.get(w.slot.old);
}

// Mutation addition records name only their roots. Account descendants by
// object identity; only a reference held since parsing can prove that the
// inserted element came from the shell.
export const generatedInsertions = new WeakSet();
