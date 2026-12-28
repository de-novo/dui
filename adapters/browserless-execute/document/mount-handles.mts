// MutationObserver delivers live handles. Preserve them until a caller
// selects a snapshot, including when a framework detaches a mount.
import { xpath } from "../host/paths.mts";
import { hostObserver } from "../host/observers.mts";
import { content, isElement, nodeKind } from "../host/node-type.mts";
import { window } from "../host/sandbox.mjs";
import { provenanceFor, shellElements } from "../provenance/elements.mjs";
import { dom, rules } from "../worker-rules.mts";
import {
  bodyElements,
  containers,
  initialBodyElements,
  initialChildren,
  initialContent,
  initialMeaningfulBodyElements,
  initialShell,
  shellExecutableInlineScripts,
  shellInlineScriptData,
  shellModuleScripts,
} from "./observations.mts";

const { document } = window;
const removedContent = new WeakSet<Node>();
const removedShell = new Set<Node>();
const shellTexts = new Set<Node>();
let anyRemoved = false;
let addedBodyElementCount = 0;
let bodyCharacterDataMutations = 0;

function entry(node: Node, directInsertion: boolean) {
  const parent = node.parentElement;
  return {
    node,
    parent,
    directInsertion,
    tag: isElement(node) ? node.localName : "#text",
    xpath: isElement(node) ? xpath(node) : null,
    parentXpath: parent ? xpath(parent) : null,
    parentWasShell: Boolean(parent && shellElements.has(parent)),
    parentInitiallyEmpty: Boolean(parent && (containers.get(parent) ?? 0) & dom.EMPTY),
    provenance: isElement(node) ? provenanceFor(node) : null,
  };
}
let elements: ReturnType<typeof entry>[] = [];
function recordRemoval(node: Node) {
  const shell = isElement(node) && shellElements.has(node);
  if (initialContent.has(node)) removedContent.add(node);
  else if (shell) {
    for (const child of node.querySelectorAll("*")) {
      if (initialContent.has(child)) removedContent.add(child);
    }
  }
  if (initialShell.has(node)) removedShell.add(node);
  else if (shell) {
    for (const child of initialShell) if (node.contains(child)) removedShell.add(child);
  }
}

function inShell(node: Node) {
  return Boolean(
    node.parentElement && shellElements.has(node.parentElement) && document.body?.contains(node),
  );
}

function record(records: MutationRecord[]) {
  for (const row of records) {
    if (row.type === "characterData") {
      if (document.body?.contains(row.target)) bodyCharacterDataMutations++;
      if (inShell(row.target)) shellTexts.add(row.target);
    }
    if (row.removedNodes.length) anyRemoved = true;
    for (const node of row.removedNodes) recordRemoval(node);
    for (const node of row.addedNodes) {
      const kind = nodeKind(node);
      const body = Boolean(document.body?.contains(node));
      if (kind === dom.ELEMENT && body) addedBodyElementCount++;
      const action = () =>
        rules.dui_dom_add(kind, body, inShell(node), elements.length, anyRemoved);
      let next = action();
      if (next === dom.TRACK_TEXT) shellTexts.add(node);
      if (next === dom.COMPACT) {
        elements = elements.filter(({ node }) => node.isConnected);
        anyRemoved = false;
        next = action();
      }
      if (next === dom.ADD) elements.push(entry(node, row.target === node.parentElement));
    }
  }
}

let observer: MutationObserver;
export function installMountObserver() {
  observer = hostObserver(window, record);
}
let observing = false;
export function observeMount() {
  if (observing) return;
  observer.observe(document.documentElement, {
    childList: true,
    subtree: true,
    characterData: true,
  });
  observing = true;
}
export function mountEvidence() {
  record(observer.takeRecords());
  const surviving = [...initialShell].filter((node) => document.body?.contains(node)).length;
  const texts: typeof elements = [];
  for (const node of shellTexts) {
    if (!node.isConnected) shellTexts.delete(node);
    else if (
      rules.dui_dom_text(inShell(node), content(node.parentElement), content(node), texts.length)
    ) {
      texts.push(entry(node, true));
    }
  }
  const flags = rules.dui_dom_mount(
    initialShell.size,
    removedShell.size,
    surviving,
    addedBodyElementCount,
    texts.length,
  );
  return {
    initialBodyElementCount: initialBodyElements,
    initialMeaningfulBodyElementCount: initialMeaningfulBodyElements,
    finalBodyElementCount: bodyElements().length,
    shellHasInitialMarkup: initialShell.size > 0,
    initialShellMarkupNodeCount: initialShell.size,
    removedShellMarkupNodeCount: removedShell.size,
    survivingShellMarkupNodeCount: surviving,
    initialShellMarkupReplaced: Boolean(flags & dom.REPLACED),
    shellHasServerMarkup: Boolean(flags & dom.SERVER_MARKUP),
    executableInlineScriptCount: shellExecutableInlineScripts,
    inlineScriptDataCount: shellInlineScriptData,
    moduleScriptCount: shellModuleScripts,
    addedBodyElementCount,
    bodyCharacterDataMutations,
    clientMounted: Boolean(flags & dom.CLIENT_MOUNTED),
    addedElements: [...elements, ...texts].map(({ node, parent, directInsertion, ...row }) => {
      const scriptContainer = Boolean(parent && (containers.get(parent) ?? 0) & dom.SCRIPT_ONLY);
      const scriptOnly = rules.dui_dom_script_mount(
        directInsertion,
        scriptContainer,
        node.parentElement === parent,
        Boolean(document.body?.contains(node)),
        content(node),
        isElement(node) ? node.childElementCount : 0,
        Boolean(node.textContent?.trim()),
      );
      const children = parent && row.parentWasShell ? (initialChildren.get(parent) ?? []) : [];
      const removed = children.filter(
        (child) => removedContent.has(child) && !parent?.contains(child),
      );
      return {
        ...row,
        ...(scriptOnly ? { parentInitiallyScriptOnly: true } : {}),
        parentInitialMarkupReplaced: Boolean(
          rules.dui_dom_replaced(children.length, removed.length),
        ),
        presentAtSettle: document.documentElement.contains(node),
      };
    }),
  };
}
