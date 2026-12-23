// Synchronous layout of the live document by the host: bounds, frames and the reply.
import { readSync, writeSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import { serializeNode } from '../document/document-tree.mjs';
import { vectorReplacement } from '../document/icon-slots.mjs';
import {
  runtimeAccessibilityNode, runtimeDocumentOwner, runtimeOnlyLeaf, runtimeResourceHint,
} from '../document/runtime-additions.mjs';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { shippedPaths } from '../provenance/elements.mjs';
import { collectStylesheets } from '../style/stylesheets.mjs';

export let deliverySnapshot;

export function snapshotAttributeCount(tree) {
  let count = 0;
  const pending = [tree];
  while (pending.length) {
    const node = pending.pop();
    if (node.kind !== 'element') continue;
    count += Object.keys(node.attributes).length;
    for (const child of node.children) pending.push(child);
  }
  return count;
}
export function liveAttributeCount(doc) {
  const walker = doc.createTreeWalker(doc.documentElement, 1 /* SHOW_ELEMENT */);
  let count = 0;
  for (let node = walker.currentNode; node; node = walker.nextNode()) {
    // serializeNode writes qualified names to a plain object. Namespaced
    // attributes may collide and the prototype setter stores no string.
    const names = new Set(node.getAttributeNames());
    names.delete('__proto__');
    count += names.size;
  }
  return count;
}

// Bound both the source document and the expanded metadata. Repeated paths
// and provenance can dwarf the HTML. Only the pipe representation is compressed.
const snapshotFrameLimit = 1_048_576;
export const snapshotDecodedLimit = 8 * snapshotFrameLimit;
export function snapshotLimit(doc) {
  if (doc.getElementsByTagName('*').length > 16_384) return 'delivery-element-limit';
  const html = doc.documentElement.outerHTML;
  if (html.length > 524_288) return 'delivery-html-limit';
  if (Buffer.byteLength(html) > snapshotFrameLimit) return 'delivery-byte-limit';
}
// A synchronous layout read can precede the mutation observer callback.
// Count the selected live nodes independently here. These partial counts
// only travel on measurement snapshots, never as final mutation evidence.
function liveDocumentCounts(doc) {
  if (!documentScriptsMode) return undefined;
  const counts = { runtimeOnlyLeafCount: 0, runtimeResourceHintCount: 0, runtimeAccessibilityCount: 0, runtimeContainerCount: 0, runtimeIconCount: 0 };
  for (const element of doc.querySelectorAll('*')) {
    if (shippedPaths.has(element)) continue;
    if (vectorReplacement(element) && element.localName === 'svg') counts.runtimeIconCount += 1;
    else if (runtimeOnlyLeaf(element)) counts.runtimeOnlyLeafCount += 1;
    else if (runtimeResourceHint(element)) counts.runtimeResourceHintCount += 1;
    else if (runtimeAccessibilityNode(element)) counts.runtimeAccessibilityCount += 1;
    else if (runtimeDocumentOwner(element)) counts.runtimeContainerCount += 1;
  }
  return counts;
}
export function liveDocumentSnapshot(doc) {
  return { tree: serializeNode(doc.documentElement, false, true),
    stylesheets: collectStylesheets(), settledUrl: window.location.href,
    documentScripts: liveDocumentCounts(doc) };
}
export function rectangleBytes(snapshot) {
  return JSON.stringify({ rectangle: true, targets: [], ...snapshot });
}

export function requestLayoutSnapshot(serialized, delivery) {
  const lengthInBytes = Buffer.byteLength(serialized);
  const reject = () => {
    if (delivery) delivery.pendingReason = 'delivery-byte-limit';
    return null;
  };
  if (lengthInBytes > snapshotDecodedLimit) return reject();
  let bytes = Buffer.from(serialized);
  if (lengthInBytes > snapshotFrameLimit) {
    // A leading NUL cannot begin a JSON object. Include it in the wire cap.
    try {
      const payload = deflateSync(bytes, { level: 1, maxOutputLength: snapshotFrameLimit - 1 });
      bytes = Buffer.concat([Buffer.from([0]), payload]);
    } catch {
      return reject();
    }
  }
  if (delivery) {
    deliverySnapshot = {
      elements: window.document.getElementsByTagName('*').length,
      decodedBytes: lengthInBytes,
      wireBytes: bytes.length,
    };
  }
  const frame = Buffer.allocUnsafe(bytes.length + 4);
  frame.writeUInt32BE(bytes.length);
  bytes.copy(frame, 4);
  for (let offset = 0; offset < frame.length;) {
    const n = writeSync(1, frame, offset, frame.length - offset);
    if (!n) return null;
    offset += n;
  }
  function receive(length) {
    const buffer = Buffer.allocUnsafe(length);
    for (let offset = 0; offset < length;) {
      const n = readSync(0, buffer, offset, length - offset, null);
      if (!n) throw new Error('Layout measurement unavailable');
      offset += n;
    }
    return buffer;
  }
  const length = receive(4).readUInt32BE();
  return length && length <= 262144 ? JSON.parse(receive(length).toString()) : null;
}
