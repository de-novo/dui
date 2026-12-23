#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import customElementReactions from 'jsdom/lib/jsdom/living/helpers/custom-elements.js';
import { CanvasFrame, observeCanvasCalls } from './canvas-frame.mjs';
import { defaultLocale, defaultTimezone, determinismSchemaVersion } from './determinism.mjs';
import { imageResponseDecision } from './remote-rules.mjs';
import {
  baseUrl, documentScriptsMode, fixedNow, height, htmlPath, liveResizeEnabled, out, probeGlobalName,
  projectRoot, root, seed, shellClassicScriptsMode, started, width,
} from './host/options.mjs';
import {
  artifactConflict, artifactReads, assetPrefix, readArtifact, rootReal, servedContentType, state,
} from './host/artifacts.mjs';
import { hostTaskBoundary } from './host/task-boundary.mjs';
import { memoryCheckpoint, memoryEvidence } from './host/memory.mjs';
import {
  absoluteRequestUrl, executedOrigin, remoteResourceEntry, resolveLocal, resourceEntry,
} from './network/served-resources.mjs';
import { network } from './network/ledger.mjs';
import { elementRequestFacts, ineligibleRemoteRequestReason } from './network/request-facts.mjs';
import { answerDeclaredResource } from './network/responses.mjs';
import { define, missingBrowserApis, reportAbsentWindowApi, window } from './host/sandbox.mjs';
import {
  errors, installHostErrorHandlers, installWindowErrorHandlers, moduleError, recordUncaughtError,
  serializeError, uncaughtErrors,
} from './host/errors.mjs';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installPlatformGlobals, installRequestGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import {
  advanceVirtualTime, clockReads, installDeterministicGlobals, lastMutationTime,
  noteStyleInputChange, randomReads, virtualNow,
} from './time/clock.mjs';
import {
  SETTLE_QUIET_MS, TIME_STATE_HORIZON_MS, TIME_STATE_MAX_COUNT, executionTimeProvenance,
  executionTimeStateId, markTimeStateBeyondHorizon, notePostSettleTime, postSettleStateTimes,
  requestedSettleState, requestedTimeMs, settleAfterQuiet, settleTime, timeStateBeyondHorizon,
} from './time/time-states.mjs';
import {
  MAX_DISTANT_TIMER_DEPTH, beginVirtualTask, chooseVirtualTask, endVirtualTask, installTimers,
  runningCallbackStateTime, scheduleVirtual, virtualTimers,
} from './time/virtual-tasks.mjs';
import {
  attributeTimeMutations, installTimeObserver, timeObserver, timeObserverOptions,
} from './time/time-mutations.mjs';
import { installMessaging } from './time/messages.mjs';
import { installScheduler } from './time/scheduler.mjs';
import { installIdleCallbacks } from './time/idle-callbacks.mjs';
import { installPerformance } from './time/performance.mjs';
import { installLinkResources, installReferenceRelTokens } from './network/links.mjs';
import { installFetch } from './network/fetch.mjs';
import { installXhr } from './network/xhr.mjs';
import { installConnections } from './network/connections.mjs';
import { fontFaceEvidence } from './fonts/font-evidence.mjs';
import { installStorageReads, runtimeStorageReads, seedStorage } from './storage/web-storage.mjs';
import { installIndexedDb } from './storage/indexed-db.mjs';
import { selectImageSource } from './images/image-sources.mjs';
import { imageDimensions } from './images/image-headers.mjs';
import { installExternalResources } from './images/svg-image-resources.mjs';
import {
  deterministicTextWidth, measurementFontSize, parseCanvasFontSize, parseCanvasLetterSpacing,
} from './text/deterministic-text.mjs';
import { xpath } from './dom/xpath.mjs';
import { installEventHandlerAttributes } from './dom/event-handler-attributes.mjs';
import { installDialogClose, mappedDialogActivation } from './dom/dialog.mjs';
import {
  clipboard, installClipboard, installEditingCommandProbe, installSecureContext, secureContext,
} from './dom/clipboard.mjs';
import { indexShippedElements, installCreationProvenance } from './provenance/elements.mjs';
import { installFontLoading } from './fonts/font-faces.mjs';
import {
  RecordingDOMMatrix, installGeometryInterfaces, multiply2D, normalizeMatrix2D,
} from './canvas/geometry-interfaces.mjs';
import {
  CANVAS_COMPOSITE_OPS, CANVAS_DIRECTIONS, CANVAS_FONT_KERNINGS, CANVAS_FONT_STRETCHES,
  CANVAS_FONT_VARIANT_CAPS, CANVAS_LINE_CAPS, CANVAS_LINE_JOINS, CANVAS_MAX_STATE_STACK,
  CANVAS_PATTERN_REPETITIONS, CANVAS_SMOOTHING_QUALITIES, CANVAS_TEXT_ALIGNS, CANVAS_TEXT_BASELINES,
  CANVAS_TEXT_RENDERINGS, CANVAS_TOKEN, EMPTY_PNG_BASE64, EMPTY_PNG_BYTES, isValidCanvasFont,
  normalizeCanvasLength,
} from './canvas/canvas-values.mjs';
import {
  RecordingCanvasGradient, RecordingCanvasPattern, RecordingImageData, RecordingTextMetrics,
  gradientStops, installCanvasInterfaces,
} from './canvas/canvas-objects.mjs';
import {
  canvasFrameBlockReason, canvasRecords, canvasSizeGetters, canvasSourceFrame, cloneCanvasState,
  contextInternals, defaultCanvasState, ensureCanvasRecord, normalizeContextAttributes,
  offscreenSizes, recordCanvasCall, recordCanvasExport, resetCanvasContextBitmap, sortedCountMap,
  trackedCanvases,
} from './canvas/canvas-records.mjs';
import { moduleCache } from './scripts/module-graph.mjs';
import {
  documentScriptCounts, documentScriptFailures, installScriptObserver,
} from './scripts/classic-scripts.mjs';
import { indexInitialContent, installParsedMarkupOwnership } from './document/runtime-additions.mjs';
import { indexInitialChildren, sitePrefix } from './document/shell-content.mjs';
import { documentRouting, installRoutingEvidence } from './document/routing.mjs';
import {
  documentMutationEvidence, documentScriptObserver, installDocumentMutationObserver,
  installShadowRootObservation,
} from './document/document-mutations.mjs';
import { installMountObserver, mountEvidence } from './document/mount.mjs';
import { lifecycleEvidence } from './scripts/lifecycle.mjs';
import { runDocument } from './run/document-run.mjs';
import { installViewportGlobals, preferredColorScheme } from './style/viewport.mjs';
import { probeOutput } from './report/probe-output.mjs';
import { boxLookupCount, layoutMeasurements } from './layout/replay.mjs';
import {
  measurementReadCount, measurementReads, measurementReadsTruncated, nonFiniteLayoutAnswers,
  noteNonFiniteLayoutAnswer, pendingResizes, recordDeterministicMeasurement, viewportScrollReads,
} from './layout/reads.mjs';
import { dimensionWriteEvidence, dimensionWrites } from './layout/dimension-writes.mjs';
import { installControlStateTracking, installCssomWriteTracking } from './style/cssom-writes.mjs';
import { captureInitialStyles, collectStylesheets } from './style/stylesheets.mjs';
import { installPopovers } from './dom/popover-host.mjs';
import { installScriptAnimations, scriptAnimationCount, scriptEffects } from './time/script-animations.mjs';
import { hasElementScroll } from './layout/scroll-state.mjs';
import { movedIntersections } from './layout/reused-layouts.mjs';
import { countDocumentElements, serializeDocumentTree } from './document/document-tree.mjs';
import { deliverySnapshot } from './layout/snapshot-exchange.mjs';
import { currentRectangle, readTimeSnapshot, rectangleMisses } from './layout/live-rectangles.mjs';
import {
  measurementBoxFor, nodeConnected, nodeDocument, recordMeasurementRead, settledBoxLookups,
} from './layout/box-lookups.mjs';
import { probeTexts, probeWords, repeatedProbePaths } from './layout/text-probes.mjs';
import { installMeasuredGeometry, rectObject } from './layout/measured-geometry.mjs';
import { installResizeObserver } from './layout/resize-observer.mjs';
import {
  computeIntersection, installIntersectionObserver, intersectionEvidence, intersectionObservers,
} from './layout/intersection-observer.mjs';
import {
  installElementScrolling, installViewportScrolling, pageScrollExtent, sweepViewportTo,
  unresolvedScrolls,
} from './layout/scrolling.mjs';

// SVG presentation attributes participate before author rules. The DOM
// engine currently omits them. Consult its matched declarations *after*
// normal resolution so selectors, shorthands and live CSSOM changes keep
// their normal priority. The hook is confined to this worker process.
const { ceReactionsPreSteps, ceReactionsPostSteps } = customElementReactions;

installEventHandlerAttributes();
installRoutingEvidence();
installHostErrorHandlers();
installCssomWriteTracking();
installControlStateTracking();
captureInitialStyles();
installDeterministicGlobals();

let selectedTimeSnapshot = null;

