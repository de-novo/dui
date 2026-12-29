// Runs the bootstrap, the document scripts and the module graph of one execution.
import path from 'node:path';
import { observeMount } from '../document/mount-handles.mts';
import { archivedClassicBoot } from '../document/observations.mts';
import { assetPrefix, moduleLoadError, readArtifact, state } from '../host/artifacts.mjs';
import { serializeError, setModuleError } from '../host/error-handles.mts';
import { memoryCheckpoint } from '../host/memory.mts';
import {
  bootstrapPath, documentScriptsMode, entryOverride, servedMode, shellClassicScriptsMode,
} from '../host/options.mjs';
import { define, window } from '../host/sandbox.mjs';
import { documentScriptCounts } from '../scripts/classic-scripts.mjs';
import { documentLifecyclePlan, executeDocumentLifecycle } from '../scripts/lifecycle.mjs';

// Runs the bootstrap, the document scripts and the module graph. A failure is evidence, not a crash.
export async function runDocument(dialog) {
  try {
    // Linked author CSS is part of the document input. jsdom loads it
    // asynchronously through the local resource interceptor; wait for the
    // document load boundary (bounded by the execution watchdog) before running
    // app code so measurement reads cannot race that input.
    if (window.document.readyState !== 'complete') {
      await new Promise((resolve) => {
        window.addEventListener('load', resolve, { once: true });
      });
    }
    await memoryCheckpoint('document-loaded');
    runBootstrap();
    // Document scripts and module graphs share one document lifecycle: parser
    // classics, the document-ordered deferred queue, readiness events, and
    // asynchronous scripts in the order the HTML Standard defines for them.
    // An archived document can start its entire client graph inside a
    // classic script. Its first mount may precede the next task boundary.
    if (archivedClassicBoot) observeMount();
    const lifecyclePlan = documentLifecyclePlan();
    if (lifecyclePlan) {
      if (entryOverride) overrideDocumentEntry(lifecyclePlan);
      await executeDocumentLifecycle(lifecyclePlan);
      dialog?.activate();
    }
    await memoryCheckpoint('document-scripts');
    // A server can answer for a route with a page that has no script at all.
    if (!entryOverride && !servedMode) requireScriptEntry(lifecyclePlan);
  } catch (error) {
    setModuleError(serializeError(error, { type: 'module-error' }));
  }
}
// A bootstrap is explicit input, not a framework special case. Build tools that
// emit hydration data can supply it here without changing the executor.
function runBootstrap() {
  if (!bootstrapPath) return;
  // A bootstrap could replace a deferred request before the queue is bound.
  if (documentScriptsMode && state._duiDeferredScripts) throw new Error('deferred-bootstrap-unproven');
  define('__browserlessState', state);
  window.eval(readArtifact(path.resolve(bootstrapPath), 'utf8', 'bootstrap'));
}
function overrideDocumentEntry(lifecyclePlan) {
  if (assetPrefix) throw moduleLoadError('mounted assets require document-owned scripts');
  lifecyclePlan.overrideEntry = {
    script: null,
    kind: 'module',
    scheduling: 'deferred',
    external: false,
    inlineSource: null,
    moduleSrc: entryOverride,
    moduleIndex: -1,
  };
  lifecyclePlan.skipDocumentModules = true;
}
function requireScriptEntry(lifecyclePlan) {
  const hasModuleEntry = lifecyclePlan?.entries.some((entry) => entry.kind === 'module') ?? false;
  const hasClassicBootScript = lifecyclePlan?.entries.some((entry) => entry.kind === 'classic') ?? false;
  if (!hasModuleEntry && !documentScriptsMode && !hasClassicBootScript &&
      !(shellClassicScriptsMode && documentScriptCounts.external > 0)) {
    throw new Error('no module script entry in HTML');
  }
}
