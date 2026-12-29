// The report of one exact virtual time, captured while its nodes are connected.
import { collectCanvases } from '../canvas/canvas-elements.mjs';
import { documentMutationEvidence } from '../document/mutation-handles.mts';
import { countDocumentElements, serializeDocumentTree } from '../document/document-tree.mjs';
import { serializeMediaEvidence } from '../document/media-evidence.mjs';
import { mountEvidence } from '../document/mount-handles.mts';
import { documentRouting } from '../document/address-handles.mts';
import { pageAddress } from '../document/address-reads.mts';
import { fontFaceEvidence } from '../fonts/font-evidence.mts';
import { baseUrl } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { hostTaskBoundary } from '../host/task-boundary.mjs';
import { settledBoxLookups } from '../layout/box-lookups.mjs';
import { dimensionWriteEvidence } from '../layout/dimension-writes.mjs';
import { intersectionEvidence } from '../layout/intersection-observer.mjs';
import { rectangleMisses } from '../layout/live-rectangles.mjs';
import { forgetPastReads } from '../layout/past-reads.mts';
import {
  measurementReads, measurementReadsTruncated, nonFiniteLayoutAnswers, reportedReadCount,
  pendingResizes, viewportScrollReads,
} from '../layout/reads.mjs';
import { reportedLookupCount } from '../layout/replay.mjs';
import { hasElementScroll } from '../layout/scroll-state.mjs';
import { unresolvedScrolls } from '../layout/scrolling.mjs';
import { deliverySnapshot } from '../layout/snapshot-exchange.mjs';
import { network } from '../network/ledger.mts';
import { captureReplayTime, markRestCaptured, restCaptured, selectedTimeSnapshot } from './replay-time.mts';
import { runtimeStorageReads } from '../storage/web-storage.mjs';
import { collectStylesheets } from '../style/stylesheets.mjs';
import { deliverTimers } from '../time/delivery-host.mts';
import { lastMutationTime } from '../time/instant-host.mts';
import { scriptAnimationCount, scriptEffects } from '../time/script-animations.mjs';
import { restingChange } from '../time/shown-time.mts';
import {
  SETTLE_QUIET_MS, executionTimeProvenance, executionTimeStateId, requestedSettleState,
  offeredStateTimes, requestedShownState, requestedTimeMs, settleTime, TIME_STATE_HORIZON_MS,
} from '../time/time-states.mts';

export { restCaptured, selectedTimeSnapshot };

function captureExecutionTimeSnapshot(kind, timeMs) {
  forgetPastReads();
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
    quietMs: Math.max(0, timeMs - lastMutationTime()),
    provenance: executionTimeProvenance(kind, timeMs),
    settledUrl: window.location?.href ?? baseUrl,
    location: pageAddress(),
    html: window.document.documentElement.outerHTML,
    elementCount: countDocumentElements(),
    scriptAnimationCount,
    scriptEffects: scriptEffects(),
    images: media.images,
    canvases: collectCanvases(),
    tree: serializeDocumentTree(true),
    documentMutations: documentMutationEvidence(),
    routing: documentRouting(pageAddress()),
    mount: mountEvidence(),
    // The network ledgers are append-only. Storage entries aggregate
    // repeated reads in place, so copy their counters at this instant.
    network: {
      answered: network.answered.slice(),
      failed: network.failed.slice(),
      pending: network.pending.slice(),
      ...(network.workers ? { workers: network.workers.map(worker => ({ ...worker })) } : {}),
    },
    storageReads: runtimeStorageReads.map(entry => ({ ...entry })),
    stylesheets: collectStylesheets(),
    fontFaces: fontFaceEvidence(),
    measurementReadCount: reportedReadCount(),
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
    boxLookupCount: reportedLookupCount(),
    boxLookups: settledBoxLookups(),
  };
  captureReplayTime(snapshot);
}
export async function captureRequestedTimeSnapshot(kind, timeMs) {
  const selected = kind === 'settle'
    ? requestedSettleState || requestedShownState || requestedTimeMs === timeMs
    : kind === 'time' && timeMs === requestedTimeMs;
  if (!selected) return;
  await hostTaskBoundary();
  captureExecutionTimeSnapshot(kind, timeMs);
}
/**
 * Replaces the settled state by the page as it rests, before the first work past the horizon runs.
 */
export async function captureRest() {
  if (!requestedShownState || restCaptured) return;
  const { times, capped } = offeredStateTimes(Infinity);
  const timeMs = capped ? undefined : restingChange(times, settleTime, TIME_STATE_HORIZON_MS);
  if (timeMs === undefined) return;
  await hostTaskBoundary();
  captureExecutionTimeSnapshot('time', timeMs);
  selectedTimeSnapshot.quietMs = SETTLE_QUIET_MS;
  markRestCaptured();
}
/**
 * Replaces the settled state by the document after its last change, at `timeMs`. The viewport has
 * been scrolled through by then, so what appears on scrolling is there. No work is left that
 * could change the page, so it is as quiet as a settled one.
 */
export function captureLastChange(timeMs) {
  captureExecutionTimeSnapshot(timeMs === settleTime ? 'settle' : 'time', timeMs);
  selectedTimeSnapshot.quietMs = SETTLE_QUIET_MS;
  // Scripts may have measured an element before a late change. The marks keep its last size from
  // answering that read. They are no part of the shown page.
  selectedTimeSnapshot.tree = serializeDocumentTree();
}

export const drainVirtualTimers = deliverTimers.bind(null, captureRequestedTimeSnapshot, captureRest);
