// The frames of a stack that lie in the page's own scripts.
import { fileURLToPath } from "node:url";
import { insideRoot } from "../host/artifacts.mjs";

export type Frame = { file: string; line: number; column: number };

/** By address, null for one that names no file. All stacks name the same few hundred scripts. */
const files = new Map<string, string | null>();

function fileAt(address: string): string | null {
  let file = files.get(address);
  if (file === undefined) {
    try {
      file = fileURLToPath(address);
    } catch {
      file = null;
    }
    files.set(address, file);
  }
  return file;
}

/** The file of the page's own script at `address`, or null for any other script. */
export function artifactFile(address: string): string | null {
  const file = fileAt(address);
  // Not remembered here: a file that is not there yet can still come.
  return file && insideRoot(file) ? file : null;
}

export function artifactFrames(stack: unknown): Frame[] {
  const frames: Frame[] = [];
  for (const text of (typeof stack === "string" ? stack : "").split("\n")) {
    const match = /(file:\/\/[^\s)]+):(\d+):(\d+)/.exec(text);
    if (!match) continue;
    const file = artifactFile(match[1]);
    if (file) frames.push({ file, line: Number(match[2]), column: Number(match[3]) });
  }
  return frames;
}
