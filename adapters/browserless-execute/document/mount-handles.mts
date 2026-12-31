// MutationObserver delivers live handles. Preserve them until a caller
// selects a snapshot, including when a framework detaches a mount.
import { xpath } from "../host/paths.mts";
import { hostObserver } from "../host/observers.mts";
import type { HostObserver, HostRecord } from "../host/observers.mts";
import { content, isElement, nodeKind } from "../host/node-type.mts";
import { window } from "../host/sandbox.mjs";
import { provenanceFor, shellElements } from "../provenance/elements.mjs";
import { dom, rectangles, rules } from "../worker-rules.mts";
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
type Mounted = ReturnType<typeof entry>;
/** An element that was gone when a report told of it is only its row there. Its node would keep
 * all that it contains for as long as the page is open. */
let elements: (Mounted | { told: ReturnType<typeof row> })[] = [];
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

function record(records: HostRecord[]) {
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
        elements = elements.filter((one) => "node" in one && one.node.isConnected);
        anyRemoved = false;
        next = action();
      }
      if (next === dom.ADD) elements.push(entry(node, row.target === node.parentElement));
    }
  }
}

let observer: HostObserver;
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
function row({ node, parent, directInsertion, ...facts }: Mounted) {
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
  const children = parent && facts.parentWasShell ? (initialChildren.get(parent) ?? []) : [];
  const removed = children.filter((child) => removedContent.has(child) && !parent?.contains(child));
  return {
    ...facts,
    ...(scriptOnly ? { parentInitiallyScriptOnly: true } : {}),
    parentInitialMarkupReplaced: Boolean(rules.dui_dom_replaced(children.length, removed.length)),
    presentAtSettle: document.documentElement.contains(node),
  };
}
export function mountEvidence() {
  record(observer.takeRecords());
  const surviving = [...initialShell].filter((node) => document.body?.contains(node)).length;
  const texts: Mounted[] = [];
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
  const added = elements.map((one) => ("told" in one ? one.told : row(one)));
  elements = elements.map((one, at) =>
    "node" in one && !one.node.isConnected ? { told: added[at] } : one,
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
    addedElements: [...added, ...texts.map(row)],
  };
}

// The page owns the live document. Rust bounds the source, frame and reply.
// Only the synchronous Node pipe and zlib work with these host buffers.
import { readSync, writeSync } from "node:fs";
import { deflateSync } from "node:zlib";
import { serializeNode } from "./document-tree.mjs";
import { connectedAdditions } from "./mutation-handles.mts";
import { documentScriptsMode } from "../host/options.mts";
import { collectStylesheets } from "../style/stylesheets.mjs";
import type { Box } from "../layout/past-reads.mts";

const code = rectangles.operations;
const reasons: Readonly<Record<number, string>> = rectangles.reasons;
export type Snapshot = ReturnType<typeof liveDocumentSnapshot>;
type Invariance = {
  containedSubtrees?: string[];
  attributesComplete?: boolean;
  animationPreservesLayout?: boolean;
  layoutAttributes?: string[];
  subtreeVisualAttributes?: string[];
  layoutClasses?: string[];
  subtreeVisualClasses?: string[];
};
export type Reply = Record<string, Box> & { _invariance?: Invariance };
export let deliverySnapshot:
  | { elements: number; decodedBytes: number; wireBytes: number }
  | undefined;
export const snapshotDecodedLimit = rectangles.decoded;

