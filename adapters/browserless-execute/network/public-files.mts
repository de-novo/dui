// The files that the project of a followed page ships as they are. A development server gives each of
// them at its path below the public folder, so such a request is answered from the disk.
import { readFileSync, realpathSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { insideRoot, servedContentType, state } from "../host/artifacts.mjs";
import { putUnits, resourceResult, rules } from "../worker-rules.mts";
import { keepFile, servedOrigin } from "./served-origin.mts";

/** A copy of the public file at `absolute`, or null when the project has none there. */
export function publicFile(absolute: string): string | null {
  const folder = state._duiPublicFolder;
  const url = new URL(absolute);
  if (!folder || url.origin !== servedOrigin) return null;
  putUnits(url.pathname);
  const length = rules.dui_resource_relative();
  if (length < 0) return null;
  const file = path.join(folder, resourceResult(length));
  let body;
  try {
    // A link can lead out of the folder.
    if (!insideRoot(file, realpathSync(folder))) return null;
    body = readFileSync(file);
  } catch {
    return null;
  }
  return keepFile(pathToFileURL(file).href, body, servedContentType(file) ?? null);
}