function captureExecutionTimeSnapshot(kind, timeMs) {
  const media = serializeMediaEvidence();
  const snapshot = {
    id: executionTimeStateId(kind, timeMs),
    kind,
    timeMs,
    afterSettleMs: kind === 'settle' || settleTime === null ? 0 : Math.max(0, timeMs - settleTime),
    // Animations and transitions can only start or change when an input the style
    // system reads changes: a document mutation, a form-control IDL state change
    // or a CSSOM write (or the initial parse). The quiet window ending at this
    // capture is the proven minimum age of every effect visible in it.
    quietMs: Math.max(0, timeMs - lastMutationTime),
    provenance: executionTimeProvenance(kind, timeMs),
    settledUrl: window.location?.href ?? baseUrl,
    location: {
      href: window.location.href,
      pathname: window.location.pathname,
      search: window.location.search,
      hash: window.location?.hash ?? '',
    },
    html: window.document.documentElement.outerHTML,
    elementCount: countDocumentElements(),
    scriptAnimationCount,
    scriptEffects: scriptEffects(),
    images: media.images,
    canvases: collectCanvases(),
    tree: serializeDocumentTree(true),
    documentMutations: documentMutationEvidence(),
    routing: documentRouting(window.location),
    mount: mountEvidence(),
    // The network ledgers are append-only. Storage entries aggregate
    // repeated reads in place, so copy their counters at this instant.
    network: {
      answered: network.answered.slice(),
      failed: network.failed.slice(),
      pending: network.pending.slice(),
    },
    storageReads: runtimeStorageReads.map(entry => ({ ...entry })),
    stylesheets: collectStylesheets(),
    fontFaces: fontFaceEvidence(),
    measurementReadCount,
    measurementReadsTruncated,
    measurementReads: measurementReads.slice(),
    viewportScrollReads: { ...viewportScrollReads },
    rectangleMisses: { ...rectangleMisses },
    intersections: intersectionEvidence(),
    dimensionWrites: dimensionWriteEvidence(),
    nonFiniteAnswers: { ...nonFiniteLayoutAnswers, apis: { ...nonFiniteLayoutAnswers.apis } },
    pendingResizes,
    deliverySnapshot,
    unresolvedScrolls,
    elementScrollMoved: hasElementScroll,
    boxLookupCount,
    boxLookups: settledBoxLookups(),
  };
  selectedTimeSnapshot = snapshot;
}
async function captureRequestedTimeSnapshot(kind, timeMs) {
  const selected = kind === 'settle'
    ? requestedSettleState || requestedTimeMs === timeMs
    : kind === 'time' && timeMs === requestedTimeMs;
  if (!selected) return;
  await hostTaskBoundary();
  captureExecutionTimeSnapshot(kind, timeMs);
}

installTimers();
installDialogClose();

const mappedDialog = mappedDialogActivation(state._duiDialog);

installPopovers();
installMessaging();
installIdleCallbacks();
installScheduler();
installPerformance();
installTimeObserver();

async function drainVirtualTimers(maxRecurringCallbacks = 512, maxCallbacks = 8192) {
  let fired = 0;
  let recurringFired = 0;
  // Recurring work (intervals, animation-frame loops, timers that reschedule their
  // own callback) can keep the virtual event loop nonempty forever, so it has a
  // tight bound. Finite one-shot work must be allowed to finish before the
  // document can settle; only a much larger backstop bounds one-shot chains that
  // never end. Reaching a bound only stops the pass: each step still runs the
  // earliest due timer, so work is never reordered, and the timers left over are
  // reported as `remaining`.
  // The first virtual callback is a new task too: application work already queued
  // by the preceding task finishes its microtask checkpoint before it is chosen.
  await hostTaskBoundary();
  while (virtualTimers.size && recurringFired < maxRecurringCallbacks && fired < maxCallbacks) {
    const chosen = chooseVirtualTask();
    if (!chosen) break;
    // Leave the earliest unbounded continuation pending across passes.
    // Skipping it would execute later tasks out of order.
    if (chosen.timer.distantTimerDepth >= MAX_DISTANT_TIMER_DEPTH) {
      markTimeStateBeyondHorizon();
      break;
    }
    virtualTimers.delete(chosen.id);
    if (settleTime === null && chosen.timer.time - lastMutationTime >= SETTLE_QUIET_MS) {
      settleAfterQuiet();
      await captureRequestedTimeSnapshot('settle', settleTime);
    }
    advanceVirtualTime(chosen.timer.time);
    if (chosen.timer.repeat) {
      // The active firing and any zero-delay continuations still own the
      // current deadline. clearInterval inside the callback cancels this copy.
      const time = virtualNow + chosen.timer.interval;
      virtualTimers.set(chosen.id, { ...chosen.timer, time, stateTime: time });
    }
    fired += 1;
    if (chosen.timer.recurring) recurringFired += 1;
    beginVirtualTask(chosen.timer);
    timeObserver.observe(window.document, timeObserverOptions);
    try {
      const args = chosen.timer.animationFrame ? [virtualNow] : chosen.timer.args;
      chosen.timer.callback(...args);
    } catch (error) {
      errors.push(serializeError(error, { type: 'timer-error' }));
    }
    await hostTaskBoundary();
    attributeTimeMutations(timeObserver.takeRecords());
    timeObserver.disconnect();
    if (!chosen.timer.scrollFrame && !chosen.timer.sweepInduced && settleTime !== null && runningCallbackStateTime > settleTime) {
      notePostSettleTime(runningCallbackStateTime);
      await captureRequestedTimeSnapshot('time', runningCallbackStateTime);
    }
    endVirtualTask();
  }
  if (virtualTimers.size === 0 && settleTime === null) {
    settleAfterQuiet();
    await captureRequestedTimeSnapshot('settle', settleTime);
  }
  return { fired, recurringFired, remaining: virtualTimers.size, virtualNow };
}

installReferenceRelTokens();
installLinkResources();
installPlatformGlobals();
installRequestGlobals();
installViewportGlobals();
installScriptAnimations();
installMeasuredGeometry();
installResizeObserver();

// HTML Standard §3.2.7. The DOM engine does not implement innerText or
// outerText at all; without these definitions an assignment only creates an
// expando and the runtime silently mis-executes the document. The setter
// steps are implementable exactly because they depend on DOM state alone.
// The getter steps depend on rendering, so they are answered only where the
// available facts prove the outcome; anything else is an unresolved layout
// read, never a textContent stand-in.
const textNodeReplaceData = window.CharacterData.prototype.replaceData;
const nodeRemoveChild = window.Node.prototype.removeChild;
const nodeReplaceChild = window.Node.prototype.replaceChild;
const nodeFirstChild = Object.getOwnPropertyDescriptor(window.Node.prototype, 'firstChild').get;
const nodeNextSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'nextSibling').get;
const nodePreviousSibling = Object.getOwnPropertyDescriptor(window.Node.prototype, 'previousSibling').get;
const nodeParent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'parentNode').get;
const nodeTextContent = Object.getOwnPropertyDescriptor(window.Node.prototype, 'textContent').get;
const elementReplaceChildren = window.Element.prototype.replaceChildren;
const documentCreateTextNode = window.Document.prototype.createTextNode;
const documentCreateElementNS = window.Document.prototype.createElementNS;
const documentCreateDocumentFragment = window.Document.prototype.createDocumentFragment;
const HTML_NAMESPACE = 'http://www.w3.org/1999/xhtml';
// [LegacyNullToEmptyString] DOMString conversion: null becomes the empty
// string, symbols are a TypeError, everything else goes through String().
function legacyNullToEmptyString(value) {
  if (value === null) return '';
  if (typeof value === 'symbol') throw new window.TypeError('Cannot convert a Symbol value to a string');
  return String(value);
}
// The rendered text fragment for input given document, HTML Standard §3.2.7.
// Every U+000A LF, U+000D CR and CRLF pair produces exactly one br element;
// empty text runs never produce nodes.
function renderedTextFragment(input, document) {
  const fragment = documentCreateDocumentFragment.call(document);
  let position = 0;
  while (position < input.length) {
    let end = position;
    while (end < input.length && input[end] !== '\n' && input[end] !== '\r') end += 1;
    const text = input.slice(position, end);
    position = end;
    if (text !== '') fragment.appendChild(documentCreateTextNode.call(document, text));
    while (position < input.length && (input[position] === '\n' || input[position] === '\r')) {
      if (input[position] === '\r' && input[position + 1] === '\n') position += 1;
      position += 1;
      fragment.appendChild(documentCreateElementNS.call(document, HTML_NAMESPACE, 'br'));
    }
  }
  return fragment;
}
// Merge with the next text node, HTML Standard §3.2.7: append the next
// sibling's data at the end of node, then remove the next sibling.
function mergeWithNextTextNode(node) {
  const next = nodeNextSibling.call(node);
  if (!(next instanceof window.Text)) return;
  textNodeReplaceData.call(node, node.data.length, 0, next.data);
  nodeRemoveChild.call(nodeParent.call(next), next);
}
function requireHTMLElement(receiver) {
  if (!(receiver instanceof window.HTMLElement)) {
    throw new window.TypeError("Illegal invocation");
  }
  return receiver;
}
// The innerText and outerText getter steps are the "get the text" steps.
// Step 1 answers the descendant text content when the element is not being
// rendered. Disconnection is a synchronous DOM proof of that; a layout
// feedback box marked hidden is the only other proof available here. The
// rendered alternative needs computed white-space, text-transform, display
// and visibility facts for every descendant, none of which this runtime can
// prove, so a rendered element's text stays an unresolved layout read.
function elementTextGetterSteps(receiver, api) {
  const element = requireHTMLElement(receiver);
  if (!nodeFirstChild.call(element)) return '';
  if (!nodeConnected.call(element)) return nodeTextContent.call(element);
  const found = measurementBoxFor(element, false, api);
  if (found.box?.hidden) {
    recordMeasurementRead(element, api, found, undefined);
    return nodeTextContent.call(element);
  }
  recordMeasurementRead(element, api, {
    ...found,
    box: null,
    pendingReason: 'rendered-text-unproven',
  }, undefined);
  noteNonFiniteLayoutAnswer(element, api);
  return '';
}
// Set the inner text steps: replace all children with the rendered text
// fragment for the value.
function elementInnerTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element));
  elementReplaceChildren.call(element, fragment);
}
function elementOuterTextSetterSteps(receiver, value) {
  const element = requireHTMLElement(receiver);
  const parent = nodeParent.call(element);
  if (parent === null) {
    throw new window.DOMException('outerText setter requires the element to have a parent', 'NoModificationAllowedError');
  }
  const next = nodeNextSibling.call(element);
  const previous = nodePreviousSibling.call(element);
  const fragment = renderedTextFragment(legacyNullToEmptyString(value), nodeDocument.call(element));
  if (!nodeFirstChild.call(fragment)) {
    fragment.appendChild(documentCreateTextNode.call(nodeDocument.call(element), ''));
  }
  nodeReplaceChild.call(parent, fragment, element);
  if (next !== null) {
    const before = nodePreviousSibling.call(next);
    if (before instanceof window.Text) mergeWithNextTextNode(before);
  }
  if (previous instanceof window.Text) mergeWithNextTextNode(previous);
}
function installInnerOuterText() {
  for (const api of ['innerText', 'outerText']) {
    const setter = api === 'innerText' ? elementInnerTextSetterSteps : elementOuterTextSetterSteps;
    Object.defineProperty(window.HTMLElement.prototype, api, {
      configurable: true,
      enumerable: true,
      get() {
        ceReactionsPreSteps();
        try {
          return elementTextGetterSteps(this, api);
        } finally {
          ceReactionsPostSteps();
        }
      },
      set(value) {
        ceReactionsPreSteps();
        try {
          setter(this, value);
        } finally {
          ceReactionsPostSteps();
        }
      },
    });
  }
}
installInnerOuterText();
installIntersectionObserver();
reportAbsentWindowApi('MutationObserver');

