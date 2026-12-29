// Live rule objects, callbacks, and Node exceptions cannot cross JSON. Rust
// holds every operation and calls back through these ports only.
import { isDeepStrictEqual } from "node:util";
import { call, checkedProject, project } from "./rust.mts";
import { readers, transfer } from "./inputs.mts";
import { plan, prepareValue, returned, ungrouped } from "./observations.mts";
import { catalog } from "./content.mts";
import { Missing } from "./missing-fact.mts";
import { request } from "./constructor-host.mts";
import { appearance } from "./appearance.mts";
import { dates, host } from "./calendar-interop.mts";
import { iconPorts, iconSymbol } from "./icon-host.mts";
import { rich, textPorts } from "./rich-text.mts";
import { meshView, particles } from "./drawing.mts";
import { motion, MotionGap } from "./motion-facts.mts";

type Speaker = {
  say(key: unknown): unknown;
  complete(view: object, words: unknown): unknown;
};
type Fields = Record<string, any>;
// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Fields, key: string, value: unknown) {
  return key === "itemAnchor" && this.containerAnchor === value ? undefined : value;
}
const bind =
  (op: string, ...held: unknown[]) =>
  (...args: unknown[]) =>
    content(op, ...held, ...args);
const missing = (message: string) => new Missing(message);
const typeError = (message: string) => new TypeError(message);
const push = (target: unknown[], items: unknown[]) => target.push(...items);
const partOf = (item: unknown, part: unknown, state: unknown[] = []) =>
  rich("partOf", item, part, state, pictures);
const pictures = {
  ...textPorts,
  appearance,
  plan,
  meshView,
  particles,
  iconSymbol,
  isCalendarValue: dates.bind(undefined, "isCalendarValue"),
  calendarParts: dates.bind(undefined, "calendarParts"),
  equal: isDeepStrictEqual,
  children: bind("registry.act", "children"),
  string: String,
  control: (item: { control?: unknown }) => item.control,
  argumentsOf: ({ arguments: tick }: { arguments?: object }) => tick,
  typeOf: (value: unknown) => typeof value,
  fixed: (value: number, digits: number) => value.toFixed(digits),
  predicate:
    (mode: string, value: unknown, values: unknown[], key: string) =>
    (item: unknown, index: number): unknown =>
      rich("testSelection", { mode, value, values, key }, item, index, pictures),
};
// Readers with a handle table of their own, and what each asks Node for.
const kits = {
  items: { missing },
  navigation: {
    plan,
    holds: bind("widgets.holds"),
    overlay: bind("tree.overlay"),
    topItem: bind("tree.top"),
    tabItemNumbers: bind("tree.tabNumbers"),
  },
  dialogs: { string: String, request },
  rich: pictures,
  texts: textPorts,
  icons: { ...iconPorts, slotIcons: bind("flutter.icons") },
  shortcuts: {
    string: String,
    count: (items: unknown[]) => items.length,
    characters: (key: string) => [...key],
    join: (names: unknown[], separator: string) => names.join(separator),
    typeError,
  },
  windows: {
    cycle: () => {
      throw new RangeError("Maximum call stack size exceeded");
    },
    overlay: bind("tree.overlay"),
    motion,
    equal: isDeepStrictEqual,
    omit: (input: object, keys: PropertyKey[]) => {
      const out: Record<PropertyKey, unknown> = { ...input };
      for (const key of keys) delete out[key];
      return out;
    },
    gap: (error: unknown) => error instanceof MotionGap,
    missing,
    typeError,
    declarations: (original: unknown[] | undefined, size: unknown[]) => [
      ...(original ?? []),
      ...size,
    ],
  },
  pages: { apply: Reflect.apply, rows: bind("tables.rows"), fill: bind("tables.fill") },
};
const segmenter = new Intl.Segmenter("en", { granularity: "grapheme" });
const ports: Fields = {
  // Entries to other readers.
  bind,
  call,
  dates: host,
  kits,
  project,
  readers,
  transfer,
  indicators: project("navigation_indicators"),
  // Live values of this process.
  catalog,
  none: null,
  plan,
  prepareValue,
  returned,
  ungrouped,
  readContent,
  partOf,
  // Exception classes, which callers know by identity.
  isMissing: (error: unknown) => error instanceof Missing,
  missing,
  typeError,
  // Text and collections of JavaScript.
  graphemes: (s: string) => Array.from(segmenter.segment(s)).length,
  number: Number,
  upper: (word: string) => word.toUpperCase(),
  set: () => new Set(),
  add: (set: Set<unknown>, key: unknown) => set.add(key),
  map: (rows?: [unknown, unknown][]) => new Map(rows),
  record: (map: Map<unknown, unknown>, key: unknown, value: unknown) => map.set(key, value),
  items: (selectedCells: Iterable<unknown>) => [...selectedCells],
  two: ([first, second]: Iterable<unknown>) => [first, second],
  concat: (before: unknown[], after: unknown[]) => [...before, ...after],
  slice: (children: unknown[], index: number, end: number) => children.slice(index, end),
  sized: (length: number) => Array.from({ length }),
  push,
  pop: (target: unknown[]) => target.pop(),
  prepend: (style: unknown[], defaults: object) => style.unshift(...Object.entries(defaults)),
  remove: (row: Fields, key: string) => delete row[key],
  // Members with a getter or a receiver of the app.
  control: (item: { control?: unknown }) => item.control,
  header: ({ content: _content, ...header }: { content?: unknown }) => header,
  anchored: (request: object) => call(request, anchor),
  say: (speaker: Speaker, key: string) => speaker.say(key),
  complete: (speaker: Speaker, view: object, words: unknown) => speaker.complete(view, words),
};
/** Run an operation of Rust, such as `widgets.prepare` or `tree.layout`. */
export function content(op: string, ...args: unknown[]) {
  return checkedProject("live_actions", op, args, undefined, undefined, ports);
}
/** Add the ports of a module that itself needs these operations. */
export const provide = (more: Fields) => Object.assign(ports, more);
/** What each rule does with a value, by its name. Rust holds the table. */
export const ACTIONS: Record<string, (found: any, value: any, context?: any) => any> = content(
  "registry.table",
  (name: string) => bind("registry.act", name),
);
export function readContent(node: object, pass?: string, plan?: unknown) {
  return content("content.readContent", node, pass, plan);
}
