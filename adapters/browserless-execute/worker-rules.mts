// The worker owns the JS objects. Only primitive observations cross into
// this private Rust instance, which has no imports or access to the page.
import source from "./rules/compiled.json" with { type: "json" };
import type { Rules } from "./rules/exports.d.mts";
import { bindText } from "./worker-text.mts";

const binary = new WebAssembly.Module(Buffer.from(source.wasm, "base64"));
export function createRules() {
  return new WebAssembly.Instance(binary).exports as unknown as Rules;
}
export const rules = createRules();
export const scriptTypes = source.scriptTypes;
export const errorEvents = source.errorEvents;
export const documentOptions = source.options;
export const blobs = source.blobs;
export const requestMembers = source.requestMembers as [string, number][];
export const observers = source.observers;
export const page = source.page;
export const replay = source.replay;
export const params = source.params;
export const dom = source.document;
export const keyEvents = source.keyEvents;
export const popover = source.popover;
export const popoverModes = source.popoverModes;
export const popoverActions = source.popoverActions;
export const popoverTransitions = source.popoverTransitions;
export const popoverExceptions = source.popoverExceptions;
export const popoverErrors = source.popoverErrors;
export const popoverSubjects = source.popoverSubjects;
export const fontGrammars = source.fontGrammars;
export const fontCodecs = source.fontCodecs;
export const fontActions = source.fontActions;
export const fontStatus = source.fontStatus;
export const fontDescriptors = source.fontDescriptors;
export const formData = source.formData;
export const images = source.images;
export const geometry = source.geometry;
export const measurement = source.measurement;
export const readback = source.readback;
export const rectangles = source.rectangles;
export const resize = source.resize;
export const scroll = source.scroll;
export const sweep = source.sweep;
export const intersection = source.intersection;
export const rangeInput = source.rangeInput;
export const rangeState = source.rangeState;
export const reflection = source.reflection;
export const workers = source.workers;
export const workerOperations = source.workerOperations as [string, boolean, number][];
export const workerReasons: Readonly<Record<number, string>> = source.workerReasons;
export const workerScriptFailures: Readonly<
  Record<number, { reason: string | null; message: string }>
> = source.workerScriptFailures;
export const messages = source.messages;
export const moments = source.moments;
export const tasks = source.tasks;
export const scheduler = source.scheduler;
export const posting = source.posting;
export const animations = source.animations;
export const userTiming = source.userTiming;
export const settling = source.settling;
export const workerStatus = source.workerStatus;

export const { putUnits, readUnits, applicationStack } = bindText(rules);

export function scriptType(type: string, classic: boolean, noModule: boolean) {
  putUnits(type);
  return source.scriptTypes[rules.dui_script_mime(classic, noModule)];
}

export function mutationCounts(detached: number) {
  const fields = source.mutationFields;
  rules.dui_dom_counts(detached);
  const data = new Float64Array(rules.memory.buffer, rules.dui_numbers(), fields.length);
  return Object.fromEntries(fields.map((field, index) => [field, data[index]]));
}

export function workerLocation(urls: string[], stack: string) {
  if (!rules.dui_worker_location(putText(urls.join("\n") + "\n\n" + stack))) return;
  const [index, lineno, colno] = new Float64Array(rules.memory.buffer, rules.dui_numbers(), 3);
  return { filename: urls[index], lineno, colno };
}
export function classifyWorker(field: number, value: string) {
  return rules.dui_worker_classify(field, putText(value));
}
export function trustworthyOrigin(url: URL) {
  return classifyWorker(workers.TRUST, url.protocol + "//" + url.hostname) === workers.SECURE;
}
export function secureWorker({ protocol, hostname, origin }: URL) {
  return classifyWorker(workers.CONTEXT, `${protocol}//${hostname}\n${origin}`) === workers.SECURE;
}
export const hiddenKeyword = source.hiddenKeyword;
const encodeInto = TextEncoder.prototype.encodeInto.bind(new TextEncoder());

export function putText(value: string, target = rules) {
  const capacity = target.dui_text_capacity();
  const bytes = new Uint8Array(target.memory.buffer, target.dui_bytes(), capacity);
  const { read, written } = encodeInto(value, bytes);
  // Never parse a truncated token as an independent CSS value.
  return read === value.length ? written : capacity + 1;
}

export function putNumbers(values: readonly number[] | Float64Array) {
  if (values.length <= rules.dui_capacity()) {
    new Float64Array(rules.memory.buffer, rules.dui_numbers(), values.length).set(values);
  }
  return values.length;
}

function tag(value: unknown) {
  if (value === undefined) return 0;
  if (typeof value === "number") return Number.isFinite(value) ? 1 : 2;
  return typeof value === "string" ? 3 : 4;
}

// Capture value kinds without converting application objects or reading
// additional properties. The operation and argument semantics live in Rust.
export function isIgnored(operation: string, args: readonly unknown[]) {
  let tags = 0;
  for (let i = 0; i < Math.min(args.length, 4); ++i) tags |= tag(args[i]) << (i * 8);
  return rules.dui_canvas(putText(operation), args.length, tags) !== 0;
}
export const networkRules = source.network;

// Acquire a fresh view after each call in case the instance grew its memory.
export function resourceResult(length: number) {
  return readUnits(rules.dui_resource_result(), length);
}
