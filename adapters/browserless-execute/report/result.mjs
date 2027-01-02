// The execution result: every piece of evidence, assembled and written once.
import { hasLostCall } from '../host/page-objects.mts';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { defaultLocale, defaultTimezone, determinismSchemaVersion } from '../determinism.mts';
import { collectCanvases } from '../canvas/canvas-elements.mjs';
import {
  dimensionWriteEvidence,
  dimensionWrites,
  documentMutationEvidence,
} from '../document/mutation-handles.mts';
import { countDocumentElements, serializeDocumentTree } from '../document/document-tree.mjs';
import { serializeMediaEvidence } from '../document/media-evidence.mjs';
import { deliverySnapshot, mountEvidence } from '../document/mount-handles.mts';
import { documentRouting } from '../document/address-handles.mts';
import { pageAddress } from '../document/address-reads.mts';
import { sitePrefix } from '../document/observations.mts';
import { clipboard, secureContext } from '../dom/clipboard.mjs';
import { fontFaceEvidence } from '../fonts/font-evidence.mts';
import { artifactConflict, artifactReads, assetPrefix, state } from '../host/artifacts.mjs';
import { errors, loggedErrors, moduleError, reportedErrors, runtimeFaults, uncaughtErrors } from '../host/error-handles.mts';
import { endRun, memoryCheckpoint, memoryEvidence } from '../host/memory.mts';
import {
  baseUrl, documentScriptsMode, fixedNow, height, htmlPath, out, projectRoot, root, seed,
  servedMode, shellClassicScriptsMode, started, width,
} from '../host/options.mts';
import { unsupportedCalls } from '../host/unsupported-calls.mts';
import { missingBrowserApis, window } from '../host/sandbox.mjs';
import { wallClockNow } from '../host/wall-clock.mts';
import {
  bindReadsToNodes,
  layoutMeasurements,
  measurementReads,
  measurementReport,
  settledBoxLookups,
} from '../layout/past-reads.mts';
import { readTimeSnapshot, rectangleMisses, textProbeReport } from './replay-time.mts';
import { network } from '../network/ledger.mts';
import { servedInputs } from '../network/served-inputs.mts';
import { inputsBeforeWords } from '../run/opening-words.mts';
import { servedStatistics } from '../network/served-origin.mts';
import { signInReport } from '../run/sign-in.mts';
import { serverMessage, unprovenMessage } from '../run/update-client.mts';
import { documentScriptCounts, documentScriptFailures } from '../scripts/classic-scripts.mjs';
import { lifecycleEvidence } from '../scripts/lifecycle.mjs';
import { moduleCache } from '../scripts/module-graph.mjs';
import { runtimeStorageReads } from '../storage/web-storage.mjs';
import { collectStylesheets } from '../style/stylesheets.mjs';
import { preferredColorScheme } from '../style/window-facts/selected-media.mts';
import { clockReads } from '../time/instant-host.mts';
import { randomReads, unseededOperations } from '../time/randomness.mts';
import { scriptAnimationCount, scriptEffects } from '../time/opacity.mts';
import { SETTLE_QUIET_MS, settleTime } from '../time/time-states.mts';
import { pendingTasks } from '../time/timer-arguments.mts';
import { intersectionEvidence } from '../layout/intersection-options.mts';
import { hasElementScroll } from '../document/control-handles.mts';
import { unresolvedScrolls } from '../run/replay-gesture.mts';
import { currentErrors, failedScripts } from './page-errors.mts';
import { probeOutput } from './probe-output.mjs';
import { captureLastChange, selectedTimeSnapshot } from './time-snapshot.mjs';
import {
  chooseShownMoment, earliestUnfinishedStateTime, offerTimeStates, timeStateReport,
  timeStateSelectionError,
} from './time-state-report.mts';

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
    clockReads: clockReads(),
    randomReads,
    ...(unseededOperations.size ? { unseeded: [...unseededOperations].sort() } : {}),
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
    location: snapshot?.location ?? pageAddress(),
  };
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
    wallMs: Math.round((wallClockNow() - started) * 100) / 100,
    rssBytes: process.memoryUsage().rss,
    maxRssBytes: process.resourceUsage().maxRSS * 1024,
    elementCount,
  };
}
// Collecting evidence reads application objects, so the order of these fields is
// part of the behavior: a getter behind `probe` runs before `mount` is read.
export function executionResult(dialog, progress) {
  const incompleteFrom = earliestUnfinishedStateTime();
  const final = {
    media: serializeMediaEvidence(),
    stylesheets: collectStylesheets(),
    canvases: collectCanvases(),
    tree: serializeDocumentTree(),
  };
  const offered = offerTimeStates(incompleteFrom);
  const shown = chooseShownMoment(offered, incompleteFrom, captureLastChange);
  const selectionError = timeStateSelectionError(incompleteFrom);
  const snapshot = selectionError === null ? selectedTimeSnapshot : null;
  const report = documentReport(snapshot, final);
  const fatalError = currentErrors([moduleError, ...runtimeFaults].filter(Boolean))[0] ?? null;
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
    uncaughtErrors: currentErrors(uncaughtErrors),
    reportedErrors: currentErrors(reportedErrors),
    errors: currentErrors(errors),
    loggedErrors: currentErrors(loggedErrors),
    missingBrowserApis,
    unsupportedCalls: [...unsupportedCalls],
    network: snapshot?.network ?? network,
    clipboard,
    modules: [...moduleCache.keys()],
    probe: probeOutput(),
    mount: snapshot?.mount ?? mountEvidence(),
    signIn: signInReport(),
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
    measurementReads: measurementReport(snapshot, lookups, reads, {
      intersectionEvidence, dimensionWriteEvidence, hasElementScroll,
      unresolvedScrolls, deliverySnapshot, rectangleMisses,
    }),
    timerDrain: progress.timerDrain,
    settle: { quietMs: SETTLE_QUIET_MS, virtualTime: settleTime, pendingTimers: pendingTasks() },
    timeStates: timeStateReport(snapshot, offered, selectionError, incompleteFrom, shown),
    viewportScrollThrough: progress.viewportScrollThrough,
    shellScripts: shellScriptReport(),
    documentScripts: documentScriptReport(snapshot),
    metrics: metricsReport(report.elementCount),
    memory: memoryEvidence(),
  };
}
export async function writeResult(result, last = true, file = out) {
  if (hasLostCall()) endRun('host-code-failed', { name: 'HostCodeFailed', message: 'a call from the page did not come back' });
  await memoryCheckpoint('output');
  result.memory = memoryEvidence();
  if (servedMode) result.served = { message: serverMessage(), unprovenMessage: unprovenMessage(), inputs: servedInputs(), inputsBeforeWords, failedScripts: failedScripts(), missingPage: servedStatistics.missingPage };
  result.artifactReads = artifactConflict ? null : [...artifactReads.values()];
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, `${JSON.stringify(result)}\n`);
  if (last) window.close();
  console.log(JSON.stringify({ out, settled: result.settled, completedWithoutFatalError: result.completedWithoutFatalError, elements: result.metrics.elementCount, wallMs: result.metrics.wallMs, maxRssBytes: result.metrics.maxRssBytes, moduleError: moduleError?.message, pendingNetwork: result.network.pending.length }));
}
