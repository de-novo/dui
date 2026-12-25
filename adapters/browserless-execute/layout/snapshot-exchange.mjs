// Synchronous layout of the live document by the host: bounds, frames and the reply.
import { readSync, writeSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import { serializeNode } from '../document/document-tree.mjs';
import { connectedAdditions } from '../document/document-mutations.mjs';
import { documentScriptsMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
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
export function liveDocumentSnapshot(doc) {
  return { tree: serializeNode(doc.documentElement, false, true),
    stylesheets: collectStylesheets(), settledUrl: window.location.href,
    documentScripts: documentScriptsMode ? { connectedGeneratedCount: connectedAdditions() } : undefined };
}
export function rectangleBytes(snapshot) {
  return JSON.stringify({ rectangle: true, targets: [], ...snapshot });
}

const pause = new Int32Array(new SharedArrayBuffer(4));
/**
 * Moves all of `buffer` with `move`, a synchronous read or write that may do a part. A pipe that
 * does not block refuses a transfer while it is full or empty: the other side needs a moment.
 */
function transfer(buffer, move) {
  for (let offset = 0; offset < buffer.length;) {
    let count;
    try {
      count = move(offset, buffer.length - offset);
    } catch (error) {
      if (error.code !== 'EAGAIN') throw error;
      Atomics.wait(pause, 0, 0, 1);
      continue;
    }
    if (!count) return false;
    offset += count;
  }
  return true;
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
  if (!transfer(frame, (offset, length) => writeSync(1, frame, offset, length))) return null;
  function receive(length) {
    const buffer = Buffer.allocUnsafe(length);
    const complete = transfer(buffer, (offset, rest) => readSync(0, buffer, offset, rest, null));
    if (!complete) throw new Error('Layout measurement unavailable');
    return buffer;
  }
  const length = receive(4).readUInt32BE();
  return length && length <= 262144 ? JSON.parse(receive(length).toString()) : null;
}
