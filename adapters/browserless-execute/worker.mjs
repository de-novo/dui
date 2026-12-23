#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { defaultLocale, defaultTimezone, determinismSchemaVersion } from './determinism.mjs';
import {
  baseUrl, documentScriptsMode, fixedNow, height, htmlPath, liveResizeEnabled, out, probeGlobalName,
  projectRoot, root, seed, shellClassicScriptsMode, started, width,
} from './host/options.mjs';
import { artifactConflict, artifactReads, assetPrefix, state } from './host/artifacts.mjs';
import { hostTaskBoundary } from './host/task-boundary.mjs';
import { memoryCheckpoint, memoryEvidence } from './host/memory.mjs';
import { network } from './network/ledger.mjs';
import { missingBrowserApis, reportAbsentWindowApi, window } from './host/sandbox.mjs';
import {
  errors, installHostErrorHandlers, installWindowErrorHandlers, moduleError, recordUncaughtError,
  serializeError, uncaughtErrors,
} from './host/errors.mjs';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installPlatformGlobals, installRequestGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import {
  advanceVirtualTime, clockReads, installDeterministicGlobals, lastMutationTime, randomReads,
  virtualNow,
} from './time/clock.mjs';
import {
  SETTLE_QUIET_MS, TIME_STATE_HORIZON_MS, TIME_STATE_MAX_COUNT, executionTimeProvenance,
  executionTimeStateId, markTimeStateBeyondHorizon, notePostSettleTime, postSettleStateTimes,
  requestedSettleState, requestedTimeMs, settleAfterQuiet, settleTime, timeStateBeyondHorizon,
} from './time/time-states.mjs';
import {
  MAX_DISTANT_TIMER_DEPTH, beginVirtualTask, chooseVirtualTask, endVirtualTask, installTimers,
  runningCallbackStateTime, virtualTimers,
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
import { installExternalResources } from './images/svg-image-resources.mjs';
import { xpath } from './dom/xpath.mjs';
import { installEventHandlerAttributes } from './dom/event-handler-attributes.mjs';
import { installDialogClose, mappedDialogActivation } from './dom/dialog.mjs';
import {
  clipboard, installClipboard, installEditingCommandProbe, installSecureContext, secureContext,
} from './dom/clipboard.mjs';
import { indexShippedElements, installCreationProvenance } from './provenance/elements.mjs';
import { installFontLoading } from './fonts/font-faces.mjs';
import { installGeometryInterfaces } from './canvas/geometry-interfaces.mjs';
import { installCanvasInterfaces } from './canvas/canvas-objects.mjs';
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
  pendingResizes, viewportScrollReads,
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
import { settledBoxLookups } from './layout/box-lookups.mjs';
import { probeTexts, probeWords, repeatedProbePaths } from './layout/text-probes.mjs';
import { installMeasuredGeometry } from './layout/measured-geometry.mjs';
import { installResizeObserver } from './layout/resize-observer.mjs';
import {
  installIntersectionObserver, intersectionEvidence, intersectionObservers,
} from './layout/intersection-observer.mjs';
import {
  installElementScrolling, installViewportScrolling, pageScrollExtent, sweepViewportTo,
  unresolvedScrolls,
} from './layout/scrolling.mjs';
import { installInnerOuterText } from './dom/inner-text.mjs';
import { installImages, serializedImageEvidence, trackedImages } from './images/image-loading.mjs';
import { installSvgMeasurementBridge } from './svg/svg-geometry.mjs';
import { collectCanvases, installCanvasContexts, installCanvasElements } from './canvas/canvas-elements.mjs';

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
installInnerOuterText();
installIntersectionObserver();
reportAbsentWindowApi('MutationObserver');
installImages();
installExternalResources();
installSvgMeasurementBridge();
installGeometryInterfaces();
installCanvasInterfaces();
installCanvasContexts();
installCanvasElements();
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
