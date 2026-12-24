// The Core Image recipes of an app as pictures: a use that core-image-calls.mjs found, run by
// core-image-run.mjs with the app's own files (docs/en/source-model.md, Executed pictures).
import { runCoreImage } from "./core-image-run.mjs";

/** An input with the file it names, `images["BUNDLE/NAME"]`; also what an `extent` is of. */
function found(input, images, missing) {
  if (input.of) return { ...input, of: found(input.of, images, missing) };
  if (!input.name) return input;
  const path = images[`${input.bundle}/${input.name}`];
  if (!path) missing.push(input.name);
  return { kind: input.kind, path };
}

/**
 * Runs one use. `given` is { appPlatform, fromOrigin, images: { "default/NAME": PATH } }. Gives
 * { png, execution } or { reason }; `earlier` is such a result, used again when nothing changed.
 */
export function runRecipe(host, use, { appPlatform, fromOrigin, images = {} }, earlier) {
  if (use.gaps.length) return { reason: use.gaps.map(({ reason }) => reason).join("; ") };
  const missing = [];
  const programs = use.programs.map(({ function: name, inputs }) => ({
    function: name,
    inputs: Object.fromEntries(Object.entries(inputs).map(([key, input]) => [key, found(input, images, missing)])),
  }));
  if (missing.length) return { reason: `the filters need the picture ${missing[0]}` };
  return runCoreImage(host, { appPlatform, fromOrigin, programs }, earlier);
}
