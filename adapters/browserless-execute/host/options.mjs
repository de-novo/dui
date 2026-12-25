// The command line of one execution. Everything the host decides reaches the worker here.
import path from 'node:path';
import { defaultNow, defaultSeed } from '../determinism.mjs';
import { wallClockNow } from './wall-clock.mjs';

function opt(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}
function num(name, fallback) {
  const n = Number(opt(name));
  return Number.isFinite(n) && n > 0 ? n : fallback;
}
export const htmlPath = opt('--html');
export const root = path.resolve(opt('--root') ?? (htmlPath ? path.dirname(htmlPath) : process.cwd()));
export const out = path.resolve(opt('--out') ?? 'browserless-dom.json');
export const baseUrl = opt('--base-url') ?? 'https://dui.local/';
export const width = num('--width', 1440);
export const height = num('--height', 920);
export const fixedNow = Number(opt('--fixed-now') ?? defaultNow);
export const seed = Number(opt('--seed') ?? defaultSeed);
export const statePath = opt('--state-json');
export const entryOverride = process.argv.includes('--served') ? undefined : opt('--module');
export const bootstrapPath = opt('--bootstrap-js');
export const measurementsPath = opt('--measurements');
export const probeGlobalName = opt('--probe-global');
export const heapCapBytes = num('--heap-cap-bytes', 0);
export const documentScriptsMode = process.argv.includes('--document-scripts');
// The page comes from a running local server at the origin of the base URL.
export const servedMode = process.argv.includes('--served');
// The address of that server, where its name is `localhost`.
export const servedAddress = opt('--served-address');
// Whoever started this. It can be gone already, so it says itself which process it is.
export const callerProcess = num('--caller', process.ppid);
export const followMode = process.argv.includes('--follow');
// Where a followed page leaves the errors that it opened with, for the one that is opened in its place.
export const openedWithPath = opt('--opened-with');
export const shellClassicScriptsMode = servedMode || process.argv.includes('--shell-classic-scripts');
export const projectRoot = opt('--project-root') ? path.resolve(opt('--project-root')) : null;
if (!htmlPath) {
  console.error('usage: execute-browserless.mjs --html index.html --root DIR [--module assets/x.js] [--state-json state.json] [--bootstrap-js bootstrap.js] --out dom.json');
  process.exit(2);
}
export const started = wallClockNow();
export const liveResizeEnabled = process.argv.includes('--resize-measurement');
