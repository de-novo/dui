// The state of every face and face set, and the promises and events that follow it.
import { window } from '../host/sandbox.mjs';
import { enqueueVirtualTask } from '../time/virtual-tasks.mjs';
import {
  cssParseUnicodeRanges, fontDomException, fontStyleCapabilities, fontWeightRange, fontWidthRange,
} from './font-descriptors.mjs';

export const fontFaceInternals = new WeakMap();
export const fontFaceSetInternals = new WeakMap();
export const runtimeFontFaces = [];
export const allFontFaceSets = new Set();
export let fontEnvironmentReady = window.document.readyState !== 'loading';

export function enqueueFontLoadingTask(callback) {
  enqueueVirtualTask(callback, { delay: 0, kind: 'font-loading' });
}

export function recomputeFontFaceMatching(internal) {
  internal.matchWeight = fontWeightRange(internal.weight);
  internal.matchWidth = fontWidthRange(internal.width);
  internal.matchStyle = fontStyleCapabilities(internal.style);
  const unicode = cssParseUnicodeRanges(internal.unicodeRange);
  internal.unicodeRange = unicode.serialized;
  internal.matchUnicodeRanges = unicode.ranges;
}

function updateFontSetAfterFace(setInternal, faceInternal, loaded) {
  const loading = setInternal.loadingFonts;
  const index = loading.indexOf(faceInternal.object);
  if (index < 0) return;
  loading.splice(index, 1);
  if (loaded) setInternal.loadedFonts.push(faceInternal.object);
  else setInternal.failedFonts.push(faceInternal.object);
  if (!loading.length) switchFontSetLoaded(setInternal);
}
export function completeFontFace(faceInternal, outcome) {
  if (faceInternal.status !== 'loading') return;
  faceInternal.status = outcome.ok ? 'loaded' : 'error';
  faceInternal.loadEvidence.state = faceInternal.status;
  faceInternal.loadEvidence.reason = outcome.ok ? undefined : outcome.reason;
  faceInternal.loadEvidence.errorName = outcome.ok ? undefined : outcome.errorName;
  if (outcome.ok && outcome.source) faceInternal.loadEvidence.source = outcome.source;
  if (outcome.ok) faceInternal.resolve(faceInternal.object);
  else faceInternal.reject(fontDomException(outcome.reason, outcome.errorName));
  for (const setInternal of faceInternal.sets) updateFontSetAfterFace(setInternal, faceInternal, outcome.ok);
}
export function markFontFaceLoading(faceInternal) {
  if (faceInternal.status === 'unloaded') faceInternal.status = 'loading';
  faceInternal.loadEvidence.state = 'loading';
  for (const setInternal of faceInternal.sets) {
    if (!setInternal.loadingFonts.includes(faceInternal.object)) {
      if (!setInternal.loadingFonts.length) switchFontSetLoading(setInternal);
      setInternal.loadingFonts.push(faceInternal.object);
    }
  }
}
function fontFaceEvent(type, set, faces = []) {
  let event;
  try {
    event = new window.Event(type);
  } catch {
    event = { type, target: set, currentTarget: set };
  }
  try {
    Object.defineProperty(event, 'fontfaces', {
      value: Object.freeze(faces.slice()),
      configurable: true,
    });
  } catch { /* event construction evidence is best-effort in jsdom */ }
  try {
    set.dispatchEvent(event);
  } catch { /* listener exceptions are reported through jsdom error handling */ }
  const handler = set[`on${type}`];
  if (typeof handler === 'function') handler.call(set, event);
}
function replaceFontSetReadyPromise(setInternal) {
  const parts = makeFontFacePromiseParts();
  setInternal.readyPromise = parts.promise;
  setInternal.readyResolve = parts.resolve;
  setInternal.readyFulfilled = false;
}
export function switchFontSetLoading(setInternal) {
  if (setInternal.status === 'loading') return;
  setInternal.status = 'loading';
  if (setInternal.readyFulfilled) replaceFontSetReadyPromise(setInternal);
  enqueueFontLoadingTask(() => fontFaceEvent('loading', setInternal.object));
}
export function switchFontSetLoaded(setInternal) {
  if (setInternal.status === 'loaded' && !setInternal.stuck) return;
  if (!fontEnvironmentReady) {
    setInternal.stuck = true;
    return;
  }
  setInternal.stuck = false;
  setInternal.status = 'loaded';
  setInternal.readyFulfilled = true;
  setInternal.readyResolve(setInternal.object);
  enqueueFontLoadingTask(() => {
    const loaded = setInternal.loadedFonts.splice(0);
    const failed = setInternal.failedFonts.splice(0);
    fontFaceEvent('loadingdone', setInternal.object, loaded);
    if (failed.length) fontFaceEvent('loadingerror', setInternal.object, failed);
  });
}
export function completeFontEnvironment() {
  fontEnvironmentReady = true;
  for (const set of allFontFaceSets) {
    const internal = fontFaceSetInternals.get(set);
    if (internal?.stuck || (internal && internal.status === 'loading' && !internal.loadingFonts.length)) {
      switchFontSetLoaded(internal);
    }
  }
}

export function makeFontFacePromiseParts() {
  let resolve;
  let reject;
  const promise = new window.Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
