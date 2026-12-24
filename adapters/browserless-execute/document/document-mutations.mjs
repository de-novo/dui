// Mutations of a document that ran its own scripts, each one accounted for.
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { shellElements, shippedPaths } from '../provenance/elements.mjs';
import { timeObserver, timeObserverOptions } from '../time/time-mutations.mjs';
import { generatedInsertions, vectorReplacement, witnessVectors } from './icon-slots.mjs';
import {
  runtimeAccessibilityNode, runtimeDocumentOwner, runtimeOnlyLeaf, runtimeResourceHint,
} from './runtime-additions.mjs';
import { directlyCreatedElement, hasShadowTree } from './shipped-elements.mjs';

const documentScriptMutations = {
  addedElementCount: 0,
  reinsertedElementCount: 0,
  childListMutationCount: 0,
  unprovenMutationCount: 0,
  removedElementCount: 0,
  attributeMutationCount: 0,
  characterDataMutationCount: 0,
  nonShellMutationCount: 0,
  reinsertedGeneratedElementCount: 0,
};
function mutationTargetIsShell(target) {
  const element = target?.nodeType === 1 ? target : target?.parentElement;
  return element ? shellElements.has(element) : false;
}
function countElements(node) {
  if (node?.nodeType !== 1) return 0;
  return 1 + node.querySelectorAll('*').length;
}

let distinctGeneratedCount = 0;
const liveAdditions = new WeakSet();
let witnessedAdditions = 0;
const initialShippedElements = [...window.document.querySelectorAll('*')];

export function documentMutationEvidence() {
  if (!documentScriptsMode) return undefined;
  let connectedGeneratedCount = 0;
  let runtimeOnlyLeafCount = 0;
  let runtimeResourceHintCount = 0;
  let runtimeAccessibilityCount = 0;
  let runtimeIconCount = 0;
  let runtimeContainerCount = 0;
  let shadowHostCount = 0;
  let survivingAdditions = 0;
  for (const element of window.document.querySelectorAll('*')) {
    if (hasShadowTree(element)) shadowHostCount += 1;
    if (!generatedInsertions.has(element)) continue;
    connectedGeneratedCount += 1;
    if (vectorReplacement(element)) {
      if (element.localName === 'svg') runtimeIconCount += 1;
    } else if (runtimeOnlyLeaf(element)) runtimeOnlyLeafCount += 1;
    else if (runtimeResourceHint(element)) runtimeResourceHintCount += 1;
    else if (runtimeAccessibilityNode(element)) runtimeAccessibilityCount += 1;
    else if (runtimeDocumentOwner(element)) runtimeContainerCount += 1;
    else continue;
    if (liveAdditions.has(element)) survivingAdditions += 1;
  }
  return {
    ...documentScriptMutations,
    shadowHostCount,
    unprovenMutationCount: documentScriptMutations.unprovenMutationCount + witnessedAdditions - survivingAdditions,
    detachedShippedElementCount: initialShippedElements.filter((element) => !element.isConnected).length,
    connectedGeneratedCount,
    runtimeOnlyLeafCount,
    runtimeResourceHintCount,
    runtimeAccessibilityCount,
    runtimeContainerCount,
    runtimeIconCount,
    detachedGeneratedCount: distinctGeneratedCount - connectedGeneratedCount,
  };
}

// Selector feature tests may temporarily attach a form grouping element.
// Unlike a plain box, a fieldset can own controls. Only an already-detached
// root and empty, directly created probe boxes can qualify. Do not infer
// safety from a missing final node, an id pattern, or a library name.
function detachedSelectorProbe(element, mutation) {
  if (element.isConnected || element.parentNode !== null ||
      !directlyCreatedElement(element) ||
      (element.attributes.length && (element.attributes.length !== 1 || !element.hasAttribute('id')))) return false;
  if (mutation && (mutation.removedNodes.length ||
      (mutation.type === 'attributes' && mutation.attributeName !== 'id'))) return false;
  // Bound inspection per record even when the entire batch targets one node.
  const child = element.firstChild;
  return !child || (!child.nextSibling &&
    (child instanceof window.HTMLDivElement || child instanceof window.HTMLSpanElement) &&
    directlyCreatedElement(child) && !child.attributes.length && !child.firstChild);
}