const imageStates = new WeakMap();
const trackedImages = new Set();
const imageNetworkLedger = new Set();
function imageEvidenceState(element) {
  return imageStates.get(element) ?? { status: 'pending', intersection: 'unknown', reason: 'not-requested' };
}
function resolvedImageUrl(src) {
  if (!src) return undefined;
  const documentBase = window.document?.baseURI || baseUrl;
  try { return new URL(src, documentBase).href; } catch { return undefined; }
}
// The URL a loaded image was fetched from, resolved against the document base URL (which
// honours `<base href>`) as a browser resolves `src`.
function loadedImageUrl(state) {
  if (state.status !== 'loaded') return undefined;
  return state.currentSrc || resolvedImageUrl(state.src);
}
function imageComplete(state) {
  return (!state.src && !state.srcset) || state.status === 'loaded' || state.status === 'failed';
}
function serializedImageEvidence(element) {
  const state = imageEvidenceState(element);
  return {
    src: state.src,
    url: loadedImageUrl(state),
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
function imageEncodingError() {
  try {
    return new window.DOMException('The image could not be decoded.', 'EncodingError');
  } catch {
    const error = new Error('The image could not be decoded.');
    error.name = 'EncodingError';
    return error;
  }
}
function rejectImageDecodeWaiters(state) {
  const waiters = state?.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => waiter.reject(imageEncodingError()), 0, [], false);
  }
}
function settleImageDecodeWaiters(state, loaded) {
  const waiters = state.decodeWaiters?.splice(0) ?? [];
  for (const waiter of waiters) {
    scheduleVirtual(() => {
      if (loaded) waiter.resolve();
      else waiter.reject(imageEncodingError());
    }, 0, [], false);
  }
}
function decodeImage() {
  const element = this;
  return new window.Promise((resolve, reject) => {
    queueMicrotask(() => {
      const state = imageStates.get(element);
      if (!state || (!state.src && !state.srcset) || state.status === 'failed') {
        scheduleVirtual(() => reject(imageEncodingError()), 0, [], false);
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
    const density = state.density ?? 1;
    state.status = 'loaded';
    state.servedPath = outcome.servedPath;
    state.width = outcome.dimensions && density > 0 ? Math.floor(outcome.dimensions.width / density) : 0;
    state.height = outcome.dimensions && density > 0 ? Math.floor(outcome.dimensions.height / density) : 0;
    state.orientation = outcome.dimensions?.orientation;
    state.reason = outcome.dimensions && density > 0 ? 'loaded' : 'loaded-dimensions-unknown';
    element.dispatchEvent(new window.Event('load'));
    settleImageDecodeWaiters(state, true);
  } else if (outcome.failed) {
    state.status = 'failed';
    state.reason = outcome.reason ?? 'failed';
    element.dispatchEvent(new window.Event('error'));
    settleImageDecodeWaiters(state, false);
  }
}
function requestImage(element, src, token) {
  const declaredExact = resourceEntry(src);
  const declared = answerDeclaredResource(src);
  const local = resolveLocal(src);
  const data = imageBytesFromDataUrl(src);
  let outcome = null;
  if (declared.failed) {
    noteImageNetwork('failed', src, { source: 'declared' });
    outcome = { failed: true, reason: 'declared-failure' };
  } else if (data) {
    noteImageNetwork('answered', src.slice(0, 128), { source: 'data-url' });
    outcome = { loaded: true, dimensions: imageDimensions(data.bytes, data.contentType) };
  } else if (declared.response) {
    noteImageNetwork('answered', src, { source: 'declared' });
    outcome = { loaded: true, dimensions: null };
  } else if (local) {
    try {
      const bytes = readArtifact(local);
      noteImageNetwork('answered', src, { source: 'local-file', file: local });
      outcome = { loaded: true, dimensions: imageDimensions(bytes, servedContentType(local)),
        servedPath: assetPrefix ? '/' + path.relative(rootReal, local).split(path.sep).join('/') : undefined };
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
    if (remote) {
      const decision = imageResponseDecision(remote, absolute, {
        initiator: 'img',
        mode: fact.mode,
        credentialsMode: fact.credentials,
        origin: executedOrigin(),
      });
      if (decision.outcome === 'accepted') {
        noteImageNetwork('answered', absolute, { source: 'remote-resource', sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = { loaded: true, dimensions: imageDimensions(decision.bytes, decision.contentType) };
      } else if (decision.outcome === 'refused') {
        noteImageNetwork('failed', absolute, { source: 'remote-resource', reason: decision.reason, sha256: remote.sha256, finalUrl: remote.finalUrl });
        outcome = { failed: true, reason: decision.reason };
      } else {
        noteImageNetwork('pending', absolute, { source: 'remote-resource', ...fact, reason: decision.reason });
        const state = imageStates.get(element);
        if (state?.token === token) state.reason = decision.reason;
        return;
      }
    } else {
      const reason = ineligible ?? (declaredExact === 'unknown' ? 'declared resource availability is unknown' : 'no recorded remote response');
      noteImageNetwork('pending', absolute ?? src, {
        source: declaredExact === 'unknown' ? 'declared-unknown' : 'unavailable',
        ...fact,
        reason,
      });
      const state = imageStates.get(element);
      if (state?.token === token) state.reason = reason;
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
  state.density = selection.density;
  state.currentSrc = resolvedImageUrl(selection.url) ?? '';
  requestImage(element, selection.url, state.token);
}
function reconsiderLazyImage(element) {
  const state = imageStates.get(element);
  if (!state?.lazyWaiting) return;
  if (!element.isConnected) {
    state.intersection = 'not-intersecting';
    state.reason = 'not-connected';
    return;
  }
  const intersection = computeIntersection(element, null, '0px', 'lazy-image');
  state.intersection = intersection.status;
  if (intersection.status !== 'intersecting') {
    state.reason = intersection.status === 'unknown' ? 'intersection-unknown' : 'outside-viewport';
    return;
  }
  state.reason = 'pending';
  startImageRequest(element, state);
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
  rejectImageDecodeWaiters(prior);
  const state = {
    token,
    ...input,
    status: 'pending',
    intersection: input.loading === 'lazy' ? 'unknown' : 'not-applicable',
    reason: input.src || input.srcset ? 'pending' : 'no-src',
    width: 0,
    height: 0,
    density: 1,
    currentSrc: '',
    requestStarted: false,
    lazyWaiting: false,
    decodeWaiters: [],
  };
  imageStates.set(element, state);
  trackedImages.add(element);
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
function installImages() {
  if (window.HTMLImageElement) {
    for (const [name, pick] of Object.entries({
      complete(element, state) { return imageComplete(state); },
      naturalWidth(element, state) { return state.status === 'loaded' ? state.width : 0; },
      naturalHeight(element, state) { return state.status === 'loaded' ? state.height : 0; },
      currentSrc(element, state) { return state.currentSrc ?? ''; },
    })) {
      Object.defineProperty(window.HTMLImageElement.prototype, name, {
        configurable: true,
        get() { return pick(this, imageEvidenceState(this)); },
      });
    }
    if (!Object.getOwnPropertyDescriptor(window.HTMLImageElement.prototype, 'decode')) {
      Object.defineProperty(window.HTMLImageElement.prototype, 'decode', {
        configurable: true,
        enumerable: true,
        writable: true,
        value: decodeImage,
      });
    }
    try {
      const imagePrototype = window.HTMLImageElement.prototype;
      const patchImageSourceSetter = (name) => {
        const descriptor = Object.getOwnPropertyDescriptor(imagePrototype, name);
        if (!descriptor || typeof descriptor.set !== 'function') return;
        const originalSet = descriptor.set;
        Object.defineProperty(imagePrototype, name, {
          ...descriptor,
          set(value) {
            const attributeName = name === 'crossOrigin' ? 'crossorigin' : name.toLowerCase();
            const before = this.getAttribute(attributeName);
            originalSet.call(this, value);
            if (this.getAttribute(attributeName) !== before) noteStyleInputChange();
            processImage(this);
          },
        });
      };
      for (const name of ['src', 'srcset', 'sizes', 'crossOrigin']) patchImageSourceSetter(name);
      const imageAttributeNames = new Set(['src', 'srcset', 'sizes', 'crossorigin', 'referrerpolicy', 'loading']);
      const patchImageAttributeMethod = (name) => {
        const descriptor = Object.getOwnPropertyDescriptor(window.Element.prototype, name);
        if (!descriptor || typeof descriptor.value !== 'function') return;
        const original = descriptor.value;
        Object.defineProperty(window.Element.prototype, name, {
          ...descriptor,
          value(...args) {
            const attributeName = String(args[0] ?? '').toLowerCase();
            const tracked = this.localName === 'img' && imageAttributeNames.has(attributeName);
            const before = tracked ? this.getAttribute(attributeName) : null;
            const result = original.apply(this, args);
            if (tracked) {
              if (this.getAttribute(attributeName) !== before) noteStyleInputChange();
              processImage(this);
            }
            return result;
          },
        });
      };
      for (const name of ['setAttribute', 'removeAttribute', 'toggleAttribute']) patchImageAttributeMethod(name);
    } catch (error) {
      missingBrowserApis.push(`image write tracking: ${error instanceof Error ? error.message : String(error)}`);
    }
    const imageObserver = new window.MutationObserver((records) => {
      for (const record of records) {
        if (record.type === 'attributes' && record.target?.localName === 'img') processImage(record.target);
        for (const node of record.addedNodes ?? []) {
          if (node?.nodeType !== 1) continue;
          if (node.localName === 'img') processInsertedImage(node);
          if (node.querySelectorAll) for (const image of node.querySelectorAll('img')) processInsertedImage(image);
        }
      }
    });
    imageObserver.observe(window.document, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['src', 'srcset', 'sizes', 'crossorigin', 'referrerpolicy', 'loading'],
    });
    for (const image of window.document.querySelectorAll('img')) processImage(image);
  }
}
installImages();
installExternalResources();

function rectFrom(x, y, widthValue, heightValue) {
  return {
    x,
    y,
    width: widthValue,
    height: heightValue,
    top: y,
    right: x + widthValue,
    bottom: y + heightValue,
    left: x,
  };
}
function unionSvgRect(left, right) {
  if (!right || ![right.x, right.y, right.width, right.height].every(Number.isFinite)) return left;
  if (!left) return { ...right };
  const x = Math.min(left.x, right.x);
  const y = Math.min(left.y, right.y);
  return rectFrom(
    x,
    y,
    Math.max(left.x + left.width, right.x + right.width) - x,
    Math.max(left.y + left.height, right.y + right.height) - y,
  );
}
function multiplySvgMatrix(left, right) {
  return {
    a: left.a * right.a + left.c * right.b,
    b: left.b * right.a + left.d * right.b,
    c: left.a * right.c + left.c * right.d,
    d: left.b * right.c + left.d * right.d,
    e: left.a * right.e + left.c * right.f + left.e,
    f: left.b * right.e + left.d * right.f + left.f,
  };
}
function svgTransformMatrix(element) {
  let matrix = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
  const text = element.getAttribute("transform") ?? "";
  for (const match of text.matchAll(/(matrix|translate|scale|rotate)\(([^)]*)\)/g)) {
    const values = match[2]
      .split(/[\s,]+/)
      .filter(Boolean)
      .map(Number);
    let next = null;
    if (match[1] === "matrix" && values.length >= 6)
      next = { a: values[0], b: values[1], c: values[2], d: values[3], e: values[4], f: values[5] };
    if (match[1] === "translate")
      next = { a: 1, b: 0, c: 0, d: 1, e: values[0] || 0, f: values[1] || 0 };
    if (match[1] === "scale")
      next = { a: values[0] ?? 1, b: 0, c: 0, d: values[1] ?? values[0] ?? 1, e: 0, f: 0 };
    if (match[1] === "rotate") {
      const angle = ((values[0] || 0) * Math.PI) / 180;
      const cos = Math.cos(angle);
      const sin = Math.sin(angle);
      next = { a: cos, b: sin, c: -sin, d: cos, e: 0, f: 0 };
      if (values.length >= 3) {
        const [cx, cy] = [values[1], values[2]];
        next = multiplySvgMatrix(
          multiplySvgMatrix({ a: 1, b: 0, c: 0, d: 1, e: cx, f: cy }, next),
          { a: 1, b: 0, c: 0, d: 1, e: -cx, f: -cy },
        );
      }
    }
    if (next) matrix = multiplySvgMatrix(matrix, next);
  }
  return matrix;
}
function transformSvgRect(rect, matrix) {
  const points = [
    [rect.x, rect.y],
    [rect.x + rect.width, rect.y],
    [rect.x, rect.y + rect.height],
    [rect.x + rect.width, rect.y + rect.height],
  ].map(([x, y]) => [
    matrix.a * x + matrix.c * y + matrix.e,
    matrix.b * x + matrix.d * y + matrix.f,
  ]);
  const xs = points.map((point) => point[0]);
  const ys = points.map((point) => point[1]);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return rectFrom(x, y, Math.max(...xs) - x, Math.max(...ys) - y);
}
function svgNumber(element, name, fallback = 0) {
  const value = Number.parseFloat(element.getAttribute(name) ?? "");
  return Number.isFinite(value) ? value : fallback;
}
function svgTextBBox(element) {
  // A single text run may be wrapped in positioning tspans. Resolve its
  // absolute origin from outer to inner before applying the baseline. Mixed
  // inline runs still use the aggregate estimate, not independent origins.
  let x = svgNumber(element, "x"), y = svgNumber(element, "y");
  let fontSize = measurementFontSize(element);
  let baseline = element.getAttribute("dominant-baseline");
  let anchor = element.getAttribute("text-anchor");
  let run = element;
  for (let depth = 0; depth < 32 && run.childNodes.length === 1; depth++) {
    const span = run.firstChild;
    if (span.localName !== "tspan") break;
    run = span;
    x = svgNumber(span, "x", x);
    y = svgNumber(span, "y", y);
    if (span.hasAttribute("font-size")) fontSize = measurementFontSize(span);
    baseline = span.getAttribute("dominant-baseline") ?? baseline;
    anchor = span.getAttribute("text-anchor") ?? anchor;
  }
  const widthValue = deterministicTextWidth(element.textContent ?? "", fontSize);
  const height = fontSize * 1.2;
  x -= anchor === "middle" ? widthValue / 2 : anchor === "end" ? widthValue : 0;
  y -= baseline === "central" ? height / 2 : fontSize;
  return rectFrom(x, y, widthValue, height);
}
// SVG path data stores just one coordinate for H and V. Resolve endpoints
// in the current user space, including repeated arguments and relative moves.
function straightPathBounds(source) {
  const token = /[MmLlHhVvZz]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/gy;
  let offset = 0, command, x = 0, y = 0, startX = 0, startY = 0, bounds = null;
  function next() {
    while (offset < source.length && /[\s,]/.test(source[offset])) offset++;
    token.lastIndex = offset;
    const part = token.exec(source);
    if (part) offset = token.lastIndex;
    return part?.[0];
  }
  for (;;) {
    let value = next();
    if (value === undefined) return offset === source.length ? bounds : null;
    if (/^[a-z]$/i.test(value)) {
      command = value;
      if (!bounds && !/^[Mm]$/.test(command)) return null;
      if (command === 'z' || command === 'Z') {
        x = startX;
        y = startY;
        command = undefined;
        continue;
      }
      value = next();
    }
    if (!command || !Number.isFinite(Number(value))) return null;
    const relative = command === command.toLowerCase();
    const op = command.toUpperCase();
    if (op !== 'V') x = (relative ? x : 0) + Number(value);
    if (op !== 'H') y = (relative ? y : 0) + Number(op === 'V' ? value : next());
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
    if (op === 'M') {
      startX = x;
      startY = y;
      command = relative ? 'l' : 'L';
    }
    bounds = unionSvgRect(bounds, rectFrom(x, y, 0, 0));
  }
}
function svgShapeBBox(element) {
  const tag = element.localName;
  if (tag === "text" || tag === "tspan") return svgTextBBox(element);
  if (tag === "line") {
    const x = Math.min(svgNumber(element, "x1"), svgNumber(element, "x2"));
    const y = Math.min(svgNumber(element, "y1"), svgNumber(element, "y2"));
    return rectFrom(
      x,
      y,
      Math.abs(svgNumber(element, "x2") - svgNumber(element, "x1")),
      Math.abs(svgNumber(element, "y2") - svgNumber(element, "y1")),
    );
  }
  if (tag === "rect" || tag === "image" || tag === "svg")
    return rectFrom(
      svgNumber(element, "x"),
      svgNumber(element, "y"),
      Math.max(0, svgNumber(element, "width")),
      Math.max(0, svgNumber(element, "height")),
    );
  if (tag === "circle")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "r"),
      svgNumber(element, "cy") - svgNumber(element, "r"),
      svgNumber(element, "r") * 2,
      svgNumber(element, "r") * 2,
    );
  if (tag === "ellipse")
    return rectFrom(
      svgNumber(element, "cx") - svgNumber(element, "rx"),
      svgNumber(element, "cy") - svgNumber(element, "ry"),
      svgNumber(element, "rx") * 2,
      svgNumber(element, "ry") * 2,
    );
  if (tag === "path" || tag === "polygon" || tag === "polyline") {
    const source =
      tag === "path" ? (element.getAttribute("d") ?? "") : (element.getAttribute("points") ?? "");
    if (tag === 'path') {
      const bounds = straightPathBounds(source);
      if (bounds) return bounds;
    }
    const values = source.match(/-?(?:[0-9]*\.)?[0-9]+(?:e[-+]?[0-9]+)?/gi)?.map(Number) ?? [];
    let rect = null;
    for (let index = 0; index + 1 < values.length; index += 2) {
      rect = unionSvgRect(rect, rectFrom(values[index], values[index + 1], 0, 0));
    }
    return rect;
  }
  return null;
}
function svgBBoxLocal(element, depth = 0) {
  if (depth > 64) return null;
  let rect = svgShapeBBox(element);
  if (!["text", "tspan"].includes(element.localName)) {
    for (const child of element.children)
      rect = unionSvgRect(rect, svgBBoxWithTransform(child, depth + 1));
  }
  return rect ?? rectFrom(0, 0, 0, 0);
}
function svgBBoxWithTransform(element, depth = 0) {
  const rect = svgBBoxLocal(element, depth);
  return transformSvgRect(rect, svgTransformMatrix(element));
}
function installSvgMeasurementBridge() {
  const prototype = window.SVGElement?.prototype;
  if (!prototype) return;
  Object.defineProperty(prototype, "getBBox", {
    configurable: true,
    writable: true,
    value() {
      const rect = svgBBoxLocal(this);
      recordDeterministicMeasurement(this, "getBBox", rect);
      return rectObject(rect.x, rect.y, rect.width, rect.height);
    },
  });
  Object.defineProperty(prototype, "getComputedTextLength", {
    configurable: true,
    writable: true,
    value() {
      const fontSize = measurementFontSize(this);
      const widthValue = deterministicTextWidth(this.textContent ?? "", fontSize);
      recordDeterministicMeasurement(
        this,
        "getComputedTextLength",
        rectFrom(0, 0, widthValue, fontSize * 1.2),
      );
      return widthValue;
    },
  });
  Object.defineProperty(prototype, "getSubStringLength", {
    configurable: true,
    writable: true,
    value(start = 0, length) {
      const text = this.textContent ?? "";
      const end = length === undefined ? text.length : start + Math.max(0, length);
      return deterministicTextWidth(text.slice(start, end), measurementFontSize(this));
    },
  });
}
installSvgMeasurementBridge();
installGeometryInterfaces();
installCanvasInterfaces();

let frameSurfaces = 0;

function createRecordingContext2DClass(tagName) {
  return class RecordingContext2D {
    constructor(token, canvas, record, options) {
      if (token !== CANVAS_TOKEN) throw new window.TypeError('Illegal constructor');
      contextInternals.set(this, {
        canvas,
        record,
        attributes: normalizeContextAttributes(options),
        state: defaultCanvasState(),
        stack: [],
      });
      if (state.canvasFrame === true && frameSurfaces < 8) {
        const internal = contextInternals.get(this);
        if (!internal.attributes.alpha || internal.attributes.colorSpace !== 'srgb') return;
        frameSurfaces++;
        internal.frame = new CanvasFrame(defaultCanvasState(), gradientStops, canvasSourceFrame);
        if (record.kind !== 'html-canvas') return;
        // Attribute writes bypass the IDL reset hook. Fail closed even on a same-size write.
        internal.dimensions = new window.MutationObserver(() => internal.frame.reject('attribute-resize'));
        internal.dimensions.observe(canvas, { attributes: true, attributeFilter: ['width', 'height'] });
      }
    }
    get [Symbol.toStringTag]() { return tagName; }
    get canvas() { return contextInternals.get(this).canvas; }

    get fillStyle() { return contextInternals.get(this).state.fillStyle; }
    set fillStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.fillStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.fillStyle = value;
      }
    }
    get strokeStyle() { return contextInternals.get(this).state.strokeStyle; }
    set strokeStyle(value) {
      const internal = contextInternals.get(this);
      if (typeof value === 'string') {
        if (value.trim()) internal.state.strokeStyle = value;
      } else if (value instanceof RecordingCanvasGradient || value instanceof RecordingCanvasPattern) {
        internal.state.strokeStyle = value;
      }
    }
    get globalAlpha() { return contextInternals.get(this).state.globalAlpha; }
    set globalAlpha(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0 && n <= 1) contextInternals.get(this).state.globalAlpha = n;
    }
    get globalCompositeOperation() { return contextInternals.get(this).state.globalCompositeOperation; }
    set globalCompositeOperation(value) {
      const s = String(value);
      if (CANVAS_COMPOSITE_OPS.has(s)) contextInternals.get(this).state.globalCompositeOperation = s;
    }
    get lineWidth() { return contextInternals.get(this).state.lineWidth; }
    set lineWidth(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.lineWidth = n;
    }
    get lineCap() { return contextInternals.get(this).state.lineCap; }
    set lineCap(value) {
      const s = String(value);
      if (CANVAS_LINE_CAPS.has(s)) contextInternals.get(this).state.lineCap = s;
    }
    get lineJoin() { return contextInternals.get(this).state.lineJoin; }
    set lineJoin(value) {
      const s = String(value);
      if (CANVAS_LINE_JOINS.has(s)) contextInternals.get(this).state.lineJoin = s;
    }
    get miterLimit() { return contextInternals.get(this).state.miterLimit; }
    set miterLimit(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n > 0) contextInternals.get(this).state.miterLimit = n;
    }
    get lineDashOffset() { return contextInternals.get(this).state.lineDashOffset; }
    set lineDashOffset(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.lineDashOffset = n;
    }
    get shadowBlur() { return contextInternals.get(this).state.shadowBlur; }
    set shadowBlur(value) {
      const n = Number(value);
      if (Number.isFinite(n) && n >= 0) contextInternals.get(this).state.shadowBlur = n;
    }
    get shadowColor() { return contextInternals.get(this).state.shadowColor; }
    set shadowColor(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.shadowColor = s;
    }
    get shadowOffsetX() { return contextInternals.get(this).state.shadowOffsetX; }
    set shadowOffsetX(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetX = n;
    }
    get shadowOffsetY() { return contextInternals.get(this).state.shadowOffsetY; }
    set shadowOffsetY(value) {
      const n = Number(value);
      if (Number.isFinite(n)) contextInternals.get(this).state.shadowOffsetY = n;
    }
    get font() { return contextInternals.get(this).state.font; }
    set font(value) {
      const s = String(value ?? '').trim();
      if (isValidCanvasFont(s)) contextInternals.get(this).state.font = s;
    }
    get textAlign() { return contextInternals.get(this).state.textAlign; }
    set textAlign(value) {
      const s = String(value);
      if (CANVAS_TEXT_ALIGNS.has(s)) contextInternals.get(this).state.textAlign = s;
    }
    get textBaseline() { return contextInternals.get(this).state.textBaseline; }
    set textBaseline(value) {
      const s = String(value);
      if (CANVAS_TEXT_BASELINES.has(s)) contextInternals.get(this).state.textBaseline = s;
    }
    get direction() { return contextInternals.get(this).state.direction; }
    set direction(value) {
      const s = String(value);
      if (CANVAS_DIRECTIONS.has(s)) contextInternals.get(this).state.direction = s;
    }
    get letterSpacing() { return contextInternals.get(this).state.letterSpacing; }
    set letterSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.letterSpacing = s;
    }
    get wordSpacing() { return contextInternals.get(this).state.wordSpacing; }
    set wordSpacing(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.wordSpacing = s;
    }
    get fontKerning() { return contextInternals.get(this).state.fontKerning; }
    set fontKerning(value) {
      const s = String(value);
      if (CANVAS_FONT_KERNINGS.has(s)) contextInternals.get(this).state.fontKerning = s;
    }
    get fontStretch() { return contextInternals.get(this).state.fontStretch; }
    set fontStretch(value) {
      const s = String(value);
      if (CANVAS_FONT_STRETCHES.has(s)) contextInternals.get(this).state.fontStretch = s;
    }
    get fontVariantCaps() { return contextInternals.get(this).state.fontVariantCaps; }
    set fontVariantCaps(value) {
      const s = String(value);
      if (CANVAS_FONT_VARIANT_CAPS.has(s)) contextInternals.get(this).state.fontVariantCaps = s;
    }
    get textRendering() { return contextInternals.get(this).state.textRendering; }
    set textRendering(value) {
      const s = String(value);
      if (CANVAS_TEXT_RENDERINGS.has(s)) contextInternals.get(this).state.textRendering = s;
    }
    get imageSmoothingEnabled() { return contextInternals.get(this).state.imageSmoothingEnabled; }
    set imageSmoothingEnabled(value) { contextInternals.get(this).state.imageSmoothingEnabled = Boolean(value); }
    get imageSmoothingQuality() { return contextInternals.get(this).state.imageSmoothingQuality; }
    set imageSmoothingQuality(value) {
      const s = String(value);
      if (CANVAS_SMOOTHING_QUALITIES.has(s)) contextInternals.get(this).state.imageSmoothingQuality = s;
    }
    get filter() { return contextInternals.get(this).state.filter; }
    set filter(value) {
      const s = String(value ?? '').trim();
      if (s) contextInternals.get(this).state.filter = s;
    }

    save() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'save');
      if (internal.stack.length < CANVAS_MAX_STATE_STACK) {
        internal.stack.push(cloneCanvasState(internal.state));
      }
    }
    restore() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'restore');
      if (internal.stack.length > 0) internal.state = internal.stack.pop();
    }
    reset() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'state', 'reset');
      resetCanvasContextBitmap(this);
    }

    scale(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'scale');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [nx, 0, 0, ny, 0, 0]);
      }
    }
    rotate(angle) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'rotate');
      const n = Number(angle);
      if (Number.isFinite(n)) {
        const cos = Math.cos(n);
        const sin = Math.sin(n);
        internal.state.matrix = multiply2D(internal.state.matrix, [cos, sin, -sin, cos, 0, 0]);
      }
    }
    translate(x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'translate');
      const nx = Number(x);
      const ny = Number(y);
      if (Number.isFinite(nx) && Number.isFinite(ny)) {
        internal.state.matrix = multiply2D(internal.state.matrix, [1, 0, 0, 1, nx, ny]);
      }
    }
    transform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'transform');
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) {
        internal.state.matrix = multiply2D(internal.state.matrix, vals);
      }
    }
    setTransform(a, b, c, d, e, f) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'setTransform');
      if (arguments.length === 0) {
        internal.state.matrix = [1, 0, 0, 1, 0, 0];
        return;
      }
      if (arguments.length === 1 && typeof a === 'object' && a !== null) {
        const vals = normalizeMatrix2D(a);
        if (vals.every(Number.isFinite)) internal.state.matrix = vals;
        return;
      }
      const vals = [Number(a), Number(b), Number(c), Number(d), Number(e), Number(f)];
      if (vals.every(Number.isFinite)) internal.state.matrix = vals;
    }
    resetTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'transform', 'resetTransform');
      internal.state.matrix = [1, 0, 0, 1, 0, 0];
    }
    getTransform() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getTransform');
      return new RecordingDOMMatrix(internal.state.matrix);
    }

    setLineDash(segments) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'setLineDash');
      if (segments == null || typeof segments[Symbol.iterator] !== 'function') {
        throw new window.TypeError("Failed to execute 'setLineDash': argument is not iterable.");
      }
      const parsed = [];
      for (const item of segments) {
        const n = Number(item);
        if (!Number.isFinite(n) || n < 0) return;
        parsed.push(n);
      }
      internal.state.lineDash = parsed.length % 2 === 1 ? parsed.concat(parsed) : parsed;
    }
    getLineDash() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getLineDash');
      return [...internal.state.lineDash];
    }

    clearRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clearRect'); }
    fillRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fillRect'); }
    strokeRect() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'strokeRect'); }

    beginPath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'beginPath'); }
    closePath() { recordCanvasCall(contextInternals.get(this).record, 'path', 'closePath'); }
    moveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'moveTo'); }
    lineTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'lineTo'); }
    bezierCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'bezierCurveTo'); }
    quadraticCurveTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'quadraticCurveTo'); }
    arc() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arc'); }
    arcTo() { recordCanvasCall(contextInternals.get(this).record, 'path', 'arcTo'); }
    ellipse() { recordCanvasCall(contextInternals.get(this).record, 'path', 'ellipse'); }
    rect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'rect'); }
    roundRect() { recordCanvasCall(contextInternals.get(this).record, 'path', 'roundRect'); }

    fill() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'fill'); }
    stroke() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'stroke'); }
    clip() { recordCanvasCall(contextInternals.get(this).record, 'draw', 'clip'); }
    isPointInPath() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInPath');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    isPointInStroke() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'isPointInStroke');
      internal.record.unresolvedPathQueries++;
      return false;
    }
    drawFocusIfNeeded() { recordCanvasCall(contextInternals.get(this).record, 'query', 'drawFocusIfNeeded'); }
    scrollPathIntoView() { recordCanvasCall(contextInternals.get(this).record, 'query', 'scrollPathIntoView'); }

    fillText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'fillText'); }
    strokeText() { recordCanvasCall(contextInternals.get(this).record, 'text', 'strokeText'); }
    measureText(text) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'text', 'measureText');
      const fontSize = parseCanvasFontSize(internal.state.font);
      const letterSpacingPx = fontSize === null ? null : parseCanvasLetterSpacing(internal.state.letterSpacing, fontSize);
      if (fontSize === null || letterSpacingPx === null) {
        internal.record.textMetrics.unresolved += 1;
        if (internal.canvas?.nodeType === 1) {
          recordMeasurementRead(
            internal.canvas,
            'CanvasRenderingContext2D.measureText',
            { key: xpath(internal.canvas), box: null },
          );
        }
        noteNonFiniteLayoutAnswer(internal.canvas, 'CanvasRenderingContext2D.measureText');
        return new RecordingTextMetrics(CANVAS_TOKEN, NaN, NaN);
      }
      const widthValue = deterministicTextWidth(text, fontSize, letterSpacingPx);
      internal.record.textMetrics.deterministic += 1;
      if (
        internal.record.textMetrics.deterministic === 1
        && internal.canvas?.nodeType === 1
        && internal.canvas.isConnected
      ) {
        recordDeterministicMeasurement(internal.canvas, 'CanvasRenderingContext2D.measureText',
          rectFrom(0, 0, widthValue, fontSize * 1.2));
      }
      return new RecordingTextMetrics(CANVAS_TOKEN, widthValue, fontSize);
    }

    createLinearGradient(x0, y0, x1, y1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createLinearGradient');
      const nums = [x0, y0, x1, y1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createLinearGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'linear', nums);
    }
    createRadialGradient(x0, y0, r0, x1, y1, r1) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createRadialGradient');
      const nums = [x0, y0, r0, x1, y1, r1].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createRadialGradient': arguments must be finite.");
      }
      if (nums[2] < 0 || nums[5] < 0) {
        throw new window.DOMException('The radius provided is negative.', 'IndexSizeError');
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'radial', nums);
    }
    createConicGradient(startAngle, x, y) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createConicGradient');
      const nums = [startAngle, x, y].map(Number);
      if (!nums.every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'createConicGradient': arguments must be finite.");
      }
      return new RecordingCanvasGradient(CANVAS_TOKEN, 'conic', nums);
    }
    createPattern(image, repetition = 'repeat') {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'style', 'createPattern');
      const rep = repetition === null ? 'repeat' : String(repetition);
      if (!CANVAS_PATTERN_REPETITIONS.has(rep)) {
        throw new window.DOMException(`The provided repetition '${rep}' is invalid.`, 'SyntaxError');
      }
      return image ? new RecordingCanvasPattern(CANVAS_TOKEN) : null;
    }

    drawImage() { recordCanvasCall(contextInternals.get(this).record, 'image', 'drawImage'); }
    createImageData(sw, sh) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'createImageData');
      if (sw && typeof sw === 'object' && 'width' in sw && 'height' in sw) {
        return new RecordingImageData(Math.abs(Math.trunc(Number(sw.width))), Math.abs(Math.trunc(Number(sw.height))));
      }
      return new RecordingImageData(Math.abs(Math.trunc(Number(sw))), Math.abs(Math.trunc(Number(sh))));
    }
    getImageData(sx, sy, sw, sh, settings) {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'pixel', 'getImageData');
      if (![sx, sy, sw, sh].map(Number).every(Number.isFinite)) {
        throw new window.TypeError("Failed to execute 'getImageData': coordinates must be finite.");
      }
      const w = Math.abs(Math.trunc(Number(sw)));
      const h = Math.abs(Math.trunc(Number(sh)));
      const frame = internal.frame;
      if (w && h && (!frame || frame.failure || frame.painted)) internal.record.pixelReads++;
      return new RecordingImageData(w, h, settings);
    }
    putImageData() { recordCanvasCall(contextInternals.get(this).record, 'pixel', 'putImageData'); }

    getContextAttributes() {
      const internal = contextInternals.get(this);
      recordCanvasCall(internal.record, 'query', 'getContextAttributes');
      return { ...internal.attributes };
    }
    isContextLost() {
      recordCanvasCall(contextInternals.get(this).record, 'query', 'isContextLost');
      return false;
    }
  };
}

