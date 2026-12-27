// The serialized document tree with the evidence of each node.
import { popoverSupport } from '../dom/popover-host.mjs';
import { xpath } from '../dom/xpath.mjs';
import { nodeTypeOf } from '../host/node-type.mts';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { dimensionWrites, writesByStyle } from '../layout/dimension-writes.mjs';
import { capturingReadTime, unresolvedMeasurementElements } from '../layout/reads.mjs';
import { snapshotScroll } from '../layout/scroll-state.mjs';
import { elementProvenance, provenanceFor, shippedPaths } from '../provenance/elements.mjs';
import { scriptEffectNames } from '../time/script-animations.mjs';
import { formControlState } from './form-controls.mjs';
import { resetShadowNodeBudget, serializationTimeState, shadowBoundary } from './shadow-trees.mjs';

export function countDocumentElements() {
  let count = 0;
  const visit = (element) => {
    count += 1;
    for (const child of element.children) visit(child);
  };
  for (const child of window.document.documentElement.children) visit(child);
  return count;
}

export function serializeNode(node, insertedByTimer = false, exactTimeState = false, nodePath = xpath(node)) {
  const type = nodeTypeOf(node);
  if (type === 3) {
    return { kind: 'text', value: node.nodeValue ?? '' };
  }
  if (type !== 1) return null;
  const { inserted, timeDependent } = serializationTimeState(node, insertedByTimer, exactTimeState);
  const attrs = {};
  for (const attr of node.attributes) attrs[attr.name] = attr.value;
  // The record of a missing answer is diagnostic, not part of the document.
  // Keep it in settled reports without making the next identical DOM hash differ.
  const measurementReadsForNode = capturingReadTime ? undefined : unresolvedMeasurementElements.get(node);
  if (!capturingReadTime && dimensionWrites.length && attrs.style) {
    const writes = writesByStyle.get(node.style);
    if (writes) for (const row of writes) row.snapshotXpath = nodePath;
  }
  // Index each sibling list once. Rewalking all previous siblings for
  // every child makes wide tables quadratic. Only elements consume ordinals.
  const ordinals = new Map();
  const boundary = shadowBoundary(node, inserted, exactTimeState);
  let emitted = 0;
  return {
    kind: 'element',
    tag: node.localName,
    attributes: attrs,
    control: formControlState(node),
    popover: popoverSupport.serializableState(node),
    scroll: snapshotScroll(node),
    xpath: nodePath,
    shadowBoundary: boundary,
    shippedXpath: shippedPaths.get(node),
    measurement: measurementReadsForNode ? { status: 'unresolved', reads: measurementReadsForNode } : undefined,
    provenance: documentElementProvenance(node),
    timeDependent: timeDependent || undefined,
    scriptEffects: scriptEffectNames(node),
    children: [...node.childNodes].map((child, childIndex) => {
      let serialized;
      if (nodeTypeOf(child) !== 1) {
        serialized = serializeNode(child, inserted, exactTimeState, '');
      } else {
        const tag = child.localName;
        const index = (ordinals.get(tag) ?? 0) + 1;
        ordinals.set(tag, index);
        serialized = serializeNode(child, inserted, exactTimeState, `${nodePath}/${tag}[${index}]`);
      }
      // Ordinary live layout already carries the child order in the array.
      // Preserve gaps, all shadow projection indices and all published evidence.
      if (serialized) {
        if (!capturingReadTime || boundary || childIndex !== emitted) serialized.childIndex = childIndex;
        emitted++;
      }
      return serialized;
    }).filter(Boolean),
  };
}
export function serializeDocumentTree(exactTimeState = false) {
  for (const row of dimensionWrites) delete row.snapshotXpath;
  resetShadowNodeBudget();
  return serializeNode(window.document.documentElement, false, exactTimeState);
}

// An element that a script added has no source of its own in the document. Its place is the nearest
// element around it that the document shipped with, and it is marked as added.
function documentElementProvenance(node) {
  if (!documentScriptsMode || shippedPaths.has(node)) return provenanceFor(node);
  let owner = node.parentElement;
  while (owner && !shippedPaths.has(owner)) owner = owner.parentElement;
  return { label: 'runtime-created', confidence: 'low', runtimeOnly: true,
    mechanism: elementProvenance.get(node)?.mechanism ?? 'markup',
    runtimeOwner: owner ? shippedPaths.get(owner) : undefined };
}
