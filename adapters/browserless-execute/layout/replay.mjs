// The measurements of the previous round and the cursor that replays its box lookups.
import { readFileSync } from 'node:fs';
import { measurementsPath } from '../host/options.mjs';

export const layoutMeasurements = (() => {
  if (!measurementsPath) return { round: 0, boxes: {}, lookups: [] };
  try {
    const value = JSON.parse(readFileSync(measurementsPath, 'utf8'));
    return {
      round: Number.isFinite(value.round) ? value.round : 0,
      boxes: value.boxes && typeof value.boxes === 'object' ? value.boxes : {},
      lookups: Array.isArray(value.lookups) ? value.lookups : [],
      readTime: value.readTime,
      rectanglePaths: value.rectanglePaths,
      compactFeedback: value.compactFeedback === true,
      followRectangleReads: value.followRectangleReads === true,
      movedMetrics: value.movedMetrics,
      movedIntersections: value.movedIntersections,
      probeTexts: value.probeTexts,
      probePaths: value.probePaths,
    };
  } catch {
    return { round: 0, boxes: {}, lookups: [] };
  }
})();

// Layout boxes come from dui-layout over the settled document and are keyed by settled
// XPath. A read can happen while the DOM still has nodes that are gone at settle, so the
// read-time XPath of the same node can differ from (or collide with) a settled XPath.
// Execution is deterministic, so the previous round reports, for each box lookup in order,
// the node's read-time and settled XPath. While this round's lookups repeat that prefix
// exactly, a lookup is the same node and is answered with its settled box (or unknown when
// the node did not survive to settle). An extra rectangle read of an already measured
// object in the same unchanged document can reuse its answer without consuming the
// next prior lookup. All other divergences end alignment.
const MAX_BOX_LOOKUPS = 4096;
export const boxLookups = [];
let boxLookupCount = 0;
export let boxLookupsAligned = true;
export let priorLookupIndex = 0;
export function takeLookupIndex() {
  const index = boxLookupCount;
  boxLookupCount += 1;
  return index;
}
let forgottenLookups = 0;
/** Keeps `row` at `index`, unless the list is full. */
export function keepLookup(index, row) {
  if (index - forgottenLookups < MAX_BOX_LOOKUPS) boxLookups[index] = row;
}
/** Drops the lookups that `isKept` says no to. The others keep their numbers. */
export function forgetLookups(isKept) {
  boxLookups.forEach((row, index) => {
    if (!row || isKept(index)) return;
    boxLookups[index] = null;
    forgottenLookups += 1;
  });
}
/** How many lookups the report is about. */
export function reportedLookupCount() {
  return boxLookupCount - forgottenLookups;
}
export function advancePriorLookup() {
  priorLookupIndex++;
}
export function endLookupAlignment() {
  boxLookupsAligned = false;
}
// A displaced or detached target makes the raw read-time path unsafe after
// divergence. It can now belong to a different, fully measured sibling.
export const unsafeFallbackPaths = new Set(layoutMeasurements.lookups
  .filter(row => row && row.xpath !== row.settledXpath)
  .map(row => row.xpath));
