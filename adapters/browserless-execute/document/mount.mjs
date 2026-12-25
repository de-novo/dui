// What the application mounted into the shipped body.
import { xpath } from '../dom/xpath.mjs';
import { window } from '../host/sandbox.mjs';
import { provenanceFor, shellElements } from '../provenance/elements.mjs';
import { initialContentEmpty } from './runtime-additions.mjs';
import {
  NON_MARKUP_BODY_TAGS, bodyElementCount, initialBodyElements, initialMeaningfulBodyElements,
  initialMeaningfulChildSet, initialMeaningfulChildren, initialShellMarkupNodeSet,
  initialShellMarkupNodes, removedInitialMeaningfulChildren, removedInitialShellMarkupNodes,
  scriptOnlyContainers, shellExecutableInlineScripts, shellHasInitialMarkup, shellInlineScriptData,
  shellModuleScripts,
} from './shell-content.mjs';

// Those that are gone make room: a page that stays open mounts anew again and again.
const MAX_ADDED_ELEMENTS = 128;
let addedBodyElements = [];
let anyRemoved = false;
let addedBodyElementCount = 0;
let bodyCharacterDataMutations = 0;

/** Whether one more added element can be kept. */
function hasRoom() {
  if (addedBodyElements.length === MAX_ADDED_ELEMENTS && anyRemoved) {
    addedBodyElements = addedBodyElements.filter(({ node }) => node.isConnected);
    anyRemoved = false;
  }
  return addedBodyElements.length < MAX_ADDED_ELEMENTS;
}

function recordMountMutations(records) {
  for (const record of records) {
    if (record.type === 'characterData') {
      if (window.document.body?.contains(record.target)) bodyCharacterDataMutations += 1;
      continue;
    }
    if (record.type !== 'childList') continue;
    if (record.removedNodes.length) anyRemoved = true;
    for (const node of record.removedNodes) {
      if (!node) continue;
      if (initialMeaningfulChildSet.has(node)) {
        removedInitialMeaningfulChildren.add(node);
      } else if (node.nodeType === 1 && shellElements.has(node)) {
        for (const descendant of node.querySelectorAll('*')) {
          if (initialMeaningfulChildSet.has(descendant)) removedInitialMeaningfulChildren.add(descendant);
        }
      }
      if (!initialShellMarkupNodes.length) continue;
      if (initialShellMarkupNodeSet.has(node)) {
        removedInitialShellMarkupNodes.add(node);
      } else if (node.nodeType === 1 && shellElements.has(node)) {
        for (const initialNode of initialShellMarkupNodes) {
          if (node.contains(initialNode)) removedInitialShellMarkupNodes.add(initialNode);
        }
      }
    }
    for (const node of record.addedNodes) {
      if (node?.nodeType !== 1 || !window.document.body?.contains(node)) continue;
      addedBodyElementCount += 1;
      if (hasRoom()) {
        const parent = node.parentElement;
        addedBodyElements.push({
          node,
          parent,
          tag: node.localName,
          xpath: xpath(node),
          parentXpath: parent ? xpath(parent) : null,
          parentWasShell: parent ? shellElements.has(parent) : false,
          directInsertion: record.target === parent,
          parentInitiallyEmpty: parent ? initialContentEmpty.get(parent) === true : false,
          provenance: provenanceFor(node),
        });
      }
    }
  }
}
let mountObserver;
export function installMountObserver() {
  mountObserver = new window.MutationObserver(recordMountMutations);
}

let mountObserving = false;
export function observeMount() {
  if (mountObserving) return;
  mountObserving = true;
  mountObserver.observe(window.document.documentElement, { childList: true, subtree: true, characterData: true });
}
export function mountEvidence() {
  recordMountMutations(mountObserver.takeRecords());
  const survivingShellMarkupNodeCount = initialShellMarkupNodes.filter(
    (node) => window.document.body?.contains(node),
  ).length;
  const removedShellMarkupNodeCount = removedInitialShellMarkupNodes.size;
  const clientMounted = addedBodyElementCount > 0 || bodyCharacterDataMutations > 0;
  const initialShellMarkupReplaced =
    shellHasInitialMarkup
    && survivingShellMarkupNodeCount === 0
    && removedShellMarkupNodeCount > 0
    && addedBodyElementCount > 0;
  return {
    initialBodyElementCount: initialBodyElements,
    initialMeaningfulBodyElementCount: initialMeaningfulBodyElements,
    finalBodyElementCount: bodyElementCount(),
    shellHasInitialMarkup,
    initialShellMarkupNodeCount: initialShellMarkupNodes.length,
    removedShellMarkupNodeCount,
    survivingShellMarkupNodeCount,
    initialShellMarkupReplaced,
    shellHasServerMarkup: shellHasInitialMarkup && !initialShellMarkupReplaced,
    executableInlineScriptCount: shellExecutableInlineScripts,
    inlineScriptDataCount: shellInlineScriptData,
    moduleScriptCount: shellModuleScripts,
    addedBodyElementCount,
    bodyCharacterDataMutations,
    clientMounted,
    addedElements: addedBodyElements.map((entry) => {
      const { node, parent, directInsertion, ...publicEntry } = entry;
      const scriptOnlyMount = directInsertion && scriptOnlyContainers.has(parent) &&
        node.parentElement === parent && window.document.body?.contains(node) &&
        !NON_MARKUP_BODY_TAGS.has(node.localName) &&
        (node.childElementCount > 0 || (node.textContent ?? '').trim() !== '');
      const initialChildren = parent && shellElements.has(parent)
        ? (initialMeaningfulChildren.get(parent) ?? [])
        : [];
      const parentInitialMarkupReplaced =
        initialChildren.length > 0
        && initialChildren.every(
          (child) => removedInitialMeaningfulChildren.has(child) && !parent.contains(child),
        );
      return {
        ...publicEntry,
        ...(scriptOnlyMount ? { parentInitiallyScriptOnly: true } : {}),
        parentInitialMarkupReplaced,
        presentAtSettle: window.document.documentElement.contains(node),
      };
    }),
  };
}
