// File access and live converter bindings for surrounding-fact proofs.
import { pathToFileURL } from "node:url";
import { convertElement } from "./offline-styles.mts";
import { convertDrawing } from "../../scripts/platforms/drawing.mjs";
import { proofPorts } from "./proof-host.mts";
import { checkedProject } from "./rust.mts";
const ports = {
  ...proofPorts,
  convertElement,
  convertDrawing,
  parse: JSON.parse,
  // Native iteration and property access preserve Node's exception objects.
  tuple: ([path, value, more]: Fact) => [path, value, more],
  length: (facts: Fact[]) => facts.length,
  typeError: (message: string) => ({ failed: true, error: new TypeError(message) }),
  fixtures: new URL("../../fixtures/native-surroundings/", import.meta.url),
  from: {
    syntax: "inline",
    text: "app",
    location: { file: "app", line: 1, column: 1, start: 0, end: 1 },
  },
};
function project(op: string, a?: unknown, b?: unknown): any {
  return checkedProject("content_proofs", op, a, b, undefined, ports);
}
type Fact = [path: string, value: unknown, more?: { unit?: string; state?: string; on?: string }];
type Entry = { platform: string; facts: Fact[]; around?: Fact[] };
type Result = {
  on?: string;
  state?: string;
  style: [string, { kind: string; value?: unknown }][];
  open?: string[];
}[];

export const convertCase = (entry: Entry): Result => project("context-case", entry);
export const problemOf = (entry: Entry, place: string): string | undefined =>
  project("context-problem", entry, place);
export const surroundingFiles = (): string[] => project("context-files");
export const readSurroundings = (name: string) => project("context-read", name);
export const surroundingProofs = () => project("context-map");
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  project("context-run", process.argv.includes("--write"));
