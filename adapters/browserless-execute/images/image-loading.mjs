// The load state of img elements, from the request to the load event.
import { hostObserver } from '../host/observers.mts';
import path from 'node:path';
import { imageResponseDecision } from '../remote-rules.mjs';
import { assetPrefix, readArtifact, rootReal, servedContentType } from '../host/artifacts.mjs';
import { isElement } from '../host/node-type.mts';
import { missingBrowserApis, window } from '../host/sandbox.mjs';
import { computeIntersection } from '../layout/intersection-options.mts';
import { network } from '../network/ledger.mts';
import { elementRequestFacts, ineligibleRemoteRequestReason } from '../network/request-facts.mts';
import { answerDeclaredResource } from '../network/responses.mts';
import {
  absoluteRequestUrl, documentBaseUrl, executedOrigin, remoteResourceEntry, resolveLocal,
  resourceEntry,
} from '../network/served-resources.mts';
import { noteStyleInputChange } from '../time/instant-host.mts';
import { scheduleVirtual } from '../time/timer-arguments.mts';
import { rules } from '../worker-rules.mts';
import { inspectImage, selectImageSource } from './image-handles.mts';
import { missingFile } from './missing-files.mts';
import { pendingImages } from './pending.mts';

const imageStates = new WeakMap();
export const trackedImages = new Set();
const imageNetworkLedger = new Set();
function imageEvidenceState(element) {
  return imageStates.get(element) ?? { status: 'pending', intersection: 'unknown', reason: 'not-requested' };
}
// The window whose document an image belongs to; a frame has one of its own.
const windowOf = (element) => element.ownerDocument.defaultView ?? window;
// The address `src` names in the document of the image, which for a frame is not the one of the page.
function resolvedImageUrl(element, src) {
  if (!src) return undefined;
  const bases = windowOf(element) === window ? [] : [element.baseURI];
  for (const base of [...bases, documentBaseUrl()]) {
    try { return new URL(src, base).href; } catch { /* A blank frame resolves against its page. */ }
  }
  return undefined;
}
// The URL a loaded image was fetched from, resolved against the document base URL (which
// honours `<base href>`) as a browser resolves `src`.
function loadedImageUrl(element, state) {
  if (state.status !== 'loaded') return undefined;
  return state.currentSrc || resolvedImageUrl(element, state.src);
}
function imageComplete(state) {
  return (!state.src && !state.srcset) || state.status === 'loaded' || state.status === 'failed';
}
export function serializedImageEvidence(element) {
  const state = imageEvidenceState(element);
  return {
    src: state.src,
    url: loadedImageUrl(element, state),
    ...(assetPrefix ? { assetPrefix, servedPath: state.servedPath } : {}),
    srcset: state.srcset,
    loading: state.loading,
    status: state.status,
    intersection: state.intersection,
    reason: state.reason,
    connected: element.isConnected,
    complete: imageComplete(state),
    currentSrc: state.currentSrc ?? '',
    naturalWidth: state.status === 'loaded' ? state.width : 0,
    naturalHeight: state.status === 'loaded' ? state.height : 0,
    ...(state.status === 'loaded' && state.orientation ? { orientation: state.orientation } : {}),
  };
}
function noteImageNetwork(status, url, extra = {}) {
  const key = `${status}\0${url}\0${extra.source ?? ''}`;
  if (imageNetworkLedger.has(key)) return;
  imageNetworkLedger.add(key);
  network[status].push({ url, type: 'img', ...extra });
}

const { waitForImage, releaseImage } = pendingImages(imageStates, network.pending);

