// Classic scripts of the document, inline and external.
import { hostObserver } from '../host/observers.mts';
import { lstatSync, realpathSync } from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { checkIntegrity, classicScriptUrl } from '../document-scripts.mjs';
import { executableClassicScript } from './module-types.mts';
import { readArtifact, rootReal } from '../host/artifacts.mjs';
import { errors, recordThrown, serializeError } from '../host/error-handles.mts';
import { isElement } from '../host/node-type.mts';
import {
  baseUrl, documentScriptsMode, htmlPath, servedMode, shellClassicScriptsMode,
} from '../host/options.mts';
import { context, window } from '../host/sandbox.mjs';
import { documentBlobScripts } from './blob-mode.mts';
import { readBlobScript } from '../network/blob-urls.mts';
import { network } from '../network/ledger.mts';
import { scriptAddresses, servedAt } from '../network/served-origin.mts';
import { fetchLocal } from '../network/served-resources.mts';
import { runAsCurrentScript } from './current-script.mts';
import { isImportMap, takeImportMap } from './document-import-map.mts';
import { isModuleScript, runInsertedModule } from './document-modules.mts';
import { runInsertedScript } from './inserted-scripts.mts';
import { instantiateModule, loadDynamicHtmlModule } from './module-graph.mjs';

const executedScripts = new WeakSet();
export const documentScriptFailures = [];
export const documentScriptCounts = { inline: 0, external: 0, deferred: 0 };
function runWithCurrentScript(script, source, filename, recorded = false) {
  return runAsCurrentScript(script, () => vm.runInContext(source, context, {
    filename,
    importModuleDynamically: async (spec, _, attributes) => {
      if (recorded) {
        documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-import-unproven' });
        throw new TypeError('Recorded classic scripts cannot import modules');
      }
      return loadDynamicHtmlModule(spec, filename, attributes);
    },
  }));
}
export function executeInlineScript(script, source = null) {
  if (executedScripts.has(script)) return;
  if (!executableClassicScript(script)) return;
  executedScripts.add(script);
  try {
    runWithCurrentScript(script, source ?? script.textContent ?? '', path.resolve(htmlPath));
    if (documentScriptsMode) documentScriptCounts.inline += 1;
  } catch (error) {
    const serialized = recordThrown(error, { type: 'script-error' });
    if (documentScriptsMode) documentScriptFailures.push({ ...serialized, type: 'inline-script-error' });
  }
}
export function executeExternalClassicScript(script, initialUrl, recorded, deferred = false) {
  if (executedScripts.has(script) || !executableClassicScript(script)) return;
  executedScripts.add(script);
  const src = script.getAttribute('src') ?? '';
  const base = initialUrl === undefined ? null : window.document.querySelector('base[href]');
  const url = classicScriptUrl(script, base, window, baseUrl);
  if (url?.protocol === 'blob:') {
    const reason = 'blob URL unavailable for document scripts';
    network.pending.push({ url: 'blob:', type: 'script', source: 'unavailable', reason });
    documentScriptFailures.push({ type: 'external-script-unavailable', reason });
    return;
  }
  if (documentScriptsMode && initialUrl !== undefined && url?.href !== initialUrl) {
    documentScriptFailures.push({ type: 'external-script-unavailable', reason: 'script-url-changed' });
    return;
  }
  if (!url || url.username || url.password ||
      (recorded ? url.href !== recorded.href : url.origin !== new URL(baseUrl).origin)) {
    network.pending.push({ url: src, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'not-same-origin' });
    return;
  }
  const file = recorded ? url.href : fetchLocal(url.href, documentScriptsMode, 'script');
  if (!file) {
    network.pending.push({ url: url.href, type: 'script', source: 'unavailable' });
    documentScriptFailures.push({ type: 'external-script-unavailable', src, reason: 'no-local-artifact-file' });
    return;
  }
  // An input that cannot be read is no exception of the page.
  let isRead = false;
  try {
    let source = recorded?.source;
    if (deferred) {
      const bytes = readArtifact(file);
      checkIntegrity(bytes, script.getAttribute('integrity'));
      source = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    }
    network.answered.push(recorded
      ? { url: url.href, type: 'script', source: 'recorded-script', sha256: recorded.sha256 }
      : { url: url.href, type: 'script', source: 'local-file', file });
    source ??= readArtifact(file, 'utf8');
    isRead = true;
    runWithCurrentScript(script, source, file, !!recorded);
    const served = servedAt(file);
    if (served) scriptAddresses.add(served.url);
    if (deferred) documentScriptCounts.deferred += 1;
    documentScriptCounts.external += 1;
  } catch (error) {
    const extra = { type: 'script-error', src };
    const serialized = isRead ? recordThrown(error, extra) : serializeError(error, extra);
    if (!isRead) errors.push(serialized);
    documentScriptFailures.push({ ...serialized, type: 'external-script-error' });
  }
}
export function readScriptRecord(name, limit) {
  const dir = path.join(rootReal, 'dui-scripts');
  const file = path.join(dir, name);
  if (!lstatSync(dir).isDirectory() || realpathSync(file) !== file) throw new Error('script-path');
  const info = lstatSync(file);
  if (!info.isFile() || info.size > limit) throw new Error('script-size');
  const bytes = readArtifact(file);
  if (bytes.length !== info.size) throw new Error('script-size');
  return bytes;
}

