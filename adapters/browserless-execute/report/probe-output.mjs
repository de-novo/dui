// The value of an explicit probe global, with functions and stacks traced to the build.
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { insideRoot, readArtifact } from '../host/artifacts.mjs';
import { probeGlobalName, root } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { lookupOriginal } from '../provenance/source-maps.mjs';

function serializeProbeValue(value, depth = 0, seen = new Set()) {
  if (value === null || typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') return value;
  if (value === undefined) return { kind: 'undefined' };
  if (typeof value === 'bigint') return { kind: 'bigint', text: value.toString() };
  if (typeof value === 'symbol') return { kind: 'symbol', text: String(value) };
  if (typeof value === 'function') {
    let source = '';
    try { source = Function.prototype.toString.call(value); } catch { source = ''; }
    return { kind: 'function', name: value.name || '', source };
  }
  if (typeof value !== 'object') return { kind: typeof value, text: String(value) };
  if (seen.has(value)) return { kind: 'circular' };
  if (depth > 48) return { kind: 'depth-limit' };
  seen.add(value);
  try {
    if (Array.isArray(value)) {
      return value.slice(0, 512).map((item) => serializeProbeValue(item, depth + 1, seen));
    }
    if (value instanceof Promise) return { kind: 'promise' };
    const out = {};
    for (const key of Object.keys(value).slice(0, 256)) {
      if (key.startsWith('__duiProbeInternal')) continue;
      out[key] = serializeProbeValue(value[key], depth + 1, seen);
    }
    return out;
  } finally {
    seen.delete(value);
  }
}

function artifactJavaScriptFiles() {
  const out = [];
  const scan = (directory, depth) => {
    if (depth > 3 || out.length >= 512) return;
    let entries = [];
    try { entries = readdirSync(directory, { withFileTypes: true }); } catch { return; }
    entries.sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const file = path.join(directory, entry.name);
      if (entry.isDirectory()) scan(file, depth + 1);
      else if (/\.m?js$/.test(entry.name)) out.push(file);
      if (out.length >= 512) return;
    }
  };
  scan(root, 0);
  return out;
}

let artifactJsCache = null;
function artifactJavaScriptSources() {
  if (artifactJsCache) return artifactJsCache;
  artifactJsCache = [];
  for (const file of artifactJavaScriptFiles()) {
    try {
      const text = readArtifact(file, 'utf8');
      if (text.length <= 8 * 1024 * 1024) artifactJsCache.push({ file, text });
    } catch { /* absent or unreadable files stay unavailable */ }
  }
  return artifactJsCache;
}

function lineColumnAt(text, index) {
  let line = 1;
  let lineStart = 0;
  for (let at = 0; at < index; at += 1) {
    if (text.charCodeAt(at) === 10) {
      line += 1;
      lineStart = at + 1;
    }
  }
  return { line, column: index - lineStart + 1 };
}

function annotateFunctionProbe(value) {
  if (typeof value?.source !== 'string' || !value.source) return;
  const matches = [];
  for (const candidate of artifactJavaScriptSources()) {
    let at = candidate.text.indexOf(value.source);
    while (at >= 0) {
      matches.push({ file: candidate.file, index: at });
      at = candidate.text.indexOf(value.source, at + 1);
      if (matches.length > 8) break;
    }
    if (matches.length > 8) break;
  }
  const unique = [];
  for (const item of matches) {
    if (!unique.some((existing) => existing.file === item.file && existing.index === item.index)) unique.push(item);
  }
  if (unique.length === 1) {
    const [{ file, index }] = unique;
    const position = lineColumnAt(readArtifact(file, 'utf8'), index);
    value.generated = { file, ...position };
    const original = lookupOriginal(file, position.line, position.column);
    if (original) value.original = original;
    value.proof = 'unique-generated-function-source';
  } else {
    value.proof = unique.length === 0 ? 'generated-function-source-not-found' : 'ambiguous-generated-function-source';
  }
  delete value.source;
}

function annotateStackProbe(value) {
  if (typeof value?.stack !== 'string') return;
  const frames = [];
  for (const line of value.stack.split('\n')) {
    const match = /(file:\/\/[^\s)]+):(\d+):(\d+)/.exec(line);
    if (!match) continue;
    let file;
    try { file = fileURLToPath(match[1]); } catch { continue; }
    if (!insideRoot(file)) continue;
    const generated = { file, line: Number(match[2]), column: Number(match[3]) };
    const original = lookupOriginal(file, generated.line, generated.column);
    frames.push({ generated, ...(original ? { original } : {}) });
    if (frames.length >= 8) break;
  }
  if (frames.length) value.frames = frames;
  delete value.stack;
}

function annotateProbe(value, seen = new Set()) {
  if (!value || typeof value !== 'object' || seen.has(value)) return;
  seen.add(value);
  if (typeof value.source === 'string') annotateFunctionProbe(value);
  annotateStackProbe(value);
  if (Array.isArray(value)) {
    for (const item of value) annotateProbe(item, seen);
  } else {
    for (const key of Object.keys(value)) annotateProbe(value[key], seen);
  }
  seen.delete(value);
}

export function probeOutput() {
  if (!probeGlobalName) return undefined;
  try {
    const raw = window[probeGlobalName];
    // The diagnostic example uses the host's JSON serialization directly.
    if (process.env.DUI_JSON_PROBE === '1') return raw;
    const serialized = serializeProbeValue(raw);
    annotateProbe(serialized);
    return serialized;
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}