function accountedHelper(element, mutation) {
  if (element instanceof window.HTMLFieldSetElement) return detachedSelectorProbe(element, mutation);
  if (mutation && element.parentElement instanceof window.HTMLFieldSetElement &&
      !shippedPaths.has(element.parentElement)) return false;
  if (vectorReplacement(element) || runtimeOnlyLeaf(element) || runtimeResourceHint(element) ||
      runtimeAccessibilityNode(element) || runtimeDocumentOwner(element)) {
    if (!liveAdditions.has(element)) {
      liveAdditions.add(element);
      witnessedAdditions += 1;
    }
    return true;
  }
  if (element instanceof window.HTMLStyleElement) {
    return element.parentElement === window.document.head;
  }
  return !element.isConnected &&
    (element instanceof window.HTMLDivElement || element instanceof window.HTMLSpanElement) &&
    !element.hasAttribute('is');
}
function recordDocumentInsertion(element, recordRoot = false) {
  if (shippedPaths.has(element)) {
    documentScriptMutations.addedElementCount += 1;
    documentScriptMutations.reinsertedElementCount += 1;
    return;
  }
  const firstInsertion = !generatedInsertions.has(element);
  if (firstInsertion || recordRoot) documentScriptMutations.addedElementCount += 1;
  if (firstInsertion) {
    generatedInsertions.add(element);
    distinctGeneratedCount += 1;
  } else if (recordRoot) {
    documentScriptMutations.reinsertedGeneratedElementCount += 1;
  }
  if (firstInsertion && !accountedHelper(element)) documentScriptMutations.unprovenMutationCount += 1;
}
const concealedInsertions = new WeakSet();
function recordConcealedInsertion(element) {
  if (concealedInsertions.has(element)) return;
  concealedInsertions.add(element);
  documentScriptMutations.unprovenMutationCount += 1;
}
// Mutation records are delivered after a whole script task. A root inserted
// empty can therefore already contain a node whose own later insertion record
// is in the same batch. Do not count that subtree through both records. A
// shipped descendant of a generated root, or a first-seen generated descendant
// of a shipped root, has no such record: it changed inside a detached subtree,
// where the observer cannot prove what else changed.
function recordDocumentInsertionDescendant(element, addedRoots, shippedRoot) {
  if (addedRoots.has(element)) return;
  if (shippedPaths.has(element)) {
    if (!shippedRoot) recordConcealedInsertion(element);
  } else if (shippedRoot && !generatedInsertions.has(element)) {
    recordConcealedInsertion(element);
  }
  recordDocumentInsertion(element);
  for (const child of element.children) {
    recordDocumentInsertionDescendant(child, addedRoots, shippedRoot);
  }
}
function recordDocumentInsertionTree(element, addedRoots) {
  recordDocumentInsertion(element, true);
  const shippedRoot = shippedPaths.has(element);
  for (const child of element.children) {
    recordDocumentInsertionDescendant(child, addedRoots, shippedRoot);
  }
}
const documentMutationObserverOptions = {
  childList: true,
  subtree: true,
  characterData: true,
  attributes: true,
};
export let documentScriptObserver;
export function installDocumentMutationObserver() {
  documentScriptObserver = documentScriptsMode
    ? new window.MutationObserver((records) => {
        witnessVectors(records);
        const addedRoots = new Set();
        for (const record of records) {
          for (const node of record.addedNodes) {
            if (node.nodeType === 1) addedRoots.add(node);
          }
        }
        for (const record of records) {
          // Shadow-tree mutations are not light-DOM shipped-markup mutations. The
          // shadow boundary evidence is serialized and validated separately, so
          // counting them here would both reject a valid shadow proof and mix two
          // independent mutation scopes.
          if (mutationTargetInObservedShadowTree(record.target)) continue;
          if (!mutationTargetIsShell(record.target)) {
            documentScriptMutations.nonShellMutationCount += 1;
            const target = record.target.nodeType === 1 ? record.target : record.target.parentElement;
            if (!target || !accountedHelper(target, record)) documentScriptMutations.unprovenMutationCount += 1;
          }
          if (record.type === 'attributes') {
            documentScriptMutations.attributeMutationCount += 1;
          } else if (record.type === 'characterData') {
            documentScriptMutations.characterDataMutationCount += 1;
          } else if (record.type === 'childList') {
            documentScriptMutations.childListMutationCount += 1;
            for (const node of record.addedNodes) {
              if (node.nodeType !== 1) continue;
              recordDocumentInsertionTree(node, addedRoots);
            }
            for (const node of record.removedNodes) documentScriptMutations.removedElementCount += countElements(node);
          }
        }
      })
    : null;
  if (documentScriptObserver) {
    documentScriptObserver.observe(window.document.documentElement, documentMutationObserverOptions);
  }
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
  documentScriptObserver?.observe(root, documentMutationObserverOptions);
}
function mutationTargetInObservedShadowTree(target) {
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
