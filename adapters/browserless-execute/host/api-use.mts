// Missing browser APIs that the page really used, and not only asked for.
import path from "node:path";
import { artifactFile } from "../provenance/frames.mts";
import { putText, rules } from "../worker-rules.mts";
import { root } from "./options.mts";

const sources = new Map<string, Set<string>>();
/** Each name with the place in the page's files that used it first. */
export const usedMissingApis: { name: string; by: string }[] = [];

/** Keeps the text that V8 runs under `file`, so the place of a read can be looked up. */
export function runsAs(file: string, source: string) {
  const texts = sources.get(file);
  if (texts) texts.add(source);
  else sources.set(file, new Set([source]));
  return source;
}

/** The innermost place in the page's own code, without the frames of this worker. */
function readPlace() {
  const { prepareStackTrace, stackTraceLimit } = Error;
  try {
    Error.stackTraceLimit = 12;
    Error.prepareStackTrace = (_, frames) => frames;
    for (const frame of new Error().stack as unknown as NodeJS.CallSite[]) {
      const address = frame.getScriptNameOrSourceURL() ?? "";
      const texts = sources.get(address);
      if (!texts) continue;
      const file = artifactFile(address);
      const name = file ? path.relative(root!, file) : path.basename(address);
      const by = `${name}:${frame.getLineNumber()}:${frame.getColumnNumber()}`;
      return { texts, by, position: frame.getPosition() };
    }
  } finally {
    Object.assign(Error, { prepareStackTrace, stackTraceLimit });
  }
}

/** Called on each read of the missing global `name`. */
export function missingApiRead(name: string) {
  if (usedMissingApis.some((used) => used.name === name)) return;
  const place = readPlace();
  if (!place) return;
  for (const source of place.texts) {
    const before = source.slice(Math.max(0, place.position - 200), place.position);
    const after = source.slice(place.position, place.position + name.length + 40);
    if (rules.dui_api_use(putText(`${name}\0${before}\0${after}`))) {
      usedMissingApis.push({ name, by: place.by });
      return;
    }
  }
}
