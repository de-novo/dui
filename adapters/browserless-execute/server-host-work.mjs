// Whether threads of this process still work for the server entry, such as a file read. When
// that ends depends on the machine, so virtual time stands still until it did.
import { createHook } from 'node:async_hooks';

const requests = new Set();
let promised = 0;

// A codec of `node:zlib` lives longer than its work: each asynchronous write is a request,
// which ends when the codec calls back. The classes of the codecs are not public, so each
// is found by its first object.
const codecClasses = new WeakSet();
function watchCodec(codec) {
  const prototype = Object.getPrototypeOf(codec);
  if (codecClasses.has(prototype)) return;
  codecClasses.add(prototype);
  const { write } = prototype;
  prototype.write = function trackedWrite(...args) {
    requests.add(this.getAsyncId());
    return Reflect.apply(write, this, args);
  };
}

export function watchHostWork() {
  createHook({
    trackPromises: false,
    init(id, type, _trigger, resource) {
      if (type.startsWith('FSREQ') || type.endsWith('REQUEST')) requests.add(id);
      else if (type === 'ZLIB') watchCodec(resource);
    },
    // The callback of a codec can start its next write.
    before(id) { requests.delete(id); },
    destroy(id) { requests.delete(id); },
  }).enable();
}

/** Counts work that Node 26 shows to no hook: the operations of `fs.promises`. */
export async function trackHostWork(promise) {
  promised += 1;
  try {
    return await promise;
  } finally {
    promised -= 1;
  }
}

export const hostIsWorking = () => requests.size > 0 || promised > 0;