const CanvasRenderingContext2D = createRecordingContext2DClass('CanvasRenderingContext2D');
const OffscreenCanvasRenderingContext2D = createRecordingContext2DClass('OffscreenCanvasRenderingContext2D');
function installCanvasContexts() {
  if (state.canvasFrame === true) {
    observeCanvasCalls(CanvasRenderingContext2D.prototype, contextInternals);
    observeCanvasCalls(OffscreenCanvasRenderingContext2D.prototype, contextInternals);
  }
  define('CanvasRenderingContext2D', CanvasRenderingContext2D);
  define('OffscreenCanvasRenderingContext2D', OffscreenCanvasRenderingContext2D);
}
installCanvasContexts();

function acquireCanvasContext(canvas, contextId, options, kind, ContextCtor) {
  const record = ensureCanvasRecord(canvas, kind);
  const type = String(contextId);
  if (record.controlTransferred) {
    record.contextRequests.push({ type, supported: false });
    throw new window.DOMException(
      'Cannot get context from a canvas that has transferred its control to offscreen.',
      'InvalidStateError',
    );
  }
  if (type === '2d') {
    if (record.contextType === null) {
      record.contextType = '2d';
      record.context2d = new ContextCtor(CANVAS_TOKEN, canvas, record, options);
    }
    const supported = record.contextType === '2d';
    record.contextRequests.push({ type, supported });
    return supported ? record.context2d : null;
  }
  record.contextRequests.push({ type, supported: false });
  if (!record.unsupportedContextRequests.includes(type)) {
    record.unsupportedContextRequests.push(type);
  }
  return null;
}