function insertExternalClassicScript(script) {
  if (executedScripts.has(script) || !executableClassicScript(script)) return;
  runInsertedScript(script, () => {
    const failuresBefore = documentScriptFailures.length;
    executeExternalClassicScript(script);
    const unavailable = documentScriptFailures.slice(failuresBefore)
      .find((failure) => failure.type === 'external-script-unavailable');
    if (!unavailable) return 'ran';
    // Only a running server says for sure that it has no such script.
    return servedMode && unavailable.reason === 'no-local-artifact-file' ? 'failed' : 'unknown';
  });
}
function insertModuleScript(script) {
  if (executedScripts.has(script)) return;
  executedScripts.add(script);
  runInsertedScript(script, () => runInsertedModule(script));
}
function insertBlobScript(script) {
  if (executedScripts.has(script)) return;
  const address = new URL(script.src);
  if (script.hasAttribute('integrity')) {
    network.pending.push({ type: 'script', url: 'blob:', reason: 'blob script integrity unavailable' });
    return;
  }
  if (isModuleScript(script)) {
    executedScripts.add(script);
    // Keep the selected module even if the element changes before its task.
    let mod;
    try {
      mod = instantiateModule(address.href);
    } catch {
      runInsertedScript(script, () => 'failed');
      return;
    }
    runInsertedScript(script, () => runInsertedModule(script, mod));
    return;
  }
  if (!executableClassicScript(script)) return;
  executedScripts.add(script);
  const answer = readBlobScript(window, address, { type: 'script', url: address.href }, true);
  runInsertedScript(script, () => {
    if (!answer || !('source' in answer)) return answer?.unavailable ? 'unknown' : 'failed';
    runWithCurrentScript(script, answer.source, address.href);
    return 'ran';
  });
}
export function installScriptObserver() {
  const scriptObserver = hostObserver(window, (records) => {
    const added = [];
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!isElement(node)) continue;
        if (node.localName === 'script') added.push(node);
        if (node.querySelectorAll) added.push(...node.querySelectorAll('script'));
      }
    }
    for (const script of added) {
      if (isImportMap(script)) takeImportMap(script);
      else if (documentBlobScripts && script.src?.startsWith('blob:')) insertBlobScript(script);
      else if (script.src?.startsWith('blob:')) {
        network.pending.push({ url: 'blob:', type: 'script', source: 'unavailable', reason: 'blob URL unavailable for document scripts' });
      }
      else if (isModuleScript(script)) insertModuleScript(script);
      else if (script.src) {
        if (shellClassicScriptsMode) insertExternalClassicScript(script);
        else network.pending.push({ url: script.src, type: 'script' });
      } else executeInlineScript(script);
    }
  });
  scriptObserver.observe(window.document, { childList: true, subtree: true });
}
