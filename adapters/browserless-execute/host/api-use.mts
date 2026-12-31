// Missing browser APIs that the page really used, and not only asked for.
import { putText, rules } from "../worker-rules.mts";

const sources = new Map<string, Set<string>>();
/** The names, in the order of their first use. */
export const usedMissingApis: string[] = [];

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
      const texts = sources.get(frame.getScriptNameOrSourceURL() ?? "");
      if (texts) return { texts, position: frame.getPosition() };
    }
  } finally {
    Object.assign(Error, { prepareStackTrace, stackTraceLimit });
  }
}

/** Called on each read of the missing global `name`. */
export function missingApiRead(name: string) {
  if (usedMissingApis.includes(name)) return;
  const place = readPlace();
  if (!place) return;
  for (const source of place.texts) {
    const before = source.slice(Math.max(0, place.position - 200), place.position);
    const after = source.slice(place.position, place.position + name.length + 40);
    if (rules.dui_api_use(putText(`${name}\0${before}\0${after}`))) {
      usedMissingApis.push(name);
      return;
    }
  }
}
