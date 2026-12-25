// Whether a script of the page is a file that the developer of this project wrote.
import { statSync } from "node:fs";
import path from "node:path";
import { projectRoot } from "../host/options.mjs";
import { servedAt } from "../network/served-origin.mts";
import type { Frame } from "./frames.mts";
import { lookupOriginal } from "./source-maps.mjs";

/** The folder that Node looks installed packages up in. */
const PACKAGES = "node_modules";

function isWritten(file: string): boolean {
  if (!projectRoot) return false;
  const below = path.relative(projectRoot, file).split(path.sep);
  if (below[0] === ".." || below.includes(PACKAGES)) return false;
  return statSync(file, { throwIfNoEntry: false })?.isFile() ?? false;
}

/** An address on a server can have more in front than the path in the project, but not less. */
function isWrittenAddress(address: string): boolean {
  let parts: string[];
  try {
    const { pathname } = new URL(address);
    parts = decodeURIComponent(pathname).split("/");
  } catch {
    return false;
  }
  parts = parts.filter((part) => part && part !== ".");
  if (!projectRoot || parts.includes("..")) return false;
  for (let from = 0; from === 0 || from < parts.length - 1; from += 1) {
    if (isWritten(path.join(projectRoot, ...parts.slice(from)))) return true;
  }
  return false;
}

/** Whether the module that a bundle calls `name` (`sourceURL`) is one of them. */
export function isProjectModule(name: string): boolean {
  return isWrittenAddress(name);
}

/** Whether the code at `frame` is, by the source map of its script or by the address of it. */
export function isProjectCode({ file, line, column }: Frame): boolean {
  const original = lookupOriginal(file, line, column);
  if (original) return isWritten(original.file);
  const served = servedAt(file);
  return served !== undefined && isWrittenAddress(served.url);
}
