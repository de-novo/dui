// The frames of a stack that lie in the page's own scripts.
import { fileURLToPath } from "node:url";
import { insideRoot } from "../host/artifacts.mjs";

export type Frame = { file: string; line: number; column: number };

export function artifactFrames(stack: unknown): Frame[] {
  const frames: Frame[] = [];
  for (const text of (typeof stack === "string" ? stack : "").split("\n")) {
    const match = /(file:\/\/[^\s)]+):(\d+):(\d+)/.exec(text);
    if (!match) continue;
    try {
      const file = fileURLToPath(match[1]);
      if (insideRoot(file)) frames.push({ file, line: Number(match[2]), column: Number(match[3]) });
    } catch {
      // No file of this computer.
    }
  }
  return frames;
}
