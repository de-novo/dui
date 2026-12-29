// Keeps the questions of a page that stays open to those that still say something about it.
//
// Every save lets the page make elements again, and the new ones ask for their sizes again. What
// the old ones asked is about elements that are gone, and an element that stays asks the same
// again. Without this the questions of all saves would be looked up for every new picture.
import { settledBoxLookups } from "./box-lookups.mjs";
import { forgetReads, measurementReads } from "./reads.mjs";
import { boxLookups, forgetLookups, priorLookupIndex } from "./replay.mjs";

/** How much of the lists is from the opening. Its order says which answer belonged to which read. */
let opening: { reads: number; lookups: number } | null = null;

/** Call when the page has opened and goes on. Until then every question is kept. */
export function endOpening() {
  opening = { reads: measurementReads.length, lookups: boxLookups.length };
}

/**
 * Call before each picture of a page that stays open. What an element that is gone was told
 * decides nothing: the answers are checked in the layout of the page as it is.
 */
export function forgetPastReads() {
  if (!opening) return;
  const openingReads = opening.reads;
  // A later lookup can still take the place of the next one of the run before.
  const bound = Math.max(opening.lookups, priorLookupIndex);
  const lookups = settledBoxLookups();
  const isGone = (index: number) => lookups[index]?.settledXpath === null;
  let said = new Set<string>();
  /** Whether nothing before said the same. */
  const isNew = (statement: unknown) => said.size < said.add(JSON.stringify(statement)).size;
  const isAsked = new Set<number>();
  forgetReads((read, at) => {
    const { lookupIndex: index = -1, repeatOf: _repeat, ...statement } = read;
    const isFirst = isNew([statement, lookups[index]]);
    const isOfOpening = at < openingReads || (index >= 0 && index < bound);
    const isKept = isOfOpening || (isFirst && !isGone(index));
    if (isKept) isAsked.add(index);
    return isKept;
  });
  said = new Set();
  forgetLookups((index) => {
    const isFirst = isNew(lookups[index]);
    return index < bound || isAsked.has(index) || (isFirst && !isGone(index));
  });
}
