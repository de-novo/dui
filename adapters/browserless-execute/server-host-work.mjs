// Whether threads of this process still work for the server entry, such as a file read. When
// that ends depends on the machine, so virtual time stands still until it did.
import { createHook } from 'node:async_hooks';

const requests = new Set();
let promised = 0;

export function watchHostWork() {
  createHook({
    trackPromises: false,
    init(id, type) {
      if (type.startsWith('FSREQ') || type.endsWith('REQUEST')) requests.add(id);
    },
    after(id) { requests.delete(id); },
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
