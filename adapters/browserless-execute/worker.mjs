#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { height, liveResizeEnabled, probeGlobalName } from './host/options.mjs';
import { state } from './host/artifacts.mjs';
import { hostTaskBoundary } from './host/task-boundary.mjs';
import { memoryCheckpoint } from './host/memory.mjs';
import { reportAbsentWindowApi, window } from './host/sandbox.mjs';
import {
  errors, installHostErrorHandlers, installWindowErrorHandlers, recordUncaughtError, serializeError,
} from './host/errors.mjs';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installPlatformGlobals, installRequestGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import {
  advanceVirtualTime, installDeterministicGlobals, lastMutationTime, virtualNow,
} from './time/clock.mjs';
import {
  SETTLE_QUIET_MS, markTimeStateBeyondHorizon, notePostSettleTime, settleAfterQuiet, settleTime,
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
import { installStorageReads, seedStorage } from './storage/web-storage.mjs';
import { installIndexedDb } from './storage/indexed-db.mjs';
import { installExternalResources } from './images/svg-image-resources.mjs';
import { xpath } from './dom/xpath.mjs';
import { installEventHandlerAttributes } from './dom/event-handler-attributes.mjs';
import { installDialogClose, mappedDialogActivation } from './dom/dialog.mjs';
import { installClipboard, installEditingCommandProbe, installSecureContext } from './dom/clipboard.mjs';
import { indexShippedElements, installCreationProvenance } from './provenance/elements.mjs';
import { installFontLoading } from './fonts/font-faces.mjs';
import { installGeometryInterfaces } from './canvas/geometry-interfaces.mjs';
import { installCanvasInterfaces } from './canvas/canvas-objects.mjs';
import { installScriptObserver } from './scripts/classic-scripts.mjs';
import { indexInitialContent, installParsedMarkupOwnership } from './document/runtime-additions.mjs';
import { indexInitialChildren } from './document/shell-content.mjs';
import { installRoutingEvidence } from './document/routing.mjs';
import {
  documentScriptObserver, installDocumentMutationObserver, installShadowRootObservation,
} from './document/document-mutations.mjs';
import { installMountObserver } from './document/mount.mjs';
import { runDocument } from './run/document-run.mjs';
import { installViewportGlobals } from './style/viewport.mjs';
import { installControlStateTracking, installCssomWriteTracking } from './style/cssom-writes.mjs';
import { captureInitialStyles } from './style/stylesheets.mjs';
import { installPopovers } from './dom/popover-host.mjs';
import { installScriptAnimations } from './time/script-animations.mjs';
import { movedIntersections } from './layout/reused-layouts.mjs';
import { currentRectangle } from './layout/live-rectangles.mjs';
import { installMeasuredGeometry } from './layout/measured-geometry.mjs';
import { installResizeObserver } from './layout/resize-observer.mjs';
import { installIntersectionObserver, intersectionObservers } from './layout/intersection-observer.mjs';
import {
  installElementScrolling, installViewportScrolling, pageScrollExtent, sweepViewportTo,
} from './layout/scrolling.mjs';
import { installInnerOuterText } from './dom/inner-text.mjs';
import { installImages } from './images/image-loading.mjs';
import { installSvgMeasurementBridge } from './svg/svg-geometry.mjs';
import { installCanvasContexts, installCanvasElements } from './canvas/canvas-elements.mjs';
import { captureRequestedTimeSnapshot } from './report/time-snapshot.mjs';
import { executionResult, writeResult } from './report/result.mjs';

installEventHandlerAttributes();
installRoutingEvidence();
installHostErrorHandlers();
installCssomWriteTracking();
installControlStateTracking();
captureInitialStyles();
installDeterministicGlobals();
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
await hostTaskBoundary();
await memoryCheckpoint('before-serialization');
documentScriptObserver?.disconnect();
await writeResult(executionResult(mappedDialog, progress));
