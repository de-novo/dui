/// <reference lib="es2023.array" />
// Transfer live virtual-clock observations to the Rust worker rules.
import { baseUrl, fixedNow } from "../host/options.mts";
import { define, window } from "../host/sandbox.mjs";
import { virtualNow } from "./instant-host.mts";
import { putNumbers, rules, userTiming as spec } from "../worker-rules.mts";

export function restingChange(
  changes: readonly number[],
  settled: number,
  horizonMs: number,
): number | undefined {
  const time = rules.dui_rest(putNumbers(changes), settled, horizonMs);
  return Number.isFinite(time) ? time : undefined;
}

// Actual page objects and their accessors stay live across measure calls.
type Options = Record<string, unknown>;
type Entry = {
  name: string;
  entryType: string;
  startTime: number;
  duration: number;
  detail?: unknown;
  toJSON(): object;
};
const op = spec.operations;
const { toJSON } = {
  toJSON(this: object) {
    return Object.fromEntries(
      Object.entries(this).filter(([, value]) => typeof value !== "function"),
    );
  },
};

const navigation = {
  name: window.location?.href ?? baseUrl,
  ...Object.fromEntries(spec.navigation as [string, string | number][]),
  toJSON,
} as Entry & Options;
const entries: Entry[] = [navigation];

// Read at most one property between decisions. A name or type conversion
// may add or clear entries before this query resumes.
function matchesEntry(
  entry: Entry,
  query: number,
  name: unknown,
  type: unknown,
  qualified: boolean,
) {
  let cursor = rules.dui_timing_query(query, qualified, op.FIRST, false);
  while (cursor === op.CHECK_NAME || cursor === op.CHECK_TYPE) {
    const equal =
      cursor === op.CHECK_NAME ? entry.name === String(name) : entry.entryType === String(type);
    cursor = rules.dui_timing_query(query, qualified, cursor, equal);
  }
  return cursor === op.MATCH;
}

function number(value: unknown): number {
  return typeof value === "number" ? value : NaN;
}

function resolve(input: unknown, fallback: number): number {
  const source = rules.dui_timing_source(typeof input === "string", number(input));
  if (source === op.NUMBER) return input as number;
  if (source === op.LOOKUP) {
    const found = entries.findLast((entry) =>
      matchesEntry(entry, op.FIND_MARK, input, spec.mark, false),
    );
    if (found) return found.startTime;
    const key = input as string;
    if (Object.hasOwn(navigation, key) && typeof navigation[key] === "number")
      return navigation[key] as number;
  }
  return fallback;
}

function record(entry: Entry): Entry {
  entries.push(entry);
  return entry;
}

const mark = (name: unknown, options: Options = {}) => {
  const startTime =
    typeof options?.startTime === "number" &&
    rules.dui_timing_source(false, number(options.startTime)) === op.NUMBER
      ? options.startTime
      : virtualNow();
  return record({
    name: String(name),
    entryType: spec.mark,
    startTime,
    duration: 0,
    detail: options?.detail ?? null,
    toJSON,
  });
};

const measure = (name: unknown, startOrOptions: unknown, endMark: unknown) => {
  let from = 0;
  let to = virtualNow();
  let detail: unknown = null;
  let mode = op.EXPLICIT;
  let requested = NaN;
  if (startOrOptions && typeof startOrOptions === "object") {
    const options = startOrOptions as Options;
    detail = options.detail ?? null;
    const start = options.start !== undefined;
    const end = options.end !== undefined;
    const length = typeof options.duration === "number" ? number(options.duration) : NaN;
    mode = rules.dui_timing_mode(start, end, length);
    if (start) from = resolve(options.start, 0);
    if (end) to = resolve(options.end, virtualNow());
    if (mode !== op.EXPLICIT) requested = options.duration as number;
  } else {
    if (startOrOptions !== undefined) from = resolve(startOrOptions, 0);
    if (endMark !== undefined) to = resolve(endMark, virtualNow());
  }
  const operation = rules.dui_timing_operands(
    mode,
    typeof from === "number",
    typeof to === "number",
    typeof requested === "number",
  );
  let duration: number | undefined;
  if (operation === op.NUMBER) {
    const address = rules.dui_timing_measure(mode, from, to, requested);
    [from, duration] = new Float64Array(rules.memory.buffer, address, 2);
  } else {
    // A getter can replace a number with a page object. Use its own JS
    // operators, including the final subtraction after converting the name.
    if (operation === op.HOST_ADD) to = from + requested;
    if (operation === op.HOST_SUBTRACT) from = to - requested;
  }
  return record({
    name: String(name),
    entryType: spec.measure,
    startTime: from,
    duration: duration ?? to - from,
    detail,
    toJSON,
  });
};

// String conversions can re-enter the timeline. Read the live objects in
// the same order as the page sees them and remove in reverse order.
function clear(type: string, name?: unknown) {
  for (let index = entries.length - 1; index >= 0; index--) {
    const entry = entries[index];
    if (matchesEntry(entry, op.CLEAR, name, type, name !== undefined)) entries.splice(index, 1);
  }
}

export function installPerformance() {
  // The window's own object: the document takes its event listeners (HR-Time 3 §7).
  const target = window.performance;
  const members = {
    now: () => virtualNow(),
    timeOrigin: fixedNow,
    toJSON: () => ({ timeOrigin: fixedNow }),
    getEntries: () => [...entries],
    getEntriesByType: (type: unknown) =>
      entries.filter((entry) => matchesEntry(entry, op.BY_TYPE, undefined, type, false)),
    getEntriesByName: (name: unknown, type: unknown) =>
      entries.filter((entry) => matchesEntry(entry, op.BY_NAME, name, type, type !== undefined)),
    mark,
    measure,
    clearMarks: (name: unknown) => clear(spec.mark, name),
    clearMeasures: (name: unknown) => clear(spec.measure, name),
    clearResourceTimings: () => clear(spec.resource),
    setResourceTimingBufferSize: () => {},
  };
  for (const [name, value] of Object.entries(members))
    Object.defineProperty(target, name, { value, configurable: true });
  define("performance", target);
}
