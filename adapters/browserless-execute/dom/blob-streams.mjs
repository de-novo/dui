// `Blob.stream()`, which the DOM engine lacks (File API §3.3.3).
import Blob from 'jsdom/lib/generated/idl/Blob.js';
import idlUtils from 'jsdom/lib/generated/idl/utils.js';
import { define, window } from '../host/sandbox.mjs';

const { ReadableStream } = globalThis;
// The size of the pieces a browser reads.
const CHUNK_BYTES = 65_536;

function stream() {
  if (!Blob.is(this)) throw new window.TypeError("'stream' called on an object that is not a valid instance of Blob.");
  const { _bytes: bytes } = idlUtils.implForWrapper(this);
  let offset = 0;
  return new ReadableStream({
    type: 'bytes',
    pull(controller) {
      if (offset < bytes.byteLength) {
        // A copy: the reader owns the memory of its chunk.
        const chunk = Uint8Array.from(bytes.subarray(offset, offset + CHUNK_BYTES));
        offset += chunk.byteLength;
        controller.enqueue(chunk);
      } else {
        controller.close();
        controller.byobRequest?.respond(0);
      }
    },
  });
}

/** Gives the blobs of one window their stream. */
export function installBlobStreams(target = window) {
  if (!target.Blob.prototype.stream) define('stream', stream, target.Blob.prototype);
}
