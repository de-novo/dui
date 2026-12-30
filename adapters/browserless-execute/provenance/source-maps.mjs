// Source maps of the build, decoded lazily for provenance. Rust holds the decoded places.
import { existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { insideRoot, readArtifact } from '../host/artifacts.mjs';
import { projectRoot } from '../host/options.mts';
import { servedAt } from '../network/served-origin.mts';
import { putUnits, readUnits, rules } from '../worker-rules.mts';

const sourceMapCache = new Map();
const encodeInto = TextEncoder.prototype.encodeInto.bind(new TextEncoder());
function decodeMappings(mappings) {
  const length = Buffer.byteLength(mappings);
  const address = rules.dui_source_map_input(length);
  if (!address) return -1;
  encodeInto(mappings, new Uint8Array(rules.memory.buffer, address, length));
  return rules.dui_source_map_decode();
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
  const folder = path.dirname(mapFile);
  let first;
  for (let index = 0; ; index += 1) {
    putUnits(rootText + text + folder + (projectRoot ?? ''));
    const length = rules.dui_source_path(index, rootText.length, text.length, folder.length);
    if (!length) return first;
    const candidate = readUnits(rules.dui_source_answer(), length);
    if (existsSync(candidate)) return candidate;
    first ??= candidate;
  }
}
/** The path of `file` when the developer of this project wrote it, or null. */
export function ownFile(file) {
  if (!projectRoot) return null;
  putUnits(projectRoot + file);
  const length = rules.dui_source_own(projectRoot.length);
  return length ? readUnits(rules.dui_source_answer(), length) : null;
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
        const id = decodeMappings(map.mappings);
        if (id >= 0) decoded = {
          id,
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
  if (!map) return null;
  const address = rules.dui_source_map_find(map.id, line, column);
  if (!address) return null;
  const [source, originalLine, originalColumn] = new Int32Array(rules.memory.buffer, address, 3);
  return { file: map.sources[source], line: originalLine + 1, column: originalColumn + 1 };
}
