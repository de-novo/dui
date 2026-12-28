// Repeated measurements of one out-of-flow text leaf, shaped in batches.
import { hostObserver } from '../host/observers.mts';
import { isText } from '../host/node-type.mts';
import { sha256Hex } from '../host/digest.mjs';
import { liveResizeEnabled } from '../host/options.mjs';
import { window } from '../host/sandbox.mjs';
import { scrollStyleRevision } from '../style/cssom-writes.mjs';
import { limitCompactLayouts, rectangleLayouts, spendRectangleAttempt } from './live-rectangles.mjs';
import { capturingReadTime, finiteMeasurement, setCapturingReadTime } from './reads.mjs';
import { layoutMeasurements } from './replay.mjs';
import { hasElementScroll, viewportScroll } from './scroll-state.mjs';
import {
  liveDocumentSnapshot, requestLayoutSnapshot, snapshotDecodedLimit, snapshotLimit,
} from './snapshot-exchange.mjs';

// Repeated measurements of a single out-of-flow text leaf can have the
// same XPath and different glyphs. Previous runs schedule strings only.
// Each group starts with the live document, including the current CSS.
export const probeTexts = new Set();
export const probeWords = new Set();
export const seenProbePaths = new Set();
export const repeatedProbePaths = new Set();
export const scheduledProbePaths = new Set(layoutMeasurements.probePaths ?? []);
let textBatch;
export function probeText(element) {
  if (element.parentElement !== window.document.body || !['span', 'div', 'p'].includes(element.localName) ||
      element.namespaceURI !== 'http://www.w3.org/1999/xhtml' || element.childNodes.length > 1 ||
      (element.firstChild && !isText(element.firstChild)) || element.style?.position !== 'absolute' ||
      element.style.whiteSpace !== 'pre' || !element.style.left || !element.style.top) return null;
  return element.firstChild?.data ?? '';
}
// At capacity the previous pass can contain phrases that are no longer
// read after reflow. Keep the current pass's observed runs first, then
// separators and candidate words, then the rest of the prior dictionary.
// Only a measured box from this snapshot can answer the read.
function liveProbeRuns(text, scheduled) {
  if (scheduled.length !== 256) return scheduled;
  const runs = new Set([text]);
  function add(values) {
    for (const value of values) {
      if (runs.size >= 256) break;
      runs.add(value);
    }
  }
  add(probeTexts);
  add([' ', '\u00a0']);
  add(probeWords);
  for (const phrase of scheduled) {
    if (runs.size >= 256) break;
    if (/[ \t\n\r]/.test(phrase)) add(phrase.split(/[ \t\n\r]+/).filter(Boolean));
  }
  add(scheduled);
  return [...runs];
}
// The bridge proves absolute document coordinates for this direct body
// child. measuredRectFrom subtracts the live viewport scroll exactly once.
// Element scrolls and unproven containing blocks remain unsupported.
export function textRectangle(element, key, text) {
  const doc = window.document;
  if (!liveResizeEnabled || !layoutMeasurements.probeTexts?.length || text.length > 128 ||
      /[\r\n\t]/u.test(text) || capturingReadTime || hasElementScroll ||
      !element.isConnected || element.ownerDocument !== doc) return null;
  const changed = textBatch?.observer.takeRecords().some(row =>
    !(row.target === element && row.type === 'attributes' && row.attributeName === 'style' &&
      textBatch.style === element.getAttribute('style')) &&
    !(row.target === element && row.type === 'childList' &&
      [...row.addedNodes, ...row.removedNodes].every(node => isText(node))) &&
    !(row.type === 'characterData' && row.target === element.firstChild));
  if (!textBatch || changed || textBatch.element !== element || textBatch.key !== key ||
      textBatch.revision !== scrollStyleRevision || textBatch.url !== window.location.href ||
      textBatch.scrollX !== viewportScroll.x || textBatch.scrollY !== viewportScroll.y) {
    textBatch?.observer.disconnect();
    textBatch = undefined;
    const sampling = layoutMeasurements.readTime && !layoutMeasurements.readTime.box;
    if (!spendRectangleAttempt() || rectangleLayouts.size >= (sampling ? 4 : 6)) return null;
    try {
      setCapturingReadTime(true);
      if (snapshotLimit(doc)) return null;
      const runs = liveProbeRuns(text, layoutMeasurements.probeTexts);
      const bytes = JSON.stringify({ rectangle: true, targets: [key], probeTexts: runs,
        ...liveDocumentSnapshot(doc) });
      if (Buffer.byteLength(bytes) > snapshotDecodedLimit) return null;
      const digest = sha256Hex(bytes);
      if (!rectangleLayouts.has(digest)) {
        limitCompactLayouts(Buffer.byteLength(bytes) <= 524288);
        rectangleLayouts.set(digest, null);
        rectangleLayouts.set(digest, requestLayoutSnapshot(bytes));
      }
      const batch = { element, key, style: element.getAttribute('style'), revision: scrollStyleRevision, url: window.location.href,
        scrollX: viewportScroll.x, scrollY: viewportScroll.y, boxes: rectangleLayouts.get(digest) };
      batch.observer = hostObserver(window, () => {
        batch.observer.disconnect();
        if (textBatch === batch) textBatch = undefined;
      });
      batch.observer.observe(doc, { subtree: true, childList: true, attributes: true, characterData: true });
      textBatch = batch;
    } catch {
      return null;
    } finally {
      setCapturingReadTime(false);
    }
  }
  const box = Object.hasOwn(textBatch.boxes ?? {}, text) ? textBatch.boxes[text] : null;
  return finiteMeasurement(box) ? box : null;
}
