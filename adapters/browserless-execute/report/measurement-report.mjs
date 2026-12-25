// The layout reads, box lookups and text probes of the execution.
import { dimensionWriteEvidence } from '../layout/dimension-writes.mjs';
import { intersectionEvidence } from '../layout/intersection-observer.mjs';
import { rectangleMisses } from '../layout/live-rectangles.mjs';
import {
  measurementReadsTruncated, nonFiniteLayoutAnswers, pendingResizes, reportedReadCount,
  viewportScrollReads,
} from '../layout/reads.mjs';
import { layoutMeasurements, reportedLookupCount } from '../layout/replay.mjs';
import { hasElementScroll } from '../layout/scroll-state.mjs';
import { unresolvedScrolls } from '../layout/scrolling.mjs';
import { deliverySnapshot } from '../layout/snapshot-exchange.mjs';
import { probeTexts, probeWords, repeatedProbePaths } from '../layout/text-probes.mjs';

// Bind each read to its own node in the selected snapshot. Read order and box
// lookup order differ (for example, deterministic text reads need no box).
export function bindReadsToNodes(reads, lookups) {
  return reads.map(({ lookupIndex, ...read }) => {
    const lookup = lookups[lookupIndex];
    if ((read.status === 'unknown' || read.readTime) && lookup && lookup.xpath === read.xpath && lookup.settledXpath !== read.xpath) {
      read.settledXpath = lookup.settledXpath;
    }
    return read;
  });
}
export function measurementReport(snapshot, lookups, reads) {
  return {
    round: layoutMeasurements.round,
    count: snapshot?.measurementReadCount ?? reportedReadCount(),
    truncated: snapshot?.measurementReadsTruncated ?? measurementReadsTruncated,
    reads,
    viewportScrollReads: snapshot?.viewportScrollReads ?? viewportScrollReads,
    intersections: snapshot ? snapshot.intersections : intersectionEvidence(),
    lookupCount: snapshot?.boxLookupCount ?? reportedLookupCount(),
    lookups: lookups.filter(Boolean),
    unresolvedScrolls: snapshot?.unresolvedScrolls ?? unresolvedScrolls,
    elementScrollMoved: snapshot?.elementScrollMoved ?? hasElementScroll,
    pendingResizes: snapshot?.pendingResizes ?? pendingResizes,
    deliverySnapshot: snapshot ? snapshot.deliverySnapshot : deliverySnapshot,
    nonFiniteDimensions: snapshot ? snapshot.dimensionWrites : dimensionWriteEvidence(),
    nonFiniteAnswers: snapshot?.nonFiniteAnswers ?? nonFiniteLayoutAnswers,
    rectangleMisses: layoutMeasurements.followRectangleReads
      ? (snapshot?.rectangleMisses ?? rectangleMisses) : undefined,
  };
}
// A line breaker can measure a separator only after obtaining word
// widths. Shape both runs independently in the same live font batch.
// Keep observed strings first. Schedule shared separators before speculative
// word runs so a long list of phrases cannot crowd out every word gap.
export function textProbeReport() {
  if (!repeatedProbePaths.size) return undefined;
  if (probeTexts.size) {
    for (const run of [' ', '\u00a0', ...probeWords]) {
      if (probeTexts.size >= 256) break;
      probeTexts.add(run);
    }
  }
  return { paths: [...repeatedProbePaths], texts: [...probeTexts] };
}
