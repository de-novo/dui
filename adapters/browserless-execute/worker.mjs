#!/usr/bin/env node
// Sandboxed browserless execution worker. Generic: project-specific bootstrap data is an explicit input.
//
// Importing `host/sandbox.mjs` creates the document. Every other module only defines what
// the steps below install. Their order is part of the behavior: a later step can wrap what
// an earlier one installed, and mutation observers are notified in the order of creation.
// The facts about the window come first: the DOM engine keeps what it finds when it loads.
import './style/window-facts/environment.mts';
import './host/observer-events.mts';
import { state } from './host/artifacts.mjs';
import { endWithCaller } from './host/caller.mts';
import { hostTaskBoundary } from './host/task-boundary.mjs';
import { memoryCheckpoint } from './host/memory.mjs';
import { reportAbsentWindowApi, window } from './host/sandbox.mjs';
import { installObservers } from './host/observers.mts';
import { installHostErrorHandlers, installWindowErrorHandlers } from './host/errors.mjs';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installCrypto, installPlatformGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import { installPlatformNames } from './host/platform-names.mjs';
import { installStandardInterfaces } from './host/standard-interfaces.mts';
import { installFrames } from './host/frames.mjs';
import { installTimers } from './time/virtual-tasks.mjs';
import { installFocusFixup } from './time/focus-fixup.mjs';
import { installBroadcastChannel } from './time/broadcast-channel.mts';
import { installMessaging } from './time/messages.mjs';
import { installScheduler } from './time/scheduler.mjs';
import { installIdleCallbacks } from './time/idle-callbacks.mjs';
import { installPerformance } from './time/performance.mjs';
import { installLinkResources, installReferenceRelTokens } from './network/links.mjs';
import { installRequestGlobals } from './network/request-globals.mts';
import { disposeBlobURLs, installBlobURLs } from './network/blob-urls.mts';
import { installFetch } from './network/fetch.mjs';
import { installXhr } from './network/xhr.mts';
import { installConnections } from './network/connections.mjs';
import { installStorageReads, seedStorage } from './storage/web-storage.mjs';
import { installIndexedDb } from './storage/indexed-db.mjs';
import { installExternalResources } from './images/svg-image-resources.mjs';
import { installEventHandlerAttributes } from './dom/event-handler-attributes.mts';
import { installDialogClose, mappedDialogActivation } from './dom/dialog.mjs';
import { installBlobStreams } from './dom/blob-streams.mjs';
import { installClipboard, installEditingCommandProbe, installSecureContext } from './dom/clipboard.mjs';
import { indexShippedElements, installCreationProvenance } from './provenance/elements.mjs';
import { noteDrawing } from './run/page-scripts.mts';
import { installFontLoading } from './fonts/font-faces.mjs';
import { installGeometryInterfaces } from './canvas/geometry-interfaces.mjs';
import { installCanvasInterfaces } from './canvas/canvas-objects.mjs';
import { installScriptObserver } from './scripts/classic-scripts.mjs';
import { timerCode } from './scripts/timer-code.mjs';
import { indexInitialChildren } from './document/observations.mts';
import { installRoutingEvidence } from './document/address-handles.mts';
import {
  documentScriptObserver, installDocumentMutationObserver, installShadowRootObservation, installTimeObserver,
} from './document/mutation-handles.mts';
import { installMountObserver } from './document/mount-handles.mts';
import { runDocument } from './run/document-run.mjs';
import { installViewportGlobals } from './style/viewport.mjs';
import { installControlStateTracking, installCssomWriteTracking } from './style/cssom-writes.mjs';
import { captureInitialStyles } from './style/stylesheets.mjs';
import { installPopovers } from './dom/popover-host.mjs';
import { installScriptAnimations } from './time/script-animations.mjs';
import { installMeasuredGeometry } from './layout/measured-geometry.mjs';
import { installResizeObserver } from './layout/resize-observer.mjs';
import { installIntersectionObserver } from './layout/intersection-observer.mjs';
import { installElementScrolling, installViewportScrolling } from './layout/scrolling.mjs';
import { installInnerOuterText } from './dom/inner-text.mjs';
import { installImages } from './images/image-loading.mjs';
import { installSvgMeasurementBridge } from './svg/svg-geometry.mjs';
import { installCanvasContexts, installCanvasElements } from './canvas/canvas-elements.mjs';
import { executionResult, writeResult } from './report/result.mjs';
import { followServer } from './run/follow.mts';
import { installNavigation } from './run/navigation.mts';
import { signIn } from './run/sign-in.mts';
import { driveRouteProbe, settleDocument, settlingProgress } from './run/settle.mjs';
import { followMode, servedMode } from './host/options.mjs';

endWithCaller();
installObservers(window);
installEventHandlerAttributes();
installRoutingEvidence();
installHostErrorHandlers();
installCssomWriteTracking();
installControlStateTracking();
captureInitialStyles();
installCrypto();
installTimers(window, timerCode(window));
installFocusFixup();
installDialogClose();
const mappedDialog = mappedDialogActivation(state._duiDialog);
installPopovers();
installMessaging();
installBroadcastChannel();
installIdleCallbacks();
installScheduler();
installPerformance();
installTimeObserver();
installReferenceRelTokens();
installLinkResources();
installPlatformGlobals();
installStandardInterfaces();
installBlobStreams();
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
reportAbsentWindowApi('getComputedStyle');
seedStorage();
installStorageReads();
installNavigatorState();
indexShippedElements();
installCreationProvenance();
noteDrawing();
installFetch();
installBlobURLs(window);
installXhr();
installConnections();
installEditingCommandProbe();
installSecureContext();
installClipboard();
installFontLoading();
installIndexedDb();
installScriptObserver();
installWindowErrorHandlers();
indexInitialChildren();
installDocumentMutationObserver();
installShadowRootObservation();
installMountObserver();
// The probes answer only for what no step above installed.
installMissingAccessorProbes();
installMissingBrowserApiProbes();
installPlatformNames();
installFrames();
if (servedMode) installNavigation();

await runDocument(mappedDialog);
const progress = settlingProgress();
await settleDocument(progress);
await signIn(progress);
await memoryCheckpoint('settled');
await driveRouteProbe(progress);
await memoryCheckpoint('probe-complete');
await hostTaskBoundary();
await memoryCheckpoint('before-serialization');
const result = () => executionResult(mappedDialog, progress);
if (followMode) {
  await followServer(progress, (file) => writeResult(result(), false, file));
} else {
  documentScriptObserver?.disconnect();
  await writeResult(result());
}
disposeBlobURLs(window);
// An open connection to the server keeps the process alive.
if (servedMode) process.exit(0);
