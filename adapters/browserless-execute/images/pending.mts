// Keep the worker's live DOM state and network ledger entries by identity.
// Replacing one source must leave every other consumer attached.
interface ImageState {
  token: number;
  reason: string;
}

interface Facts {
  source: string;
  mode?: string;
  credentials?: string;
  reason: string;
}

type Entry = Facts & { url: string; type: "img" };

export function pendingImages(states: WeakMap<Element, ImageState>, ledger: Entry[]) {
  const requests = new Map<string, { entry: Entry; owners: Set<ImageState> }>();
  const current = new WeakMap<ImageState, string>();
  function waitForImage(element: Element, token: number, url: string, facts: Facts) {
    const state = states.get(element);
    if (!state || state.token !== token) return;
    const key = JSON.stringify([url, facts.source, facts.mode, facts.credentials, facts.reason]);
    let request = requests.get(key);
    if (!request) {
      request = { entry: { url, type: "img", ...facts }, owners: new Set() };
      ledger.push(request.entry);
      requests.set(key, request);
    }
    request.owners.add(state);
    current.set(state, key);
    state.reason = facts.reason;
  }
  function releaseImage(state?: ImageState) {
    if (!state) return;
    const key = current.get(state);
    if (!key) return;
    current.delete(state);
    const request = requests.get(key);
    if (!request || !request.owners.delete(state) || request.owners.size) return;
    requests.delete(key);
    const index = ledger.indexOf(request.entry);
    if (index >= 0) ledger.splice(index, 1);
  }
  return { waitForImage, releaseImage };
}