type Entry = { kind: string; attributes?: Record<string, string>; children?: Entry[] };
export function snapshotAttributeCount(tree: Snapshot["tree"]) {
  let count = 0;
  const pending: Entry[] = tree ? [tree] : [];
  while (pending.length) {
    const node = pending.pop();
    if (node?.kind !== "element") continue;
    count += Object.keys(node.attributes ?? {}).length;
    for (const child of node.children ?? []) pending.push(child);
  }
  return count;
}
export function liveAttributeCount(doc: Document) {
  const walker = doc.createTreeWalker(doc.documentElement, 1);
  let count = 0;
  for (let node: Node | null = walker.currentNode; node; node = walker.nextNode()) {
    // The serializer uses qualified names as plain object keys. Collisions
    // overwrite and the prototype setter writes no attribute.
    const names = new Set((node as Element).getAttributeNames());
    names.delete("__proto__");
    count += names.size;
  }
  return count;
}
export function snapshotLimit(doc: Document) {
  const count = doc.getElementsByTagName("*").length;
  const elements = rules.dui_layout_source(count, 0, 0);
  if (elements) return reasons[elements];
  const html = doc.documentElement.outerHTML;
  const length = rules.dui_layout_source(count, html.length, 0);
  if (length) return reasons[length];
  return reasons[rules.dui_layout_source(count, html.length, Buffer.byteLength(html))];
}
export function liveDocumentSnapshot(doc: Document) {
  return {
    tree: serializeNode(doc.documentElement, false, true),
    stylesheets: collectStylesheets(),
    settledUrl: window.location.href,
    documentScripts: documentScriptsMode
      ? { connectedGeneratedCount: connectedAdditions() }
      : undefined,
  };
}
export function rectangleBytes(
  snapshot: Snapshot & { rectanglePath?: string; initialIntersection?: boolean },
) {
  return JSON.stringify({ rectangle: true, targets: [], ...snapshot });
}

const pause = new Int32Array(new SharedArrayBuffer(4));
function transfer(buffer: Buffer, move: (offset: number, size: number) => number) {
  for (let offset = 0; offset < buffer.length;) {
    let count;
    try {
      count = move(offset, buffer.length - offset);
    } catch (error) {
      if ((error as NodeJS.ErrnoException)?.code !== "EAGAIN") throw error;
      Atomics.wait(pause, 0, 0, 1);
      continue;
    }
    if (!count) return false;
    offset += count;
  }
  return true;
}

function receive(length: number) {
  const buffer = Buffer.allocUnsafe(length);
  if (!transfer(buffer, (offset, rest) => readSync(0, buffer, offset, rest, null)))
    throw new Error("Layout measurement unavailable");
  return buffer;
}

// dui can send boxes that nobody asked for, also while the page waits for an answer.
let notice: { boxes: Reply | null } | undefined;
export const hasNotice = () => notice !== undefined;
/** The boxes that dui has found since the last call. */
export function takeNotice() {
  const taken = notice;
  notice = undefined;
  return taken;
}

/** Reads one frame whose first bytes may have come already. Undefined after a notice. */
export function readFrame(begun?: Buffer): Reply | null | undefined {
  let rest = begun ?? Buffer.alloc(0);
  const next = (length: number) => {
    const missing = length - rest.length;
    if (missing > 0) rest = Buffer.concat([rest, receive(missing)]);
    const bytes = rest.subarray(0, length);
    rest = rest.subarray(length);
    return bytes;
  };
  let answer: Reply | null | undefined;
  do {
    const word = next(4).readUInt32BE();
    const isNotice = word === rectangles.notice;
    const size = isNotice ? next(4).readUInt32BE() : word;
    const reply = rules.dui_layout_reply(size) ? JSON.parse(next(size).toString()) : null;
    if (isNotice) notice = { boxes: reply };
    else answer = reply;
  } while (rest.length > 0);
  return answer;
}

export function requestLayoutSnapshot(
  serialized: string,
  delivery?: { pendingReason?: string },
): Reply | null {
  const length = Buffer.byteLength(serialized);
  const reject = () => {
    if (delivery) delivery.pendingReason = reasons[code.BYTE_LIMIT];
    return null;
  };
  const action = rules.dui_layout_frame(length);
  if (action === code.BYTE_LIMIT) return reject();
  let bytes = Buffer.from(serialized);
  if (action === code.COMPRESS) {
    try {
      // The leading NUL distinguishes zlib from an ordinary JSON object.
      const payload = deflateSync(bytes, { level: 1, maxOutputLength: rectangles.frame - 1 });
      bytes = Buffer.concat([Buffer.from([0]), payload]);
    } catch {
      return reject();
    }
  }
  if (delivery)
    deliverySnapshot = {
      elements: window.document.getElementsByTagName("*").length,
      decodedBytes: length,
      wireBytes: bytes.length,
    };
  const frame = Buffer.allocUnsafe(bytes.length + 4);
  frame.writeUInt32BE(bytes.length);
  bytes.copy(frame, 4);
  if (!transfer(frame, (offset, rest) => writeSync(1, frame, offset, rest))) return null;
  for (;;) {
    const answer = readFrame();
    if (answer !== undefined) return answer;
  }
}
