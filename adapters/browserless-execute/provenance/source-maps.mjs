// Source maps of the build, decoded lazily for provenance.
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { insideRoot, readArtifact } from '../host/artifacts.mjs';
import { projectRoot } from '../host/options.mjs';
import { servedAt } from '../network/served-origin.mts';

const sourceMapCache = new Map();
const BASE64_CHARS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const VLQ_SHIFTS = BASE64_CHARS.split('').reduce((out, char, index) => {
  out.set(char, index);
  return out;
}, new Map());
function decodeVlq(text, position, end) {
  let result = 0;
  let shift = 0;
  let continuation = true;
  while (continuation && position.index < end) {
    const digit = VLQ_SHIFTS.get(text[position.index++]);
    if (digit === undefined) throw new Error('invalid source-map VLQ digit');
    continuation = Boolean(digit & 32);
    result += (digit & 31) << shift;
    shift += 5;
  }
  const negative = result & 1;
  result >>= 1;
  return negative ? -result : result;
}
// Minified bundles can have millions of segments on the same generated line.
// Store four numbers per segment, without splitting the row into strings or
// allocating a growing JS array for every entry. NaN marks an unmapped span.
const mappingStride = 4;
function decodeMappings(mappings) {
  const lines = [];
  let source = 0;
  let originalLine = 0;
  let originalColumn = 0;
  const position = { index: 0 };
  for (const lineText of mappings.split(';')) {
    let generatedColumn = 0;
    if (!lineText) {
      lines.push(null);
      continue;
    }
    let count = 1;
    for (let i = 0; i < lineText.length; i++) {
      if (lineText[i] === ',') count++;
    }
    const line = new Float64Array(count * mappingStride);
    position.index = 0;
    for (let i = 0; i < line.length; i += mappingStride) {
      const comma = lineText.indexOf(',', position.index);
      const end = comma < 0 ? lineText.length : comma;
      generatedColumn += decodeVlq(lineText, position, end);
      line[i] = generatedColumn;
      if (position.index < end) {
        source += decodeVlq(lineText, position, end);
        originalLine += decodeVlq(lineText, position, end);
        originalColumn += decodeVlq(lineText, position, end);
        line[i + 1] = source;
        line[i + 2] = originalLine;
        line[i + 3] = originalColumn;
      } else {
        line[i + 1] = NaN;
      }
      position.index = end + 1; // Skip the optional name field.
    }
    lines.push(line);
  }
  return lines;
}
// ECMA-426 resolves a source against the address of its map. A server that serves the project by
// the paths of its files, as development servers do, so names the file.
function servedSource(sourceRoot, source, address) {
  if (!address || !projectRoot) return null;
  try {
    const { pathname } = new URL(`${sourceRoot ?? ''}${source}`, address);
    const file = path.join(projectRoot, decodeURIComponent(pathname));
    return existsSync(file) ? file : null;
  } catch {
    return null;
  }
}
function normalizeMappedSource(sourceRoot, source, mapFile, address) {
  const served = servedSource(sourceRoot, source, address);
  if (served) return served;
  let text = String(source ?? '');
  const rootText = String(sourceRoot ?? '');
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) {
    try {
      const url = new URL(text);
      if (url.protocol === 'file:') return fileURLToPath(url);
      text = decodeURIComponent(url.pathname || text);
    } catch {
      text = text.replace(/^[a-z][a-z0-9+.-]*:\/\//i, '');
    }
  }
  if (rootText && !rootText.endsWith('/') && /^[^/]/.test(text) && !rootText.endsWith(':')) {
    text = `/${text}`;
  }
  const combined = rootText && !/^[a-z][a-z0-9+.-]*:/i.test(text)
    ? `${rootText}${text}`
    : text;
  const cleaned = combined
    .replace(/^webpack:\/\/\/(?:\.\/)?/, '')
    .replace(/^webpack:\/\/(?:\.\/)?/, '')
    .replace(/^vite:\/\/(?:\.\/)?/, '')
    .replace(/^\.\//, '');
  const candidates = [];
  if (cleaned.startsWith('/')) candidates.push(path.normalize(cleaned));
  candidates.push(path.resolve(path.dirname(mapFile), cleaned));
  if (projectRoot) {
    candidates.push(path.resolve(projectRoot, cleaned.replace(/^\/+/, '')));
    const sourceIndex = cleaned.indexOf('/src/');
    if (sourceIndex >= 0) candidates.push(path.resolve(projectRoot, cleaned.slice(sourceIndex + 1)));
  }
  for (const candidate of candidates) {
    if (existsSync(candidate)) return path.normalize(candidate);
  }
  return path.normalize(candidates[0] ?? cleaned);
}
function loadSourceMap(file) {
  const known = sourceMapCache.get(file);
  if (known !== undefined) return known;
  const key = path.normalize(file);
  if (sourceMapCache.has(key)) return sourceMapCache.get(key);
  let decoded = null;
  try {
    const source = readArtifact(key, 'utf8');
    const match = /\/\/# sourceMappingURL=([^\s]+)\s*$/.exec(source) ?? /\/\*# sourceMappingURL=([^*]+)\*\/\s*$/.exec(source);
    let mapFile = `${key}.map`;
    let mapText = null;
    if (match) {
      const target = match[1];
      if (target.startsWith('data:')) {
        const comma = target.indexOf(',');
        const metadata = target.slice(0, comma);
        const body = target.slice(comma + 1);
        mapText = metadata.includes(';base64') ? Buffer.from(body, 'base64').toString('utf8') : decodeURIComponent(body);
      } else {
        const resolved = path.resolve(path.dirname(key), decodeURIComponent(target));
        if (insideRoot(resolved) && existsSync(resolved)) {
          mapFile = resolved;
          mapText = readArtifact(resolved, 'utf8');
        }
      }
    } else if (insideRoot(mapFile) && existsSync(mapFile)) {
      mapText = readArtifact(mapFile, 'utf8');
    }
    if (mapText) {
      const map = JSON.parse(mapText);
      if (typeof map.mappings === 'string' && Array.isArray(map.sources)) {
        decoded = {
          lines: decodeMappings(map.mappings),
          sources: map.sources.map((sourceName) => normalizeMappedSource(map.sourceRoot ?? '', sourceName, mapFile, servedAt(key)?.url)),
        };
      }
    }
  } catch {
    decoded = null;
  }
  sourceMapCache.set(key, decoded);
  return decoded;
}
export function lookupOriginal(file, line, column) {
  const map = loadSourceMap(file);
  const row = map?.lines?.[Math.max(0, line - 1)];
  if (!row?.length) return null;
  const generatedColumn = Math.max(0, column - 1);
  let low = 0;
  let high = row.length / mappingStride - 1;
  let answer = -1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    if (row[middle * mappingStride] <= generatedColumn) {
      answer = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  const offset = Math.max(0, answer) * mappingStride;
  const source = row[offset + 1];
  if (Number.isNaN(source)) return null;
  return {
    file: map.sources[source],
    line: row[offset + 2] + 1,
    column: row[offset + 3] + 1,
  };
}
