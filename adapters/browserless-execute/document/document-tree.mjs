// The serialized document tree with the evidence of each node.
import { popoverSupport } from '../dom/popover-host.mjs';
import { childPaths, xpath } from '../host/paths.mts';
import { dom, includeIndex, localName, nodeKind, nodeValue } from '../host/node-type.mts';
import { attributeValues } from '../host/attributes.mts';
import { documentScriptsMode } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { dimensionWrites, writesByStyle } from './mutation-handles.mts';
import { capturingReadTime, unresolvedMeasurementElements } from '../layout/past-reads.mts';
import { formControlState, snapshotScroll } from './control-handles.mts';
import { elementProvenance, markerBelow, markerEvidence, provenanceFor, shippedPaths } from '../provenance/elements.mjs';
import { scriptEffectNames } from '../time/opacity.mts';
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

/** `above` is the source marker that the parent of the node stands under. The walk hands it down. */
export function serializeNode(node, insertedByTimer = false, exactTimeState = false, nodePath = xpath(node),
  above = node.parentElement && markerEvidence(node.parentElement)) {
  const type = nodeKind(node);
  if (type === dom.TEXT) {
    return { kind: 'text', value: nodeValue(node) ?? '' };
  }
  if (type !== dom.ELEMENT) return null;
  const { inserted, timeDependent } = serializationTimeState(node, insertedByTimer, exactTimeState);
  const attrs = attributeValues(node);
  const marker = markerBelow(attrs, above);
  // The record of a missing answer is diagnostic, not part of the document.
  // Keep it in settled reports without making the next identical DOM hash differ.
  const measurementReadsForNode = capturingReadTime ? undefined : unresolvedMeasurementElements.get(node);
  if (!capturingReadTime && dimensionWrites.length && attrs.style) {
    const writes = writesByStyle.get(node.style);
    if (writes) for (const row of writes) row.snapshotXpath = nodePath;
  }
  const boundary = shadowBoundary(node, inserted, exactTimeState);
  let emitted = 0;
  return {
    kind: 'element',
    tag: localName(node),
    attributes: attrs,
    control: formControlState(node),
    popover: popoverSupport.serializableState(node),
    scroll: snapshotScroll(node),
    xpath: nodePath,
    shadowBoundary: boundary,
    shippedXpath: shippedPaths.get(node),
    measurement: measurementReadsForNode ? { status: 'unresolved', reads: measurementReadsForNode } : undefined,
    provenance: documentElementProvenance(node, marker),
    timeDependent: timeDependent || undefined,
    scriptEffects: scriptEffectNames(node),
    children: childPaths(node, nodePath).map(({ child, path }, childIndex) => {
      const serialized = serializeNode(child, inserted, exactTimeState, path, marker);
      // Ordinary live layout already carries the child order in the array.
      // Preserve gaps, all shadow projection indices and all published evidence.
      if (serialized) {
        if (includeIndex(capturingReadTime, boundary, childIndex, emitted)) serialized.childIndex = childIndex;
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
function documentElementProvenance(node, marker) {
  if (!documentScriptsMode || shippedPaths.has(node)) return provenanceFor(node, marker);
  let owner = node.parentElement;
  while (owner && !shippedPaths.has(owner)) owner = owner.parentElement;
  return { label: 'runtime-created', confidence: 'low', runtimeOnly: true,
    mechanism: elementProvenance.get(node)?.mechanism ?? 'markup',
    runtimeOwner: owner ? shippedPaths.get(owner) : undefined };
}
