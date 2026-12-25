// Where each element came from: the shipped document or a creating call in the build.
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { xpath } from '../dom/xpath.mjs';
import { insideRoot } from '../host/artifacts.mjs';
import { documentScriptsMode, htmlPath, servedMode } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { servedAt } from '../network/served-origin.mts';
import { artifactFrames } from './frames.mts';
import { lookupOriginal } from './source-maps.mjs';
import { writtenPlace } from './written-places.mts';

// Runtime provenance evidence. Only the first artifact frame is retained; full creation
// stacks are transient evidence inputs, never a per-element live copy.
export const elementProvenance = new WeakMap();
export const shellElements = new WeakSet();
// DOM object identity survives moves and sibling removals. A clone with the
// same markup has no entry. Index each sibling list once, before app code runs.
export const shippedPaths = new WeakMap();
export function indexShippedElements() {
  {
    const siblingCounts = new WeakMap();
    for (const element of window.document.querySelectorAll('*')) {
      shellElements.add(element);
      if (!documentScriptsMode) continue;
      const parent = element.parentNode;
      let counts = siblingCounts.get(parent);
      if (!counts) siblingCounts.set(parent, counts = new Map());
      const tag = element.localName;
      const index = (counts.get(tag) ?? 0) + 1;
      counts.set(tag, index);
      shippedPaths.set(element, (shippedPaths.get(parent) ?? '') + '/' + tag + '[' + index + ']');
    }
  }
}

let creationListener = null;
/** Tells `listener` of each element that a script creates from now on, with the text of the stack. */
export function onElementCreated(listener) {
  creationListener = listener;
}
export function captureGeneratedFrame() {
  const previousPrepareStackTrace = Error.prepareStackTrace;
  const holder = {};
  try {
    Error.prepareStackTrace = (_error, frames) => frames;
    Error.captureStackTrace(holder, captureGeneratedFrame);
  } finally {
    Error.prepareStackTrace = previousPrepareStackTrace;
  }
  if (Array.isArray(holder.stack)) {
    for (const frame of holder.stack) {
      try {
        const fileName = frame.getFileName?.();
        const line = frame.getLineNumber?.();
        const column = frame.getColumnNumber?.();
        if (typeof fileName !== 'string' || typeof line !== 'number' || typeof column !== 'number') continue;
        const file = fileURLToPath(fileName);
        if (insideRoot(file)) return { file, line, column };
      } catch { /* a cross-realm or native frame is not artifact evidence */ }
    }
    return null;
  }
  return artifactFrames(String(holder.stack ?? ''))[0] ?? null;
}
export function installCreationProvenance() {
  for (const name of ['createElement', 'createElementNS']) {
    const original = window.document[name].bind(window.document);
    window.document[name] = function createWithProvenance(...args) {
      const element = original(...args);
      elementProvenance.set(element, { mechanism: name, generated: captureGeneratedFrame() });
      creationListener?.(element, `${new Error().stack}`);
      return element;
    };
  }
  if (window.Node?.prototype?.cloneNode) {
    const originalClone = window.Node.prototype.cloneNode;
    Object.defineProperty(window.Node.prototype, 'cloneNode', {
      configurable: true,
      writable: true,
      value(deep = false) {
        const clone = originalClone.call(this, deep);
        if (clone?.nodeType === 1) {
          elementProvenance.set(clone, {
            mechanism: 'cloneNode',
            inheritedFrom: xpath(this),
            generated: captureGeneratedFrame(),
          });
        }
        return clone;
      },
    });
  }
}

function markerEvidence(element) {
  for (const name of ['data-dui-component', 'data-component', 'data-source']) {
    if (element.hasAttribute?.(name)) {
      return { attribute: name, value: element.getAttribute(name), distance: 0 };
    }
  }
  let depth = 0;
  let current = element.parentElement;
  while (current && depth < 8) {
    depth += 1;
    for (const name of ['data-dui-component', 'data-component', 'data-source']) {
      if (current.hasAttribute?.(name)) {
        return { attribute: name, value: current.getAttribute(name), distance: depth };
      }
    }
    current = current.parentElement;
  }
  return null;
}
/**
 * A place in a script of a server, named by its address there. The file it was put in for this
 * run has another name in the next one, and the same page has to say the same twice.
 */
function placeOnServer(place) {
  const served = place && servedAt(place.file);
  return served ? { ...place, file: new URL(served.url).pathname } : place;
}
export function provenanceFor(element) {
  const marker = markerEvidence(element);
  const created = elementProvenance.get(element);
  const place = created?.generated ?? null;
  const original = place ? lookupOriginal(place.file, place.line, place.column) : null;
  const generated = placeOnServer(place);
  if (shellElements.has(element)) {
    if (marker) {
      return {
        label: 'component-marker',
        confidence: marker.distance === 0 ? 'high' : 'medium',
        marker,
        detail: path.resolve(htmlPath),
      };
    }
    return {
      label: documentScriptsMode ? 'static-html-document' : 'html-shell',
      confidence: 'high',
      detail: path.resolve(htmlPath),
    };
  }
  const written = servedMode ? writtenPlace(element) : null;
  if (written) return { label: 'development-build', confidence: 'high', generated, original: written };
  if (original && marker) {
    return {
      label: 'source-map+component-marker',
      confidence: 'high',
      generated,
      original,
      marker,
    };
  }
  if (original) {
    return { label: 'source-map', confidence: 'high', generated, original };
  }
  if (marker) {
    return {
      label: 'component-marker',
      confidence: marker.distance === 0 ? 'high' : 'medium',
      marker,
      ...(generated ? { generated } : {}),
    };
  }
  if (generated) {
    return { label: 'generated-module', confidence: 'medium', generated };
  }
  if (created) return { label: 'runtime-created', confidence: 'low', mechanism: created.mechanism };
  return { label: 'unmapped-runtime', confidence: 'none' };
}