function emptyCanvasDataUrl(canvas, type, record) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, 'toDataURL', normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return 'data:,';
  return `data:${normalizedType};base64,${EMPTY_PNG_BASE64}`;
}

function emptyCanvasBlob(canvas, type, record, method) {
  const requestedType = type === undefined ? 'image/png' : String(type).trim().toLowerCase();
  const normalizedType = 'image/png';
  recordCanvasExport(record, method, normalizedType, requestedType);
  const w = normalizeCanvasLength(canvas.width, 0);
  const h = normalizeCanvasLength(canvas.height, 0);
  if (w === 0 || h === 0) return null;
  const BlobCtor = window.Blob ?? globalThis.Blob;
  return new BlobCtor([EMPTY_PNG_BYTES], { type: normalizedType });
}

function installCanvasElements() {
  if (window.HTMLCanvasElement) {
    const canvasProto = window.HTMLCanvasElement.prototype;
    Object.defineProperty(canvasProto, 'getContext', {
      configurable: true,
      writable: true,
      value(kind, options) {
        return acquireCanvasContext(this, kind, options, 'html-canvas', CanvasRenderingContext2D);
      },
    });
    Object.defineProperty(canvasProto, 'toDataURL', {
      configurable: true,
      writable: true,
      value(type) {
        const record = ensureCanvasRecord(this, 'html-canvas');
        return emptyCanvasDataUrl(this, type, record);
      },
    });
    Object.defineProperty(canvasProto, 'toBlob', {
      configurable: true,
      writable: true,
      value(callback, type) {
        if (typeof callback !== 'function') {
          throw new window.TypeError("Failed to execute 'toBlob': callback must be a function.");
        }
        const record = ensureCanvasRecord(this, 'html-canvas');
        const blob = emptyCanvasBlob(this, type, record, 'toBlob');
        scheduleVirtual(() => callback(blob), 0, [], false);
      },
    });
    Object.defineProperty(canvasProto, 'transferControlToOffscreen', {
      configurable: true,
      writable: true,
      value() {
        const record = ensureCanvasRecord(this, 'html-canvas');
        if (record.contextType !== null || record.controlTransferred) {
          throw new window.DOMException(
            'Cannot transfer control from a canvas that has a rendering context or transferred control.',
            'InvalidStateError',
          );
        }
        const width = normalizeCanvasLength(this.width, 300);
        const height = normalizeCanvasLength(this.height, 150);
        const offscreen = new window.OffscreenCanvas(width, height);
        record.controlTransferred = true;
        return offscreen;
      },
    });
    for (const dim of ['width', 'height']) {
      const desc = Object.getOwnPropertyDescriptor(canvasProto, dim);
      if (desc?.get && desc?.set) {
        canvasSizeGetters[dim] = desc.get;
        Object.defineProperty(canvasProto, dim, {
          configurable: true,
          enumerable: desc.enumerable ?? true,
          get() { return desc.get.call(this); },
          set(value) {
            const record = canvasRecords.get(this);
            if (record?.controlTransferred) {
              throw new window.DOMException(
                'Cannot resize a canvas that has transferred its control to offscreen.',
                'InvalidStateError',
              );
            }
            desc.set.call(this, value);
            if (record?.context2d) resetCanvasContextBitmap(record.context2d);
          },
        });
      }
    }
  }
  if (!window.OffscreenCanvas) {
    define('OffscreenCanvas', class OffscreenCanvas {
      constructor(w, h) {
        offscreenSizes.set(this, {
          width: normalizeCanvasLength(w, 0),
          height: normalizeCanvasLength(h, 0),
        });
      }
      get [Symbol.toStringTag]() { return 'OffscreenCanvas'; }
      get width() { return offscreenSizes.get(this).width; }
      set width(value) {
        offscreenSizes.get(this).width = normalizeCanvasLength(value, 0);
        const record = canvasRecords.get(this);
        if (record?.context2d) resetCanvasContextBitmap(record.context2d);
      }
      get height() { return offscreenSizes.get(this).height; }
      set height(value) {
        offscreenSizes.get(this).height = normalizeCanvasLength(value, 0);
        const record = canvasRecords.get(this);
        if (record?.context2d) resetCanvasContextBitmap(record.context2d);
      }
      getContext(kind, options) {
        return acquireCanvasContext(this, kind, options, 'offscreen-canvas', OffscreenCanvasRenderingContext2D);
      }
      convertToBlob(options = {}) {
        const record = ensureCanvasRecord(this, 'offscreen-canvas');
        const blob = emptyCanvasBlob(this, options?.type, record, 'convertToBlob');
        if (!blob) {
          return window.Promise.reject(
            new window.DOMException('The canvas width or height is 0.', 'IndexSizeError'),
          );
        }
        return window.Promise.resolve(blob);
      }
      transferToImageBitmap() {
        const record = ensureCanvasRecord(this, 'offscreen-canvas');
        recordCanvasCall(record, 'image', 'transferToImageBitmap');
        contextInternals.get(record.context2d)?.frame?.reject('bitmap-transfer');
        return { width: this.width, height: this.height, close() {} };
      }
    });
  }
}
installCanvasElements();

