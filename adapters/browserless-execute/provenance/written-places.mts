// Where the developer wrote an element. A framework creates the elements of a document in its own
// code, so the stack of the creation does not tell. Development builds keep the place for their
// own error messages: React as the stack of the JSX call (until version 18 as the place itself)
// with the component that made it, Svelte as the place in the component file.
import path from "node:path";
import { projectRoot } from "../host/options.mjs";
import { artifactFrames } from "./frames.mts";
import type { Frame } from "./frames.mts";
import { lookupOriginal } from "./source-maps.mjs";

export type Place = { file: string; line: number; column: number };

/** What React's development build keeps for an element and for the component that made it. */
type Made = {
  _debugSource?: { fileName?: unknown; lineNumber?: unknown; columnNumber?: unknown } | null;
  _debugStack?: { stack?: unknown } | string | null;
  _debugOwner?: Made | null;
};
type SvelteMeta = { loc?: { file?: unknown; line?: unknown; column?: unknown } };

/** Libraries nest their components, but not without end. */
const OWNERS = 64;

/** The nearest place in the project's own source: that of the element, or of a component around it. */
export function writtenPlace(element: Element): Place | null {
  const fields = element as unknown as Record<string, unknown>;
  const { loc } = (fields.__svelte_meta as SvelteMeta | undefined) ?? {};
  // Svelte counts columns from 0.
  const written = place(loc?.file, loc?.line, Number(loc?.column) + 1);
  if (written) return written;
  let made = Object.keys(fields)
    .map((name) => fields[name])
    .find(isMade);
  for (let owners = 0; made && owners < OWNERS; owners++) {
    const { _debugSource: source } = made;
    const own =
      place(source?.fileName, source?.lineNumber, source?.columnNumber ?? 1) ??
      calledFrom(made._debugStack);
    if (own) return own;
    made = made._debugOwner ?? undefined;
  }
  return null;
}

function isMade(value: unknown): value is Made {
  return typeof value === "object" && value !== null && "_debugOwner" in value;
}

/** By the stack that React keeps: the elements in a component share the one of the component. */
const calls = new WeakMap<object, Place | null>();

function calledFrom(stack: Made["_debugStack"]): Place | null {
  const isKept = typeof stack === "object" && stack !== null;
  const known = isKept ? calls.get(stack) : undefined;
  if (known !== undefined) return known;
  const text = isKept ? stack.stack : stack;
  // The first frame is the function that JSX calls.
  const found = placeOfFrames(artifactFrames(text).slice(1));
  if (isKept) calls.set(stack, found);
  return found;
}

/** The first of `frames` that lies in the project's own source, as the developer wrote it. */
export function placeOfFrames(frames: Frame[]): Place | null {
  for (const { file, line, column } of frames) {
    const original = lookupOriginal(file, line, column);
    const own = place(original?.file, original?.line, original?.column);
    if (own) return own;
  }
  return null;
}

/** The place, when it is one in a file of the project and not of a library it uses. */
function place(file: unknown, line: unknown, column: unknown): Place | null {
  if (typeof file !== "string" || !Number.isInteger(line)) return null;
  const own = projectFile(file);
  const known = Number.isInteger(column) ? Number(column) : 1;
  return own ? { file: own, line: Number(line), column: known } : null;
}

const projectFiles = new Map<string, string | null>();

function projectFile(file: string): string | null {
  if (!projectRoot) return null;
  let own = projectFiles.get(file);
  if (own === undefined) {
    const absolute = path.resolve(projectRoot, file);
    const relative = path.relative(projectRoot, absolute).split(path.sep);
    own = relative[0] === ".." || relative.includes("node_modules") ? null : absolute;
    projectFiles.set(file, own);
  }
  return own;
}
