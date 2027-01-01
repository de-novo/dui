// Node owns argv, path resolution, numeric coercion and the process clock.
// Query the document rules synchronously while argv occupies the transfer buffer.
import path from "node:path";
import { defaultNow, defaultSeed } from "../determinism.mts";
import { documentOptions, putUnits, rules } from "../worker-rules.mts";
import { wallClockNow } from "./wall-clock.mts";

const key = documentOptions.keys;
putUnits(process.argv.join("\0"));

function argument(field: number): string | undefined {
  return process.argv[rules.dui_document_argument(field)];
}
function numeric(field: number, fallback = 0) {
  return rules.dui_document_number(field, Number(argument(field)), fallback);
}
function flag(field: number) {
  return rules.dui_document_argument(field) === 1;
}

export const htmlPath = argument(key.html);
if (!htmlPath) {
  console.error(documentOptions.usage);
  process.exit(2);
}

export const root = path.resolve(argument(key.root) ?? path.dirname(htmlPath));
export const out = path.resolve(argument(key.out) ?? documentOptions.out);
export const baseUrl = argument(key.url) ?? documentOptions.url;
export const width = numeric(key.width);
export const height = numeric(key.height);
const namesNow = argument(key.now) !== undefined;
export let fixedNow = numeric(key.now, defaultNow);
export const seed = numeric(key.seed, defaultSeed);
export const statePath = argument(key.state);
export const entryOverride = argument(key.module);
export const bootstrapPath = argument(key.bootstrap);
export const measurementsPath = argument(key.measurements);
export const probeGlobalName = argument(key.probe);
export const heapCapBytes = numeric(key.cap);
export const documentScriptsMode = flag(key.document);
export const servedMode = flag(key.served);
export const servedAddress = argument(key.address);
export const callerProcess = numeric(key.caller, process.ppid);
export const followMode = flag(key.follow);
export const openedWithPath = argument(key.opened);
export const shellClassicScriptsMode = flag(key.classic);
/** The page of a running server has the time of the answer that brought its document, as a browser
 * has when it loads the page, unless the caller names another one. */
export function clockStandsAt(date: string | null, receivedAt: number) {
  if (namesNow) return;
  const sentAt = Date.parse(date ?? "");
  fixedNow = Number.isNaN(sentAt) ? receivedAt : sentAt;
}
const project = argument(key.project);
export const projectRoot = project ? path.resolve(project) : null;
export const started = wallClockNow();
const layoutOffered = flag(key.resize);
// A page that stays open repeats an execution, which may have been told everything beforehand.
export let liveResizeEnabled = layoutOffered && !followMode;
/** From now on the caller lays out the document whenever it is asked to, if it does that at all. */
export function askForLayouts() {
  liveResizeEnabled = layoutOffered;
  return layoutOffered;
}
/** Whether the page itself reads the pipe from its caller. */
export const readsCaller = layoutOffered;
putUnits("");