function serializedCanvasEvidence(element) {
  const record = canvasRecords.get(element);
  const w = normalizeCanvasLength(element.width, 300);
  const h = normalizeCanvasLength(element.height, 150);
  const internal = contextInternals.get(record?.context2d);
  let evidence;
  if (record?.kind === 'html-canvas' && element.isConnected) {
    if (internal?.frame) {
      if (internal.dimensions?.takeRecords().length) internal.frame.reject('attribute-resize');
      const recorded = internal.frame.evidence(w, h);
      const blocked = canvasFrameBlockReason(record);
      evidence = recorded.frame && blocked ? { frameUnavailable: blocked } : recorded;
    } else {
      evidence = { frameUnavailable: canvasFrameBlockReason(record) ?? 'unresolved-read' };
    }
  }
  return {
    kind: record?.kind ?? 'html-canvas',
    connected: element.nodeType === 1 ? Boolean(element.isConnected) : false,
    status: 'unrenderable',
    ...(evidence?.frame ? {} : { reason: 'canvas drawing not rasterized' }),
    ...evidence,
    intrinsicSize: { width: w, height: h },
    contextType: record?.contextType ?? null,
    contextRequests: record ? [...record.contextRequests] : [],
    unsupportedContextRequests: record ? [...record.unsupportedContextRequests] : [],
    controlTransferred: Boolean(record?.controlTransferred),
    calls: record
      ? {
          total: record.callTotal,
          byKind: sortedCountMap(record.callsByKind),
          byMethod: sortedCountMap(record.callsByMethod),
        }
      : { total: 0, byKind: {}, byMethod: {} },
    exports: record ? [...record.exports] : [],
    textMetrics: record
      ? { ...record.textMetrics }
      : { deterministic: 0, unresolved: 0 },
  };
}

