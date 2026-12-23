#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
import { height, liveResizeEnabled, probeGlobalName } from './host/options.mjs';
import { state } from './host/artifacts.mjs';
import { hostTaskBoundary } from './host/task-boundary.mjs';
import { memoryCheckpoint } from './host/memory.mjs';
import { reportAbsentWindowApi, window } from './host/sandbox.mjs';
import { installHostErrorHandlers, installWindowErrorHandlers, recordUncaughtError } from './host/errors.mjs';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installPlatformGlobals, installRequestGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import { installDeterministicGlobals } from './time/clock.mjs';
import { installTimers } from './time/virtual-tasks.mjs';
import { installTimeObserver } from './time/time-mutations.mjs';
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
import { executionResult, writeResult } from './report/result.mjs';
import { drainVirtualTimers } from './time/drain.mjs';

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
