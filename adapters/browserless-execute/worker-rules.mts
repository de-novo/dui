// The worker owns the JS objects. Only primitive observations cross into
// this private Rust instance, which has no imports or access to the page.
import source from "./rules/compiled.json" with { type: "json" };

interface Rules {
  memory: WebAssembly.Memory;
  dui_numbers(): number;
  dui_capacity(): number;
  dui_bytes(): number;
  dui_text_capacity(): number;
  dui_parse(length: number): number;
  dui_params(state: number, fact: number, length: number): number;
  dui_intersection_step(action: number, fact: number, value: number): number;
  dui_intersection_text(length: number): number;
  dui_intersection_numbers(count: number): number;
  dui_intersection_init(split: number, delay: number, trackVisibility: boolean): number;
  dui_intersection_clip(): number;
  dui_intersection_measure(hidden: boolean, kind: number): number;
  dui_media_empty(
    src: boolean,
    sourceChild: boolean,
    provider: boolean,
    currentSrc: boolean,
    networkState: number,
    readyState: number,
    duration: number,
    paused: boolean,
  ): number;
  dui_media_range(length: number, index: number, end: boolean): number;
  dui_reflect(operation: number, kind: number, number: number, length: number): number;
  dui_mounted_flags(hidden: number, inert: boolean, ariaLength: number): number;
  dui_worker(phase: number, event: number, created: number): number;
  dui_worker_rejection(signal: number, alive: boolean, queued: boolean, notified: boolean): number;
  dui_worker_diagnostic_units(kept: number): number;
  dui_worker_location(length: number): boolean;
  dui_worker_listener(
    capturing: boolean,
    capture: boolean,
    registered: boolean,
    once: boolean,
    passive: boolean,
  ): number;
  dui_message(state: number, kind: number): number;
  dui_worker_classify(field: number, length: number): number;
  dui_canvas(length: number, count: number, tags: number): number;
  dui_complete(beyond: boolean, unfinished: number): number;
  dui_last(count: number, limit: number, beyond: boolean, unfinished: number): number;
  dui_rest(count: number, settled: number, horizon: number): number;
  dui_opacity(length: number, time: number, previous: number): number;
}

const binary = new WebAssembly.Module(Buffer.from(source.wasm, "base64"));
export const rules = new WebAssembly.Instance(binary).exports as unknown as Rules;
export const params = source.params;
export const intersection = source.intersection;
export const reflection = source.reflection;
export const workers = source.workers;
export const messages = source.messages;
export const workerStatus = source.workerStatus;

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
export const hiddenKeyword = source.hiddenKeyword;
const encoder = new TextEncoder();

export function putText(value: string) {
  const capacity = rules.dui_text_capacity();
  const bytes = new Uint8Array(rules.memory.buffer, rules.dui_bytes(), capacity);
  const { read, written } = encoder.encodeInto(value, bytes);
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