function imageBytesFromDataUrl(src) {
  if (!src.startsWith('data:image/')) return null;
  const comma = src.indexOf(',');
  if (comma < 0) return null;
  const metadata = src.slice(5, comma);
  const body = src.slice(comma + 1);
  try {
    return {
      bytes: metadata.includes(';base64') ? Buffer.from(body, 'base64') : Buffer.from(decodeURIComponent(body), 'utf8'),
      contentType: metadata.split(';')[0] || 'application/octet-stream',
    };
  } catch {
    return null;
  }
}
function imageEncodingError(view) {
  try {
    return new view.DOMException('The image could not be decoded.', 'EncodingError');
  } catch {
    const error = new Error('The image could not be decoded.');
    error.name = 'EncodingError';
    return error;
  }
}
function rejectImageDecodeWaiters(state) {
  const waiters = state?.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => waiter.reject(imageEncodingError(state.view)), 0, [], false);
  }
}
function settleImageDecodeWaiters(state, loaded) {
  const waiters = state.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => {
      if (loaded) waiter.resolve();
      else waiter.reject(imageEncodingError(state.view));
    }, 0, [], false);
  }
}
function decodeImage() {
  const element = this;
  const view = windowOf(element);
  return new view.Promise((resolve, reject) => {
    queueMicrotask(() => {
      const state = imageStates.get(element);
      if (!state || (!state.src && !state.srcset) || state.status === 'failed') {
        scheduleVirtual(() => reject(imageEncodingError(view)), 0, [], false);
        return;
      }
      if (state.status === 'loaded') {
        scheduleVirtual(() => resolve(), 0, [], false);
        return;
      }
      state.decodeWaiters.push({ resolve, reject });
    });
  });
}
function settleImage(element, token, outcome) {
  const state = imageStates.get(element);
  if (!state || state.token !== token) return;
  if (outcome.loaded) {
    state.status = 'loaded';
    state.servedPath = outcome.servedPath;
    state.width = outcome.dimensions?.width ?? 0;
    state.height = outcome.dimensions?.height ?? 0;
    state.orientation = outcome.dimensions?.orientation;
    state.reason = outcome.dimensions ? 'loaded' : 'loaded-dimensions-unknown';
    element.dispatchEvent(new state.view.Event('load'));
    settleImageDecodeWaiters(state, true);
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new state.view.Event('error'));
    settleImageDecodeWaiters(state, false);
  }
}
function requestImage(element, src, token, density) {
  if (src.startsWith('blob:')) {
    waitForImage(element, token, src, { source: 'unavailable', reason: 'blob URL unavailable for images' });
    return;
  }
  const declaredExact = resourceEntry(src);
  const declared = answerDeclaredResource(src);
  const local = resolveLocal(src, false, 'image');
  const data = imageBytesFromDataUrl(src);
  let outcome = null;
  if (declared.failed) {
    noteImageNetwork('failed', src, { source: 'declared' });
    outcome = { failed: true, reason: 'declared-failure' };
  } else if (data) {
    noteImageNetwork('answered', src.slice(0, 128), { source: 'data-url' });
    outcome = inspectImage(data.bytes, data.contentType, density);
  } else if (declared.response) {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else if (local) {
    try {
      const bytes = readArtifact(local);
      noteImageNetwork('answered', src, { source: 'local-file', file: local });
      const type = servedContentType(local);
      outcome = inspectImage(bytes, type, density, true);
      if (outcome.loaded && assetPrefix) outcome.servedPath = '/' + path.relative(rootReal, local).split(path.sep).join('/');
    } catch {
      outcome = { failed: true, reason: 'local-file-unreadable' };
    }
  } else if (declaredExact === 'loaded') {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else {
    const absolute = absoluteRequestUrl(src);
    const fact = elementRequestFacts(element, 'img');
    const ineligible = absolute ? ineligibleRemoteRequestReason(fact, absolute) : 'the request URL is invalid';
    const remote = absolute && !ineligible ? remoteResourceEntry(absolute) : undefined;
    const missing = remote || declaredExact === 'unknown' ? null : missingFile(src, absolute, fact);
    if (remote) {
      const decision = imageResponseDecision(remote, absolute, {
        initiator: 'img',
        mode: fact.mode,
        credentialsMode: fact.credentials,
        origin: executedOrigin(),
      });
      if (decision.outcome === 'accepted') {
        noteImageNetwork('answered', absolute, { source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = inspectImage(decision.bytes, decision.contentType, density);
      } else if (decision.outcome === 'refused') {
        noteImageNetwork('failed', absolute, { source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = { failed: true, reason: decision.reason };
      } else {
        waitForImage(element, token, absolute, { source: 'remote-resource', ...fact, reason: decision.reason });
        return;
      }
    } else if (missing?.fails) {
      noteImageNetwork('failed', absolute, { source: 'unavailable', ...fact, reason: missing.reason });
      outcome = { failed: true, reason: missing.reason };
    } else {
      const reason = missing?.reason ?? ineligible ?? (declaredExact === 'unknown' ? 'declared resource availability is unknown' : 'no recorded remote response');
      waitForImage(element, token, absolute ?? src, {
        source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable',
        ...fact,
        reason,
      });
      return;
    }
  }
  scheduleVirtual(() => settleImage(element, token, outcome), 0, [], false);
}
function startImageRequest(element, state) {
  if (state.requestStarted) return;
  const selection = selectImageSource(element, state);
  if (selection.status === 'unknown') {
    state.reason = 'srcset-selection-unknown';
    return;
  }
  state.requestStarted = true;
  state.lazyWaiting = false;
  if (selection.status === 'missing') {
    state.currentSrc = '';
    scheduleVirtual(() => settleImage(element, state.token, { failed: true, reason: 'no-image-source' }), 0, [], false);
    return;
  }
  state.currentSrc = resolvedImageUrl(element, selection.url) ?? '';
  requestImage(element, state.view === window ? selection.url : state.currentSrc, state.token, selection.density);
}
function reconsiderLazyImage(element, atRest = false) {
  const state = imageStates.get(element);
  if (!state?.lazyWaiting) return;
  if (!element.isConnected) {
    state.intersection = 'not-intersecting';
    state.reason = 'not-connected';
    return;
  }
  if (state.view !== window) {
    // No layout of a frame says whether the image is near the viewport.
    state.reason = 'intersection-unknown';
    return;
  }
  const intersection = computeIntersection(element, null, '0px', 'lazy-image');
  state.intersection = intersection.status;
  const inView = intersection.status === 'intersecting';
  if (!rules.dui_image_lazy_loads(inView, !!intersection.targetRect?.displayNone, atRest)) {
    state.reason = intersection.status === 'unknown' ? 'intersection-unknown' : 'outside-viewport';
    return;
  }
  state.reason = 'pending';
  startImageRequest(element, state);
}
/** Loads the images that still wait for a scroll of the page. */
export function loadWaitingImages() {
  for (const element of trackedImages) reconsiderLazyImage(element, true);
}
function queueImageUpdate(element, state) {
  queueMicrotask(() => {
    const current = imageStates.get(element);
    if (!current || current.token !== state.token) return;
    if (state.lazyWaiting) reconsiderLazyImage(element);
    else startImageRequest(element, state);
  });
}
function imageUpdateInput(element) {
  return {
    src: element.getAttribute('src') ?? '',
    srcset: element.getAttribute('srcset') ?? '',
    sizes: element.getAttribute('sizes') ?? '',
    crossorigin: element.getAttribute('crossorigin') ?? '',
    referrerpolicy: element.getAttribute('referrerpolicy') ?? '',
    loading: (element.getAttribute('loading') ?? '').toLowerCase(),
  };
}
function sameImageUpdateInput(state, input) {
  return state.src === input.src && state.srcset === input.srcset && state.sizes === input.sizes &&
    state.crossorigin === input.crossorigin && state.referrerpolicy === input.referrerpolicy &&
    state.loading === input.loading;
}
function processImage(element) {
  if (!element || element.localName !== 'img') return;
  const input = imageUpdateInput(element);
  const prior = imageStates.get(element);
  if (prior && sameImageUpdateInput(prior, input)) return;
  const token = (prior?.token ?? 0) + 1;
  releaseImage(prior);
  rejectImageDecodeWaiters(prior);
  const state = {
    token,
    view: windowOf(element),
    ...input,
    status: 'pending',
    intersection: input.loading === 'lazy' ? 'unknown' : 'not-applicable',
    reason: input.src || input.srcset ? 'pending' : 'no-src',
    width: 0,
    height: 0,
    currentSrc: '',
    requestStarted: false,
    lazyWaiting: false,
    decodeWaiters: [],
  };
  imageStates.set(element, state);
  // The report lists the images of the document; those of a frame are in none of its elements.
  if (state.view === window) trackedImages.add(element);
  if (!input.src && !input.srcset) return;
  if (input.loading === 'lazy') {
    state.lazyWaiting = true;
    state.reason = 'lazy-load-pending';
  }
  queueImageUpdate(element, state);
}
function processInsertedImage(element) {
  const prior = imageStates.get(element);
  if (!prior) {
    processImage(element);
    return;
  }
  if (sameImageUpdateInput(prior, imageUpdateInput(element))) {
    if (prior.lazyWaiting) reconsiderLazyImage(element);
    return;
  }
  processImage(element);
}
// What an application reads from an image and asks of it.
function installImageState(prototype) {
  for (const [name, pick] of Object.entries({
    complete(state) { return imageComplete(state); },
    naturalWidth(state) { return state.status === 'loaded' ? state.width : 0; },
    naturalHeight(state) { return state.status === 'loaded' ? state.height : 0; },
    currentSrc(state) { return state.currentSrc ?? ''; },
  })) {
    Object.defineProperty(prototype, name, {
      configurable: true,
      get() { return pick(imageEvidenceState(this)); },
    });
  }
  if (Object.hasOwn(prototype, 'decode')) return;
  Object.defineProperty(prototype, 'decode', { configurable: true, enumerable: true, writable: true, value: decodeImage });
}

const imageAttributeNames = ['src', 'srcset', 'sizes', 'crossorigin', 'referrerpolicy', 'loading'];
function noteImageWrite(element, attribute, before) {
  if (element.getAttribute(attribute) !== before) noteStyleInputChange();
  processImage(element);
}
function trackImageProperty(prototype, name) {
  const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
  if (typeof descriptor?.set !== 'function') return;
  const attribute = name.toLowerCase();
  Object.defineProperty(prototype, name, {
    ...descriptor,
    set(value) {
      const before = this.getAttribute(attribute);
      descriptor.set.call(this, value);
      noteImageWrite(this, attribute, before);
    },
  });
}
function trackAttributeMethod(prototype, name) {
  const descriptor = Object.getOwnPropertyDescriptor(prototype, name);
  if (typeof descriptor?.value !== 'function') return;
  const original = descriptor.value;
  Object.defineProperty(prototype, name, {
    ...descriptor,
    value(...args) {
      const attribute = String(args[0] ?? '').toLowerCase();
      const tracked = this.localName === 'img' && imageAttributeNames.includes(attribute);
      const before = tracked ? this.getAttribute(attribute) : null;
      const result = original.apply(this, args);
      if (tracked) noteImageWrite(this, attribute, before);
      return result;
    },
  });
}
// An assignment starts its request at once, before the observer hears of it.
function trackImageWrites(target) {
  try {
    for (const name of ['src', 'srcset', 'sizes', 'crossOrigin']) trackImageProperty(target.HTMLImageElement.prototype, name);
    for (const name of ['setAttribute', 'removeAttribute', 'toggleAttribute']) trackAttributeMethod(target.Element.prototype, name);
  } catch (error) {
    missingBrowserApis.push(`image write tracking: ${error instanceof Error ? error.message : String(error)}`);
  }
}
function observeImages(target) {
  const observer = hostObserver(target, (records) => {
    for (const record of records) {
      if (record.type === 'attributes' && record.target?.localName === 'img') processImage(record.target);
      for (const node of record.addedNodes ?? []) {
        if (!isElement(node)) continue;
        if (node.localName === 'img') processInsertedImage(node);
        if (node.querySelectorAll) for (const image of node.querySelectorAll('img')) processInsertedImage(image);
      }
    }
  });
  observer.observe(target.document, {
    childList: true, subtree: true, attributes: true, attributeFilter: imageAttributeNames,
  });
}

/** Loads the images of a window, that of the document or of a frame, on the virtual clock. */
export function installImages(target = window) {
  if (!target.HTMLImageElement) return;
  installImageState(target.HTMLImageElement.prototype);
  trackImageWrites(target);
  observeImages(target);
  for (const image of target.document.querySelectorAll('img')) processImage(image);
}
