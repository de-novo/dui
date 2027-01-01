// Where each element came from: the shipped document or a creating call in the build.
import path from 'node:path';
import { xpath } from '../host/paths.mts';
import { isElement } from '../host/node-type.mts';
import { documentScriptsMode, htmlPath, servedMode } from '../host/options.mts';
import { window } from '../host/sandbox.mjs';
import { servedAt } from '../network/served-origin.mts';
import { readUnits, rules } from '../worker-rules.mts';
import { artifactFile, artifactFrames } from './frames.mts';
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
  let frames;
  try {
    Error.prepareStackTrace = (_error, all) => all;
    Error.captureStackTrace(holder, captureGeneratedFrame);
    // V8 formats a stack when it is first read. Read later, it would write the text of all frames.
    frames = holder.stack;
  } finally {
    Error.prepareStackTrace = previousPrepareStackTrace;
  }
  for (const frame of frames) {
    try {
      const fileName = frame.getScriptNameOrSourceURL();
      if (typeof fileName !== 'string') {
        // A script made of a text has no file. The place that made it counts.
        const [place] = frame.isEval() ? artifactFrames(frame.getEvalOrigin()) : [];
        if (place) return place;
        continue;
      }
      const line = frame.getLineNumber();
      const column = frame.getColumnNumber();
      if (typeof line !== 'number' || typeof column !== 'number') continue;
      const file = artifactFile(fileName);
      if (file) return { file, line, column };
    } catch { /* a cross-realm or native frame is not artifact evidence */ }
  }
  return null;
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
        if (isElement(clone)) {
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

const MARKERS = ['data-dui-component', 'data-component', 'data-source'];
/** The marker of an element with these attributes, or the one of its parent when that is near enough. */
export function markerBelow(attributes, above) {
  const attribute = MARKERS.find((name) => Object.hasOwn(attributes, name));
  if (attribute) return { attribute, value: attributes[attribute], distance: 0 };
  return above && above.distance < 8 ? { ...above, distance: above.distance + 1 } : null;
}
export function markerEvidence(element) {
  for (let current = element, distance = 0; current && distance <= 8; current = current.parentElement, distance += 1) {
    for (const name of MARKERS) {
      if (current.hasAttribute?.(name)) return { attribute: name, value: current.getAttribute(name), distance };
    }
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
export function provenanceFor(element, marker = markerEvidence(element)) {
  const created = elementProvenance.get(element);
  const place = created?.generated ?? null;
  const mapped = place ? lookupOriginal(place.file, place.line, place.column) : null;
  const shipped = shellElements.has(element);
  const written = servedMode && !shipped ? writtenPlace(element) : null;
  const length = rules.dui_source_provenance(marker ? Math.min(marker.distance, 1) + 1 : 0, shipped,
    documentScriptsMode, !!written, !!mapped, !!place, !!created);
  const [label, confidence, fields] = readUnits(rules.dui_source_answer(), length).split('\0');
  const evidence = {
    marker,
    generated: placeOnServer(place),
    original: written ?? mapped,
    detail: path.resolve(htmlPath),
    mechanism: created?.mechanism,
  };
  const result = { label, confidence };
  for (const name of fields ? fields.split(' ') : []) result[name] = evidence[name];
  return result;
}
