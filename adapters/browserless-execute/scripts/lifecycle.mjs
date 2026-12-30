// The document lifecycle: script order, readiness and the load events.
import path from 'node:path';
import { classicScriptUrl, recordedScripts } from '../document-scripts.mjs';
import { executableClassicScript } from './module-types.mts';
import { observeMount } from '../document/mount-handles.mts';
import { artifactReads, assetPrefix, state } from '../host/artifacts.mjs';
import { moduleError, serializeError, setModuleError } from '../host/error-handles.mts';
import { tellException } from '../host/error-events.mts';
import { memoryCheckpoint } from '../host/memory.mts';
import {
  baseUrl, documentScriptsMode, htmlPath, servedMode, shellClassicScriptsMode,
} from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { hostTaskBoundary } from '../time/instant-host.mts';
import { documentBaseUrl } from '../network/served-resources.mts';
import {
  documentScriptFailures, executeExternalClassicScript, executeInlineScript, readScriptRecord,
} from './classic-scripts.mjs';
import { isImportMap, takeImportMap } from './document-import-map.mts';
import { instantiateInlineDocumentModule } from './document-modules.mts';
import { parseRest, parseTo } from './parser-position.mts';
import { instantiateModule, linkInlineModule, linkModule, moduleRecords } from './module-graph.mjs';

// The sandbox finishes loading the shipped DOM and local CSS before guest
// execution. One virtual readiness sequence covers every execution mode:
// parser-blocking classics run at `loading`, deferred classics and module
// scripts share one document-ordered queue at `interactive`, and readiness
// then progresses through DOMContentLoaded, `complete`, window load and
// pageshow. Each task boundary drains guest microtasks without advancing
// virtual timers. A parser-blocking script finds only what stands before its
// end (`parser-position.mts`). An asynchronous script runs in
// document order after DOMContentLoaded, before the load event.
export const lifecycleEvidence = { phases: [], events: [] };
const lifecycleScriptAttributes = ['src', 'type', 'async', 'defer', 'nomodule', 'crossorigin',
  'charset', 'integrity', 'attributionsrc'];
