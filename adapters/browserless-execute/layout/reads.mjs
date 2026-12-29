// Every layout answer handed to the application, and which of them were not proven.
import { isElement } from '../host/node-type.mts';
import { xpath } from '../host/paths.mts';

const MAX_READ_SAMPLES = 1024;
export const measurementReads = [];
export let measurementReadCount = 0;
// Preserve the complete per-axis counts even when the read sample fills.
export const viewportScrollReads = { width: 0, height: 0, unknownWidth: 0, unknownHeight: 0 };
export let measurementReadsTruncated = 0;
export function countMeasurementRead() {
  measurementReadCount += 1;
}
let forgottenReads = 0;
/** Drops the reads that `isKept` says no to, also from the count of the report. */
export function forgetReads(isKept) {
  const kept = measurementReads.filter(isKept);
  forgottenReads += measurementReads.length - kept.length;
  measurementReads.splice(0, measurementReads.length, ...kept);
}
/** How many reads the report is about. The other count numbers all of them. */
export function reportedReadCount() {
  return measurementReadCount - forgottenReads;
}
export const unresolvedMeasurementElements = new WeakMap();
// Layout taint (#922). A read answered with a non-finite value (NaN) hands application code
// a number Chrome never returns. Every comparison with it is false, so the code silently takes
// one branch, and from then on anything it commits, or declines to commit, may differ from
// Chrome. The value can be stored and used later, by any code, on any node, and it can also
// make the code *skip* a mutation, so no narrower observed scope (same task, later mutations,
// inserted subtree) bounds what it influenced. Once such an answer was handed out before
// settle, the whole settled screen is therefore unverified (layout-read-unknown). Reads that withhold an event
// instead of answering (an IntersectionObserver entry that is never delivered, an unloaded
// lazy image) hand out no fabricated value; the settled tree is the state before that event
// and keeps its existing handling.
export let lastNonFiniteRead = null;
export let pendingResizes = 0;
export function notePendingResize() {
  pendingResizes++;
}

export const nonFiniteLayoutAnswers = { count: 0, apis: {}, first: null };
export function noteNonFiniteLayoutAnswer(element, api) {
  lastNonFiniteRead = measurementReadCount;
  nonFiniteLayoutAnswers.count += 1;
  nonFiniteLayoutAnswers.apis[api] = (nonFiniteLayoutAnswers.apis[api] ?? 0) + 1;
  if (!nonFiniteLayoutAnswers.first) {
    let readXpath = null;
    try { readXpath = isElement(element) ? xpath(element) : null; } catch { readXpath = null; }
    nonFiniteLayoutAnswers.first = { api, xpath: readXpath, readIndex: measurementReadCount };
  }
}
/**
 * `answer`, noted as unproven, to a read inside a frame. The layout behind the other answers holds
 * the elements of the document only, so such a read is not requested from it either.
 */
export function unknownFrameAnswer(element, api, answer) {
  noteNonFiniteLayoutAnswer(element, `frame ${api}`);
  return answer;
}
export function finiteMeasurement(box) {
  return box && ['x', 'y', 'width', 'height'].every((key) => Number.isFinite(box[key]));
}

export function roundedMeasurement(value) {
  return Number.isFinite(value) ? Math.round(value * 1000) / 1000 : undefined;
}
export function rectMeasurementAnswer(rect) {
  const answer = {};
  for (const key of ['x', 'y', 'width', 'height', 'top', 'right', 'bottom', 'left']) {
    const value = roundedMeasurement(rect?.[key]);
    if (value !== undefined) answer[key] = value;
  }
  return Object.keys(answer).length ? answer : undefined;
}

export function sampleMeasurementRead(element, api, found, answer) {
  if (!found.box && !found.probe) {
    const prior = unresolvedMeasurementElements.get(element) ?? [];
    if (!prior.includes(api)) prior.push(api);
    unresolvedMeasurementElements.set(element, prior);
  }
  if (measurementReads.length < MAX_READ_SAMPLES) {
    measurementReads.push({ api, pendingReason: found.pendingReason, deliveryTime: found.deliveryTime, repeatOf: found.repeatOf, readTime: found.readTime, xpath: found.key, status: found.box ? 'known' : 'unknown', answer, lookupIndex: found.lookupIndex, metricUnavailable: found.metricUnavailable });
  } else {
    measurementReadsTruncated += 1;
  }
}

export let capturingReadTime = false;
export function setCapturingReadTime(capturing) {
  capturingReadTime = capturing;
}

export function recordDeterministicMeasurement(element, api, rect) {
  countMeasurementRead();
  if (measurementReads.length < MAX_READ_SAMPLES) {
    measurementReads.push({
      api,
      xpath: xpath(element),
      status: "deterministic",
      answer: rectMeasurementAnswer(rect),
    });
  } else {
    measurementReadsTruncated += 1;
  }
}
