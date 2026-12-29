// The errors of the page as evidence: where the developer finds each one, and only those that still
// say something about the scripts that the page runs now.
import path from "node:path";
import { errors as raised, loggedErrors, moduleError } from "../host/error-handles.mts";
import type { ErrorEvidence } from "../host/error-handles.mts";
import { projectRoot } from "../host/options.mts";
import { isReplaced, servedAt, servedStatistics } from "../network/served-origin.mts";
import { artifactFrames } from "../provenance/frames.mts";
import { placeOfFrames } from "../provenance/written-places.mts";
import type { Place } from "../provenance/written-places.mts";
import { importRepaired } from "../scripts/served-imports.mts";

/** How many scripts were loaded when an error was reported first. */
const loadedThen = new WeakMap<ErrorEvidence, number>();

/** Whether another version was loaded of a script that `error` came from. */
export function isOfReplaced(error: ErrorEvidence): boolean {
  return artifactFrames(error.stack).some(({ file }) => isReplaced(file));
}

/**
 * A page that stays open can take in the repair of a script. The errors of the old version are over
 * then; one that names no script can be of any that was replaced.
 */
function isOver(error: ErrorEvidence): boolean {
  const repaired = importRepaired(error);
  if (repaired !== undefined) return repaired;
  if (artifactFrames(error.stack).length > 0) return isOfReplaced(error);
  const loaded = loadedThen.get(error) ?? servedStatistics.scripts;
  loadedThen.set(error, loaded);
  return loaded < servedStatistics.scripts;
}

function placed(error: ErrorEvidence): ErrorEvidence & { place?: Place } {
  const place = placeOfFrames(artifactFrames(error.stack));
  if (!place || !projectRoot) return error;
  const file = path.relative(projectRoot, place.file).split(path.sep).join("/");
  return { ...error, place: { ...place, file } };
}

/** What failed of the scripts that the page runs now, caught or not. */
export function failures(): ErrorEvidence[] {
  return [...raised, ...loggedErrors].filter((error) => !isOver(error));
}

/** The addresses of the scripts that the errors came from: the repair is most likely in one. */
export function failedScripts(): string[] {
  const errors = moduleError ? [moduleError, ...failures()] : failures();
  const files = errors.flatMap((error) => artifactFrames(error.stack).map(({ file }) => file));
  return [...new Set(files.flatMap((file) => servedAt(file)?.url ?? []))];
}

/** The `errors` that are not over, each with its place in the source when a source map tells it. */
export function currentErrors(errors: ErrorEvidence[]) {
  return errors.filter((error) => !isOver(error)).map(placed);
}