function lifecycleScriptSignature(script) {
  return JSON.stringify(lifecycleScriptAttributes.map(name => script.getAttribute(name)));
}
// A module evaluation never blocks the document queue: a top-level await
// continuation settles on its own input, as it does in a browser. A
// synchronous failure is readable from the module status at once; a later
// rejection is still surfaced instead of dropped.
function evaluateDocumentModule(mod) {
  const record = moduleRecords.get(mod);
  if (!record) throw new Error('module dependency was not instantiated');
  if (record.mod.status === 'evaluated') return;
  if (!record.evalPromise) {
    record.evalPromise = Promise.resolve(record.mod.evaluate());
    record.evalPromise.then(null, (error) => {
      tellException(error);
      if (!moduleError) setModuleError(serializeError(error, { type: 'module-error' }));
    });
  }
  if (record.mod.status === 'errored') throw record.mod.error;
}
export function documentLifecyclePlan() {
  const scripts = [...window.document.querySelectorAll('script')];
  const base = window.document.querySelector('base[href]');
  const scriptBase = documentBaseUrl();
  // Earlier scripts can change the base or a later src. Never substitute a
  // different file for the static document input that passed preflight.
  const initialUrls = new Map();
  const entries = [];
  let moduleIndex = 0;
  for (const script of scripts) {
    const isModule = script.getAttribute('type')?.trim().toLowerCase() === 'module';
    const classic = !isModule && executableClassicScript(script);
    const kind = isModule ? 'module' : classic ? 'classic' : isImportMap(script) ? 'importmap' : 'data';
    const external = script.hasAttribute('src');
    // Scheduling attributes have no effect on inline classics. Modules are
    // deferred unless asynchronous; asynchronous classic order is unproven.
    let scheduling = 'skip';
    if (kind === 'module') {
      scheduling = script.hasAttribute('async') ? 'async' : 'deferred';
    } else if (kind === 'classic') {
      if (!external) scheduling = 'parser';
      else if (script.hasAttribute('async')) scheduling = 'async';
      else if (script.hasAttribute('defer')) scheduling = 'deferred';
      else scheduling = 'parser';
    }
    let initialUrl = null;
    if (kind === 'classic' && external) {
      initialUrl = classicScriptUrl(script, base, window, baseUrl)?.href ?? null;
      initialUrls.set(script, initialUrl);
    }
    const address = kind === 'module' && external ? new URL(script.getAttribute('src'), scriptBase) : null;
    entries.push({
      script,
      kind,
      scheduling,
      external,
      signature: lifecycleScriptSignature(script),
      inlineSource: external ? null : (script.textContent ?? ''),
      initialUrl,
      moduleSrc: address && (assetPrefix || servedMode || address.protocol === 'blob:' ? address.href : address.pathname),
      moduleIndex: kind === 'module' ? moduleIndex++ : -1,
    });
  }
  let responses;
  if (documentScriptsMode && state._duiRecordedScripts) {
    // Validate all inputs before running even the first inline classic.
    try {
      const requests = [];
      for (const [script, href] of initialUrls) {
        const url = new URL(href);
        if (url.origin !== new URL(baseUrl).origin) requests.push({ script, url });
      }
      if (requests.length !== state._duiRecordedScripts) throw new Error('script-count');
      responses = recordedScripts(artifactReads.get('html:').sha256, requests, readScriptRecord);
    } catch (error) {
      const reason = /^script-[a-z-]+$/.test(error.message) ? error.message : 'script-package-unavailable';
      documentScriptFailures.push({ type: 'external-script-unavailable', source: 'recorded-script', reason });
      return null;
    }
  }
  if (documentScriptsMode) {
    const deferred = entries.filter(entry => entry.kind === 'classic' && entry.scheduling === 'deferred');
    if (entries.some(entry => entry.kind === 'classic' && entry.scheduling === 'async') ||
        deferred.length !== (state._duiDeferredScripts ?? 0) ||
        deferred.some(entry => responses?.has(entry.script) || entry.script.hasAttribute('charset') ||
          entry.script.hasAttribute('attributionsrc'))) {
      documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-order-unproven' });
      return null;
    }
  }
  return { entries, initialUrls, responses, overrideEntry: null, skipDocumentModules: false };
}
function unchangedEntry(entry) {
  if (!documentScriptsMode || !entry.script) return true;
  const script = entry.script;
  if (!script.isConnected || script.ownerDocument !== window.document ||
      lifecycleScriptSignature(script) !== entry.signature) {
    documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-changed' });
    return false;
  }
  return true;
}
async function executeClassicEntry(plan, entry) {
  if (!unchangedEntry(entry)) return false;
  const script = entry.script;
  if (entry.external) {
    if (!documentScriptsMode && !shellClassicScriptsMode) return true;
    const failuresBefore = documentScriptFailures.length;
    executeExternalClassicScript(script, entry.initialUrl, plan.responses?.get(script),
      entry.scheduling === 'deferred');
    if (documentScriptsMode && documentScriptFailures.length) return false;
    await hostTaskBoundary();
    // A script whose input failed fires error in a browser, never load.
    if (documentScriptFailures.length === failuresBefore) {
      script.dispatchEvent(new window.Event('load'));
      await hostTaskBoundary();
    }
  } else {
    executeInlineScript(script, entry.inlineSource);
    if (documentScriptsMode && documentScriptFailures.length) return false;
  }
  await hostTaskBoundary();
  return true;
}
async function executeModuleEntry(entry) {
  if (!unchangedEntry(entry)) return false;
  // Mount evidence belongs to the module graph, not the classic prelude.
  observeMount();
  let mod;
  if (entry.inlineSource !== null) {
    mod = instantiateInlineDocumentModule(entry.inlineSource, entry.moduleIndex);
    await linkInlineModule(mod, path.resolve(htmlPath));
  } else {
    mod = instantiateModule(entry.moduleSrc, null, 'entry');
    await linkModule(mod);
  }
  await memoryCheckpoint('module-linked');
  evaluateDocumentModule(mod);
  await memoryCheckpoint('module-evaluated');
  await hostTaskBoundary();
  if (entry.script?.hasAttribute('src')) {
    entry.script.dispatchEvent(new window.Event('load'));
    await hostTaskBoundary();
  }
  return true;
}
// Runs the entries of one queue in document order. False means the document stopped.
async function executeQueue(plan, scheduling) {
  for (const entry of plan.entries) {
    if (entry.scheduling !== scheduling) continue;
    if (entry.kind === 'module') {
      if (plan.skipDocumentModules) continue;
      if (!await executeModuleEntry(entry)) return false;
    } else if (!await executeClassicEntry(plan, entry)) return false;
  }
  return true;
}
// Answers `readyState` with the phase of this lifecycle until `restore` is called.
function controlReadiness(doc) {
  const ready = Object.getOwnPropertyDescriptor(doc, 'readyState');
  let phase = 'loading';
  Object.defineProperty(doc, 'readyState', { configurable: true, get: () => phase });
  lifecycleEvidence.phases.push('loading');
  return {
    setPhase(next) {
      phase = next;
      lifecycleEvidence.phases.push(next);
    },
    dispatch(target, targetName, type, event, extra = {}) {
      lifecycleEvidence.events.push({ type, target: targetName, readyState: phase, ...extra });
      target.dispatchEvent(event);
    },
    restore() {
      if (ready) Object.defineProperty(doc, 'readyState', ready);
      else delete doc.readyState;
    },
  };
}
export async function executeDocumentLifecycle(plan) {
  const doc = window.document;
  const readiness = controlReadiness(doc);
  try {
    for (const entry of plan.entries) {
      if (entry.kind === 'importmap') takeImportMap(entry.script);
      if (entry.kind === 'classic' && entry.scheduling === 'parser') {
        parseTo(entry.script);
        // Observers of the page hear of the new nodes before the script runs:
        // https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-incdata
        await hostTaskBoundary();
        if (!await executeClassicEntry(plan, entry)) return;
      }
    }
    parseRest();
    readiness.setPhase('interactive');
    readiness.dispatch(doc, 'document', 'readystatechange', new window.Event('readystatechange'));
    await hostTaskBoundary();
    if (!await executeQueue(plan, 'deferred')) return;
    if (plan.overrideEntry && !await executeModuleEntry(plan.overrideEntry)) return;
    // Without a module graph the mount boundary still precedes the events.
    observeMount();
    readiness.dispatch(doc, 'document', 'DOMContentLoaded', new window.Event('DOMContentLoaded', { bubbles: true }));
    await hostTaskBoundary();
    if (!await executeQueue(plan, 'async')) return;
    readiness.setPhase('complete');
    readiness.dispatch(doc, 'document', 'readystatechange', new window.Event('readystatechange'));
    await hostTaskBoundary();
    readiness.dispatch(window, 'window', 'load', new window.Event('load'));
    await hostTaskBoundary();
    readiness.dispatch(window, 'window', 'pageshow', new window.PageTransitionEvent('pageshow', { persisted: false }),
      { persisted: false });
    await hostTaskBoundary();
  } finally {
    parseRest();
    readiness.restore();
  }
}
