// What the scripts of a document did to the elements that it shipped with. The executed page is the
// truth; these counts only say where it stopped being the shipped one.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { nodeTypeOf } from '../host/node-type.mts';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { shippedPaths } from '../provenance/elements.mjs';
import { timeObserver, timeObserverOptions } from '../time/time-mutations.mjs';
import { hasShadowTree } from './shadow-trees.mjs';

const counts = {
  addedElementCount: 0,
  reinsertedElementCount: 0,
  childListMutationCount: 0,
  removedElementCount: 0,
  attributeMutationCount: 0,
  characterDataMutationCount: 0,
};
const seenAdded = new WeakSet();
let distinctAdded = 0;
const initialShippedElements = [...window.document.querySelectorAll('*')];

function countElements(node) {
  if (nodeTypeOf(node) !== 1) return 0;
  return 1 + node.querySelectorAll('*').length;
}

/** How many elements of the document a script added to those that it shipped with. */
export function connectedAdditions() {
  let count = 0;
  for (const element of window.document.querySelectorAll('*')) {
    if (!shippedPaths.has(element)) count += 1;
  }
  return count;
}

export function documentMutationEvidence() {
  if (!documentScriptsMode) return undefined;
  let shadowHostCount = 0;
  let connectedSeen = 0;
  for (const element of window.document.querySelectorAll('*')) {
    if (hasShadowTree(element)) shadowHostCount += 1;
    if (seenAdded.has(element)) connectedSeen += 1;
  }
  return {
    ...counts,
    shadowHostCount,
    detachedShippedElementCount: initialShippedElements.filter((element) => !element.isConnected).length,
    connectedGeneratedCount: connectedAdditions(),
    detachedGeneratedCount: distinctAdded - connectedSeen,
  };
}

function recordInsertion(element) {
  if (shippedPaths.has(element)) {
    counts.addedElementCount += 1;
    counts.reinsertedElementCount += 1;
  } else if (!seenAdded.has(element)) {
    counts.addedElementCount += 1;
    seenAdded.add(element);
    distinctAdded += 1;
  }
}
// Mutation records are delivered after a whole script task. A root inserted empty can therefore
// already contain a node whose own later insertion record is in the same batch. Do not count that
// subtree through both records.
function recordInsertionTree(element, addedRoots) {
  recordInsertion(element);
  for (const child of element.children) {
    if (!addedRoots.has(child)) recordInsertionTree(child, addedRoots);
  }
}
const observerOptions = {
  childList: true,
  subtree: true,
  characterData: true,
  attributes: true,
};
function recordMutations(records) {
  const addedRoots = new Set();
  for (const record of records) {
    for (const node of record.addedNodes) {
      if (nodeTypeOf(node) === 1) addedRoots.add(node);
    }
  }
  for (const record of records) {
    // The evidence of a shadow root is serialized and checked for itself.
    if (inObservedShadowTree(record.target)) continue;
    if (record.type === 'attributes') {
      counts.attributeMutationCount += 1;
    } else if (record.type === 'characterData') {
      counts.characterDataMutationCount += 1;
    } else if (record.type === 'childList') {
      counts.childListMutationCount += 1;
      for (const node of record.addedNodes) {
        if (addedRoots.has(node)) recordInsertionTree(node, addedRoots);
      }
      for (const node of record.removedNodes) counts.removedElementCount += countElements(node);
    }
  }
}
export let documentScriptObserver;
export function installDocumentMutationObserver() {
  if (!documentScriptsMode) return;
  documentScriptObserver = new window.MutationObserver(recordMutations);
  documentScriptObserver.observe(window.document.documentElement, observerOptions);
}

// Mutation observers do not follow a shadow boundary by themselves. Register each
// root when it is created so timer mutations inside the tree carry the same
// time-dependent evidence as light-DOM mutations and static documents cannot
// silently borrow their pre-mutation source evidence.
const observedShadowRoots = new WeakSet();
function observeShadowRootEvidence(root) {
  if (!root || observedShadowRoots.has(root)) return;
  observedShadowRoots.add(root);
  timeObserver.observe(root, timeObserverOptions);
  documentScriptObserver?.observe(root, observerOptions);
}
function inObservedShadowTree(target) {
  if (!target) return false;
  if (observedShadowRoots.has(target)) return true;
  const root = typeof target.getRootNode === 'function' ? target.getRootNode() : null;
  return !!root && observedShadowRoots.has(root);
}
export function installShadowRootObservation() {
  const originalAttachShadow = window.Element.prototype.attachShadow;
  if (originalAttachShadow) {
    window.Element.prototype.attachShadow = function attachShadow(init) {
      const root = originalAttachShadow.call(this, init);
      observeShadowRootEvidence(root);
      return root;
    };
    for (const element of window.document.querySelectorAll('*')) {
      const impl = idlUtils.implForWrapper(element)?._shadowRoot;
      if (impl) observeShadowRootEvidence(idlUtils.wrapperForImpl(impl));
    }
  }
}