function collectCanvases() {
  const out = [];
  const seen = new WeakSet();
  for (const element of window.document.querySelectorAll('canvas')) {
    seen.add(element);
    out.push({
      xpath: xpath(element),
      ...serializedCanvasEvidence(element),
    });
  }
  for (const record of trackedCanvases) {
    if (seen.has(record.canvas)) continue;
    seen.add(record.canvas);
    out.push(serializedCanvasEvidence(record.canvas));
  }
  return out;
}

installElementScrolling();
installViewportScrolling();

async function scrollViewportThrough() {
  if (!intersectionObservers.size) return { scrolled: false, positions: 0, scrollHeight: 0 };
  // Late timers can make the final document lose the boxes that caused
  // those timers. Plan the sweep from the pre-scroll document instead.
  const root = window.document.documentElement;
  const checkpoint = liveResizeEnabled && movedIntersections.size && root
    ? currentRectangle(root, xpath(root), 'extent') : null;
  const scrollHeight = checkpoint ?? pageScrollExtent('y', 'height');
  const maximum = Math.max(0, scrollHeight - height);
  if (maximum <= 0) return { scrolled: false, positions: 0, scrollHeight };
  const step = Math.max(200, Math.floor(height / 2));
  let positions = 0;
  for (let y = 0; y < maximum; y += step) {
    sweepViewportTo(y);
    positions += 1;
    await drainVirtualTimers(64);
    await hostTaskBoundary();
  }
  sweepViewportTo(maximum);
  positions += 1;
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  sweepViewportTo(0);
  await drainVirtualTimers(64);
  await hostTaskBoundary();
  return { scrolled: true, positions, scrollHeight };
}
reportAbsentWindowApi('getComputedStyle');
seedStorage();
installStorageReads();
installNavigatorState();
indexShippedElements();
installCreationProvenance();
installFetch();
installXhr();
installConnections();
installEditingCommandProbe();
installSecureContext();
installClipboard();
installFontLoading();
installIndexedDb();

function serializeMediaEvidence() {
  const images = [];
  const seen = new Set();
  const add = (element) => {
    if (seen.has(element)) return;
    seen.add(element);
    const connected = element.isConnected;
    const image = serializedImageEvidence(element);
    if (image) images.push({ xpath: connected ? xpath(element) : null, ...image });
  };
  const visit = (element) => {
    if (element.localName === 'img') add(element);
    for (const child of element.children) visit(child);
  };
  for (const child of window.document.documentElement.children) visit(child);
  for (const element of trackedImages) add(element);
  return { images };
}

installScriptObserver();
installWindowErrorHandlers();
indexInitialContent();
installParsedMarkupOwnership();
indexInitialChildren();
installDocumentMutationObserver();
installShadowRootObservation();
installMountObserver();

installMissingAccessorProbes();
installMissingBrowserApiProbes();
await runDocument(mappedDialog);

// What the settling phases reached. A phase that throws leaves its last completed step here.
function settlingProgress() {
  return {
    timerDrain: { fired: 0, remaining: 0, virtualNow: 0 },
    viewportScrollThrough: { scrolled: false, positions: 0, scrollHeight: 0 },
  };
}
// Applications often split rendering between microtasks and task-queue scheduler
// work. Alternate a host task yield with virtual-timer draining. A continuous
// interval or self-rescheduling timer reaches the explicit recurring-callback bound instead of hanging the process.
async function settleDocument(reached) {
  try {
    await hostTaskBoundary();
    reached.timerDrain = await drainVirtualTimers(512);
    await hostTaskBoundary();
    reached.viewportScrollThrough = await scrollViewportThrough();
    await drainRounds(reached, 2);
  } catch (error) {
    recordUncaughtError('settle-error', error);
  }
}
async function drainRounds(reached, rounds) {
  for (let round = 0; round < rounds; round += 1) {
    await hostTaskBoundary();
    reached.timerDrain = await drainVirtualTimers(512);
    await hostTaskBoundary();
  }
}

const progress = settlingProgress();
await settleDocument(progress);
await memoryCheckpoint('settled');

// A route probe drives the application one action at a time; each action settles before the next.
async function driveRouteProbe(reached) {
  try {
    const probeTarget = probeGlobalName ? window[probeGlobalName] : null;
    const drive = probeTarget?.__duiProbeInternalDrive;
    if (typeof drive === 'function') {
      for (let step = 0; step < 128; step += 1) {
        let action = null;
        try {
          action = drive();
        } catch (error) {
          recordUncaughtError('route-probe-drive-error', error);
          break;
        }
        if (!action) break;
        await drainRounds(reached, 3);
      }
    }
    const finalize = probeTarget?.__duiProbeInternalFinalize;
    if (typeof finalize === 'function') finalize();
  } catch (error) {
    recordUncaughtError('route-probe-finalize-error', error);
  }
}
await driveRouteProbe(progress);
await memoryCheckpoint('probe-complete');

// A queued task proves a deadline exists, not that we observed its result.
// A zero-delay continuation can also leave an already captured deadline
// unfinished. Retain earlier completed states and the independent horizon bit.
function earliestUnfinishedStateTime() {
  let incompleteFrom = Infinity;
  for (const timer of virtualTimers.values()) {
    incompleteFrom = Math.min(incompleteFrom, timer.stateTime);
    if (settleTime !== null && timer.stateTime - settleTime > TIME_STATE_HORIZON_MS) {
      markTimeStateBeyondHorizon();
    }
  }
  return incompleteFrom;
}
function offerTimeStates(incompleteFrom) {
  const sorted = [...postSettleStateTimes]
    .filter(time => time < incompleteFrom)
    .sort((a, b) => a - b);
  const times = sorted.slice(0, TIME_STATE_MAX_COUNT - 1);
  return { times, capped: sorted.length > times.length, options: timeStateOptions(times) };
}
function timeStateOptions(offeredTimes) {
  if (settleTime === null) return [];
  return [
    {
      id: 'settle',
      kind: 'settle',
      timeMs: settleTime,
      afterSettleMs: 0,
      quietMs: SETTLE_QUIET_MS,
      provenance: 'time:settle',
    },
    ...offeredTimes.map((timeMs) => ({
      id: executionTimeStateId('time', timeMs),
      kind: 'time',
      timeMs,
      afterSettleMs: timeMs - settleTime,
      provenance: executionTimeProvenance('time', timeMs),
    })),
  ];
}
function timeStateSelectionError(offeredTimes) {
  if (requestedSettleState) {
    if (settleTime === null) return 'screen-never-settled';
    return selectedTimeSnapshot ? null : 'settled-state-not-captured';
  }
  if (requestedTimeMs === null) return null;
  if (settleTime === null) return 'screen-never-settled';
  if (requestedTimeMs < settleTime) return 'time-before-settle';
  if (requestedTimeMs > settleTime) {
    if (requestedTimeMs - settleTime > TIME_STATE_HORIZON_MS) return 'beyond-virtual-horizon';
    if (!offeredTimes.includes(requestedTimeMs)) return 'not-an-offered-due-time';
  }
  return selectedTimeSnapshot ? null : 'time-state-not-captured';
}
function timeStateReport(snapshot, offered, selectionError, incompleteFrom) {
  // Work left inside the horizon was due before the bounded drain stopped. The
  // combined document may lack its effects, and those values carry no
  // time-dependent mark. Work only past the horizon is the explicit horizon limit.
  const unfinishedFromMs = settleTime !== null && Number.isFinite(incompleteFrom) &&
    incompleteFrom - settleTime <= TIME_STATE_HORIZON_MS
    ? incompleteFrom
    : null;
  return {
    selection: snapshot
      ? {
          id: snapshot.id,
          kind: snapshot.kind,
          timeMs: snapshot.timeMs,
          afterSettleMs: snapshot.afterSettleMs,
          quietMs: snapshot.quietMs,
          provenance: snapshot.provenance,
        }
      : null,
    selectionError,
    bounds: { maxStates: TIME_STATE_MAX_COUNT, horizonMs: TIME_STATE_HORIZON_MS },
    offered: offered.options,
    capped: offered.capped,
    beyondHorizon: timeStateBeyondHorizon,
    unfinishedFromMs,
    unknown: offered.capped || timeStateBeyondHorizon
      ? 'time-states-beyond-the-count-or-horizon-bound-are-unknown'
      : unfinishedFromMs !== null ? 'unfinished-timer-deadlines-are-unknown' : undefined,
  };
}

