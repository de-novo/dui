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
import './host/memory.mts';
import { define, reportAbsentWindowApi, window } from './host/sandbox.mjs';
import { scheduledAnswer } from './network/scheduled-connections.mts';
import { updateAnswer } from './network/update-requests.mts';
import { installObservers } from './host/observers.mts';
import { installHostErrorHandlers, installWindowErrorHandlers } from './host/error-handles.mts';
import { routeWorkerRejection, workerRejectionHandled } from './dedicated/rejections.mts';
import { installMissingAccessorProbes, installMissingBrowserApiProbes } from './host/missing-apis.mjs';
import { installCrypto, installPlatformGlobals } from './host/platform-globals.mjs';
import { installNavigatorState } from './host/navigator.mjs';
import { installPlatformNames } from './host/platform-names.mjs';
import { installStandardInterfaces } from './host/standard-interfaces.mts';
import { installFrames } from './host/frames.mjs';
import { installTimers, installIdleCallbacks } from './time/timer-arguments.mts';
import { installFocusFixup } from './time/focus-host.mts';
import { installBroadcastChannel, installMessaging } from './time/broadcast-channel.mts';
import { installPerformance } from './time/shown-time.mts';
import { installLinkResources, installReferenceRelTokens } from './network/links.mts';
import { installRequestGlobals } from './network/request-globals.mts';
import { disposeBlobURLs, installBlobURLs } from './network/blob-urls.mts';
import { installFetch, installXhr } from './host/page-objects.mts';
import { installConnections } from './network/connections.mts';
import { installStorageReads, seedStorage } from './storage/web-storage.mjs';
import { installIndexedDb } from './storage/indexed-db.mjs';
import { installExternalResources } from './images/svg-image-resources.mjs';
import { installEventHandlerAttributes } from './dom/event-handler-attributes.mts';
import { installDialogClose, mappedDialogActivation } from './dom/dialog.mjs';
import { installBlobStreams } from './dom/blob-streams.mjs';
import { installClipboard, installEditingCommandProbe, installSecureContext } from './dom/clipboard.mjs';
import { indexShippedElements, installCreationProvenance } from './provenance/elements.mjs';
import { noteDrawing } from './run/page-scripts.mts';
import { installFontLoading } from './fonts/font-faces.mts';
import { installGeometryInterfaces } from './canvas/geometry-interfaces.mjs';
import { installCanvasInterfaces } from './canvas/canvas-objects.mjs';
import { installScriptObserver } from './scripts/classic-scripts.mjs';
import { timerCode } from './scripts/timer-code.mjs';
import { indexInitialChildren } from './document/observations.mts';
import { installRoutingEvidence } from './document/address-handles.mts';
import {
  installDocumentMutationObserver, installShadowRootObservation, installTimeObserver,
} from './document/mutation-handles.mts';
import { installMountObserver } from './document/mount-handles.mts';
import { installViewportGlobals } from './style/viewport.mjs';
import { installControlStateTracking, installCssomWriteTracking } from './style/cssom-writes.mjs';
import { captureInitialStyles } from './style/stylesheets.mjs';
import { installPopovers } from './dom/popover-host.mjs';
import { installScriptAnimations } from './time/opacity.mts';
import { installMeasuredGeometry } from './run/replay-access.mts';
import { installIntersectionObserver, installResizeObserver } from './layout/intersection-options.mts';
import { installElementScrolling, installViewportScrolling } from './run/replay-gesture.mts';
import { installInnerOuterText } from './dom/inner-text.mjs';
import { installImages } from './images/image-loading.mjs';
import { installSvgMeasurementBridge } from './fonts/font-handles.mts';
import { installCanvasContexts, installCanvasElements } from './canvas/canvas-elements.mjs';
import { runDocument } from './run/page.mts';
import { installNavigation } from './run/navigation.mts';
import { servedMode } from './host/options.mts';

endWithCaller();
installObservers(window);
installEventHandlerAttributes();
installRoutingEvidence();
installHostErrorHandlers(routeWorkerRejection, workerRejectionHandled);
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
installFetch({ define, scheduledAnswer, updateAnswer, window });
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

/** Runs the document, or ends the process with the reason. */
async function runOrEnd() {
  // Node also ends, and as if all went well, when the page waits for something that never comes.
  const endless = () => {
    console.error(new Error('the page waits for something that never comes'));
    process.exit(1);
  };
  process.once('beforeExit', endless);
  try {
    await runDocument(mappedDialog);
    process.off('beforeExit', endless);
  } catch (error) {
    // The listeners for errors of the page would keep this one, and the process would end as if
    // all went well.
    console.error(error);
    process.exit(1);
  }
}
await runOrEnd();
disposeBlobURLs(window);
// An open connection to the server keeps the process alive.
if (servedMode) process.exit(0);