function inputReport() {
  return {
    html: path.resolve(htmlPath), root, projectRoot, baseUrl,
    ...(assetPrefix ? { assetPrefix } : {}), ...(sitePrefix ? { sitePrefix } : {}),
    isSecureContext: secureContext, width, height, fixedNow, seed,
    ...(state.virtualClock === true ? { virtualClock: true } : {}),
    ...(state.canvasFrame === true ? { canvasFrame: true } : {}),
    measurementRound: layoutMeasurements.round,
  };
}
function determinismReport() {
  return {
    schemaVersion: determinismSchemaVersion,
    fixedNow,
    seed: seed >>> 0,
    locale:
      (typeof state.environment?.language === 'string' && state.environment.language.trim())
        ? state.environment.language.trim()
        : (Intl.DateTimeFormat().resolvedOptions().locale || defaultLocale),
    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone || defaultTimezone,
    clockReads,
    randomReads,
  };
}
// The document as the selected time state recorded it, or as it is now.
function documentReport(snapshot, final) {
  return {
    elementCount: snapshot?.elementCount ?? countDocumentElements(),
    stylesheets: snapshot?.stylesheets ?? final.stylesheets,
    images: snapshot?.images ?? final.media.images,
    canvases: snapshot?.canvases ?? final.canvases,
    tree: snapshot?.tree ?? final.tree,
    html: snapshot?.html ?? window.document.documentElement.outerHTML,
    settledUrl: snapshot?.settledUrl ?? (window.location?.href ?? baseUrl),
    location: snapshot?.location ?? {
      href: window.location.href,
      pathname: window.location.pathname,
      search: window.location.search,
      hash: window.location?.hash ?? '',
    },
  };
}
// Bind each read to its own node in the selected snapshot. Read order and box
// lookup order differ (for example, deterministic text reads need no box).
function bindReadsToNodes(reads, lookups) {
  return reads.map(({ lookupIndex, ...read }) => {
    const lookup = lookups[lookupIndex];
    if ((read.status === 'unknown' || read.readTime) && lookup && lookup.xpath === read.xpath && lookup.settledXpath !== read.xpath) {
      read.settledXpath = lookup.settledXpath;
    }
    return read;
  });
}
function measurementReport(snapshot, lookups, reads) {
  return {
    round: layoutMeasurements.round,
    count: snapshot?.measurementReadCount ?? measurementReadCount,
    truncated: snapshot?.measurementReadsTruncated ?? measurementReadsTruncated,
    reads,
    viewportScrollReads: snapshot?.viewportScrollReads ?? viewportScrollReads,
    intersections: snapshot ? snapshot.intersections : intersectionEvidence(),
    lookupCount: snapshot?.boxLookupCount ?? boxLookupCount,
    lookups,
    unresolvedScrolls: snapshot?.unresolvedScrolls ?? unresolvedScrolls,
    elementScrollMoved: snapshot?.elementScrollMoved ?? hasElementScroll,
    pendingResizes: snapshot?.pendingResizes ?? pendingResizes,
    deliverySnapshot: snapshot ? snapshot.deliverySnapshot : deliverySnapshot,
    nonFiniteDimensions: snapshot ? snapshot.dimensionWrites : dimensionWriteEvidence(),
    nonFiniteAnswers: snapshot?.nonFiniteAnswers ?? nonFiniteLayoutAnswers,
    rectangleMisses: layoutMeasurements.followRectangleReads
      ? (snapshot?.rectangleMisses ?? rectangleMisses) : undefined,
  };
}
// A line breaker can measure a separator only after obtaining word
// widths. Shape both runs independently in the same live font batch.
// Keep observed strings first. Schedule shared separators before speculative
// word runs so a long list of phrases cannot crowd out every word gap.
function textProbeReport() {
  if (!repeatedProbePaths.size) return undefined;
  if (probeTexts.size) {
    for (const run of [' ', '\u00a0', ...probeWords]) {
      if (probeTexts.size >= 256) break;
      probeTexts.add(run);
    }
  }
  return { paths: [...repeatedProbePaths], texts: [...probeTexts] };
}
function failureReport(fatalError, elementCount) {
  if (!fatalError) return null;
  return {
    code: moduleError ? 'execution-module-error' : 'execution-runtime-error',
    error: fatalError,
    missingBrowserApis,
    partialElementCount: elementCount,
  };
}
function shellScriptReport() {
  if (!shellClassicScriptsMode) return undefined;
  return {
    ordering: 'document-order',
    externalExecuted: documentScriptCounts.external,
    failures: documentScriptFailures,
  };
}
function documentScriptReport(snapshot) {
  if (!documentScriptsMode) return undefined;
  return {
    ...(snapshot?.documentMutations ?? documentMutationEvidence()),
    executedInlineScriptCount: documentScriptCounts.inline,
    executedExternalScriptCount: documentScriptCounts.external,
    ...(documentScriptCounts.deferred ? { executedDeferredScriptCount: documentScriptCounts.deferred } : {}),
    failures: documentScriptFailures,
  };
}
function metricsReport(elementCount) {
  return {
    wallMs: Math.round((performance.now() - started) * 100) / 100,
    rssBytes: process.memoryUsage().rss,
    maxRssBytes: process.resourceUsage().maxRSS * 1024,
    elementCount,
  };
}
// Collecting evidence reads application objects, so the order of these fields is
// part of the behavior: a getter behind `probe` runs before `mount` is read.
function executionResult(dialog, progress) {
  const incompleteFrom = earliestUnfinishedStateTime();
  const final = {
    media: serializeMediaEvidence(),
    stylesheets: collectStylesheets(),
    canvases: collectCanvases(),
    tree: serializeDocumentTree(),
  };
  const offered = offerTimeStates(incompleteFrom);
  const selectionError = timeStateSelectionError(offered.times);
  const snapshot = selectionError === null ? selectedTimeSnapshot : null;
  const report = documentReport(snapshot, final);
  const fatalError = moduleError ?? uncaughtErrors[0] ?? null;
  const lookups = snapshot?.boxLookups ?? settledBoxLookups();
  const reads = bindReadsToNodes(snapshot?.measurementReads ?? measurementReads, lookups);
  return {
    textProbes: textProbeReport(),
    readTimeSnapshot: readTimeSnapshot && dimensionWrites.length ? readTimeSnapshot : undefined,
    input: inputReport(),
    determinism: determinismReport(),
    settledUrl: report.settledUrl,
    location: report.location,
    routing: snapshot?.routing ?? documentRouting(report.location),
    settled: settleTime !== null,
    completedWithoutFatalError: fatalError === null,
    failure: failureReport(fatalError, report.elementCount),
    moduleError,
    lifecycle: lifecycleEvidence,
    uncaughtErrors,
    errors,
    missingBrowserApis,
    network: snapshot?.network ?? network,
    clipboard,
    modules: [...moduleCache.keys()],
    probe: probeOutput(),
    mount: snapshot?.mount ?? mountEvidence(),
    storageReads: snapshot?.storageReads ?? runtimeStorageReads,
    html: report.html,
    preferredColorScheme,
    scriptAnimationCount: snapshot?.scriptAnimationCount ?? scriptAnimationCount,
    scriptEffects: snapshot?.scriptEffects ?? scriptEffects(),
    images: report.images,
    canvases: report.canvases,
    tree: report.tree,
    dialogActivation: dialog?.evidence(),
    stylesheets: report.stylesheets,
    fontFaces: snapshot?.fontFaces ?? fontFaceEvidence(),
    measurementReads: measurementReport(snapshot, lookups, reads),
    timerDrain: progress.timerDrain,
    settle: { quietMs: SETTLE_QUIET_MS, virtualTime: settleTime, pendingTimers: virtualTimers.size },
    timeStates: timeStateReport(snapshot, offered, selectionError, incompleteFrom),
    viewportScrollThrough: progress.viewportScrollThrough,
    shellScripts: shellScriptReport(),
    documentScripts: documentScriptReport(snapshot),
    metrics: metricsReport(report.elementCount),
    memory: memoryEvidence(),
  };
}
async function writeResult(result) {
  await memoryCheckpoint('output');
  result.memory = memoryEvidence();
  result.artifactReads = artifactConflict ? null : [...artifactReads.values()];
  mkdirSync(path.dirname(out), { recursive: true });
  writeFileSync(out, `${JSON.stringify(result)}\n`);
  window.close();
  console.log(JSON.stringify({ out, settled: result.settled, completedWithoutFatalError: result.completedWithoutFatalError, elements: result.metrics.elementCount, wallMs: result.metrics.wallMs, maxRssBytes: result.metrics.maxRssBytes, moduleError: moduleError?.message, pendingNetwork: result.network.pending.length }));
}
await hostTaskBoundary();
await memoryCheckpoint('before-serialization');
documentScriptObserver?.disconnect();
await writeResult(executionResult(mappedDialog, progress));
