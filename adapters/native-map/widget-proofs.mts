import { verdictOf, verdicts } from "./verdict-host.mts";
import { nativeMotion } from "./motion-facts.mts";
import { inputWrites, convertNativeStyles } from "./style-facts.mts";
import { anchoredViews, withOwnConstraints } from "./geometry.mts";
import { ACTIONS, content, readContent } from "./content-host.mts";
// Test transport for live Node dates, Intl, callbacks and the installed
// native-map Wasm module. Rust supplies every input and checks every reply.
import { createInterface } from "node:readline";
import { factProblem, resolveValues, sdkTags } from "./native-values.mts";
import { convertElement, foldSelection, modules } from "./offline-styles.mts";
function observeSdk(raw: string) {
  const facts = JSON.parse(raw, (_, v) => (v?.$bigint !== undefined ? BigInt(v.$bigint) : v));
  const values = resolveValues(facts) as { value: unknown; unit?: string }[];
  return {
    values: values.map(({ value, unit }) => [value, unit, sdkTags(value)]),
    output: convertElement(facts),
  };
}
function recordedSdk(line: string) {
  const [fact, expected] = JSON.parse(line);
  const [{ value, unit }] = resolveValues([fact]) as { value: unknown; unit?: string }[];
  return [JSON.stringify([value, unit, sdkTags(value)]), JSON.stringify(expected)];
}
import { controlTree, controlScreen } from "./controls.mts";
import { convertWidget } from "./proof-host.mts";
import { androidLayout } from "../../scripts/platforms/android.mjs";
import { definingInput } from "./inputs.mts";
import {
  convertCase,
  problemOf,
  surroundingProofs,
  surroundingFiles,
  contextResults,
} from "./context-proof.mts";
const { applePlaceRules, transformedColorRules, grayOf } = modules["visual-context"];
const visualRules = { ...applePlaceRules, ...transformedColorRules };
const speakerAt = content.bind(undefined, "words.speakerAt");
const pangoMarkup = content.bind(undefined, "texts.pangoMarkup");
import { constructorPorts } from "./constructor-host.mts";
import { contentRules, changeRules } from "./content.mts";
import {
  proofFiles,
  proofOf,
  provenInputs,
  readCases,
  placesOfItems,
  proofPorts,
} from "./proof-host.mts";
import { isDeepStrictEqual } from "node:util";
import { validateNode } from "./offline-styles.mts";
// Keep JSON property order and undefined values until Node has compared
// each live result. The Rust suite checks the observations.
function recordedContent(name: string) {
  return readCases(name).cases.map(
    (entry: { platform: string; widget: Parameters<typeof convertWidget>[1]; gives: unknown }) => {
      const { platform, widget, gives } = entry;
      const root = {
        platform,
        ...widget,
        location: { file: "app", line: 1, column: 1, start: 0, end: 1 },
      };
      const node = controlTree(root, proofPorts.empty);
      return {
        entry,
        node,
        matches: isDeepStrictEqual(convertWidget(platform, widget), gives),
        valid: validateNode(node),
      };
    },
  );
}

import { androidLook, checkedProject } from "./rust.mts";
const api = {
  held: (value: unknown) => value,
  keys: (value: object) => Object.keys(value),
  invoke: (call: (...args: unknown[]) => unknown, ...args: unknown[]) => call(...args),
  androidTable: androidLook.bind(undefined, "table"),
  composeShapes: androidLook.bind(undefined, "compose-shapes"),
  paletteItems: (...args: unknown[]) => Array.from(content("looks.tokens", ...args)),
  definingInput,
  surroundingFiles,
  surroundingEntries: () => [...surroundingProofs()],
  contextResults,
  proofFiles,
  recordedContent,
  proofOf,
  itemPlaces: (control: object) => [...placesOfItems(control)],
  provenInput: (key: string) => provenInputs().get(key),
  emptyControl: (root: Parameters<typeof controlTree>[0]) => controlTree(root, proofPorts.empty),
  verdictOf,
  unproven: (rows: string[][]) => verdicts(rows, new Map()),
  proven: (rows: string[][], key: string, where: string) =>
    verdicts(rows, new Map([[key, { where }]])),
  observeHighlight(input: any) {
    const [part, selected] = input.parts;
    const color = selected.style[0];
    const result = foldSelection(input);
    return [
      result,
      result.style[0].from === color.from,
      result.unresolvedStyle[1] === selected.unresolvedStyle[0],
      result.parts?.[0] === part,
      color.when,
    ];
  },
  controlScreen,
  usualLabel: (key: string) => speakerAt({}, {}, changeRules("flutter").words).say(key),
  inputWrites,
  orderedProblem(api: string, pairs: [string, unknown][]) {
    return factProblem(
      resolveValues([{ platform: "iOS", value: { api, args: Object.fromEntries(pairs) } }])[0],
    );
  },
  observeStyle(facts: { from: { location: object } }[]) {
    const writes = convertNativeStyles(facts);
    const origins = writes.map(
      (r: { style?: { from: object }; unresolvedStyle?: { location: object } }) =>
        facts.findIndex((f) =>
          r.style ? f.from === r.style.from : f.from.location === r.unresolvedStyle?.location,
        ),
    );
    return { writes, origins };
  },
  anchorBindings(elements: object[], direction: string, types: unknown[]) {
    const { constraints, inBar } = anchoredViews(elements, [direction], types);
    return [[...constraints], [...inBar]];
  },
  withOwnConstraints,
  convertElement,
  iconSymbol: content.bind(undefined, "icons.iconSymbol"),
  pangoMarkup,
  markupReferences(first: string, second: string) {
    const a = pangoMarkup(first)[0].declares;
    const b = pangoMarkup(second)[0].declares;
    return [a[0] === b[0], a[1] === b[1], a[1][1] === b[1][1]];
  },
  richAction(name: string, value: unknown, rule: object, given: object) {
    const found = { children: [] };
    const answer = ACTIONS[name](found, value, { rule, given });
    return { found, answer };
  },
  readContent,
  prepared(name: string, value: unknown, rule: object, given: object) {
    const found = { slots: {}, numbers: {}, style: [] };
    const answer = ACTIONS[name](found, value, { rule, given });
    return { found, answer };
  },
  sheetNumbers: content.bind(undefined, "windows.sheetNumbers"),
  pictureFrame(view: { type: string }) {
    const result = content(
      "windows.framed",
      view,
      contentRules("macos", view.type, "").exact.$frame,
    );
    return { result, same: result === view };
  },
  tablePage(source: object, given: object, environment: object) {
    const found = { numbers: {}, slots: {} };
    const result = ACTIONS.pagedRows(found, source, {
      platform: "flutter",
      rule: { pagedRows: { rows: ["child"], cells: "cells" } },
      given,
      speaker: speakerAt(environment),
    });
    return { result, found };
  },
  windowScroll(style: string, rule: object, given: object) {
    const found = { children: [{ type: "document", arguments: {} }], style: [] };
    ACTIONS.scrollers(found, style, { rule, given });
    return found;
  },
  observeSdk,
  recordedSdk,
  fontOf: (value: unknown) =>
    checkedProject(
      "dialog_action",
      "fontOf",
      {},
      value,
      {},
      {
        string: String,
        request: constructorPorts.request,
      },
    ),
  contentAction(name: string, value: unknown, rule: object, given: object) {
    const found = { slots: {}, numbers: {}, children: [] };
    const answer = ACTIONS[name](found, value, { rule, given });
    return { found, answer };
  },
  acceleratorKeys: content.bind(undefined, "shortcuts.acceleratorKeys"),
  acceleratorOf: content.bind(undefined, "shortcuts.acceleratorOf"),
  keySigns: content.bind(undefined, "shortcuts.keySigns"),
  shortcut: (value: unknown, environment: object) =>
    content("shortcuts.shortcutText", value, speakerAt(environment)),
  grayOf,
  visual(name: string, rule: object, value: unknown, near: unknown, scheme: unknown) {
    const calls: unknown[] = [];
    try {
      const operation: (context: any) => unknown = visualRules[name];
      const result = operation({
        rule,
        read: [{ value }],
        like: (path: string, value: unknown) => ({ path, value }),
        near: () => near,
        take: (key: string) => calls.push(key),
        around: (key: string) => {
          calls.push(key);
          return scheme;
        },
      });
      return { result, calls };
    } catch (error) {
      if (!(error instanceof Error)) throw error;
      return { error: error.message, calls };
    }
  },
  convertCase,
  problemOf,
  androidPartNames: () => Object.keys(modules["android-context"].androidPartRules),
  layout: content.bind(undefined, "tree.layout"),
  androidLayout,
  composed(node: { arguments: object }) {
    const value = content("device.composed", node);
    return [value, value === node.arguments];
  },
  calendarFacts: content.bind(undefined, "dates.calendarFacts"),
  calendarOf: content.bind(undefined, "dates.calendarOf"),
  isCalendarValue: content.bind(undefined, "dates.isCalendarValue"),
  closedDays: content.bind(undefined, "dates.closedDays"),
  dateIn: content.bind(undefined, "dates.dateIn"),
  dateOf: content.bind(undefined, "dates.dateOf"),
  secondsOf: content.bind(undefined, "dates.secondsOf"),
  yearsOf: content.bind(undefined, "dates.yearsOf"),
  daysAround: content.bind(undefined, "dates.daysAround"),
  daysOf: content.bind(undefined, "dates.daysOf"),
  decorationsOf: content.bind(undefined, "dates.decorationsOf"),
  following: content.bind(undefined, "dates.following"),
  weekOf: content.bind(undefined, "dates.weekOf"),
  weekStartOf: content.bind(undefined, "dates.weekStartOf"),
  weekdayNames: content.bind(undefined, "dates.weekdayNames"),
  numbersAround: content.bind(undefined, "dates.numbersAround"),
  wheelsOf: content.bind(undefined, "dates.wheelsOf"),
  controlTree,
  convertedTree: (root: Parameters<typeof controlTree>[0]) => controlTree(root, convertElement),
  convertedScreen: (root: Parameters<typeof controlScreen>[0]) =>
    controlScreen(root, convertElement),
  convertWidget,
  observeMotion(
    facts: { from: { location: object }; trigger?: object; source?: { node: object } }[],
  ) {
    const result = nativeMotion(facts, { target: "card", convert: convertElement });
    const own = result.animations.map((run: { location: object; trigger?: object }) => [
      facts.findIndex((fact) => fact.from.location === run.location),
      facts.findIndex((fact) => fact.trigger !== undefined && fact.trigger === run.trigger),
    ]);
    const copies = result.parts.map((part: { copyOf?: object }) =>
      facts.findIndex((fact) => fact.source !== undefined && fact.source.node === part.copyOf),
    );
    return { result, own, copies };
  },
};
// Run one Rust test step against the live modules. Rust names the exports,
// supplies the inputs and checks the replies. This part only carries values
// that JSON cannot: references, callbacks, getters, symbols, maps, sets, key
// order, undefined and non-finite numbers.
const values = new Map<string, any>();
const logs = new Map<string, unknown[]>();
// A Map reads as the list of its entries, in a path as in a reply.
const follow = (root: any, path: string[]) =>
  path.reduce((at, key) => (at instanceof Map ? [...at] : at)[key], root);
async function sibling(name: string) {
  const [file, ...path] = name.split(".");
  if (Object.hasOwn(modules, file)) return follow(modules[file], path);
  // `platforms/<file>` names a script converter. Other names are siblings.
  const from = file.startsWith("platforms/") ? "../../scripts/" : "./";
  return follow(await import(`${from}${file}.mts`), path);
}
async function held(v: any): Promise<any> {
  if (Array.isArray(v)) {
    const out: unknown[] = [];
    for (const item of v) out.push(await held(item));
    return out;
  }
  if (v === null || typeof v !== "object" || Object.getPrototypeOf(v) !== Object.prototype)
    return v;
  if (v.$export) return sibling(v.$export);
  if (v.$ref) {
    // A held value or a log. A list keeps member names that contain a dot.
    const [name, ...path] = Array.isArray(v.$ref) ? v.$ref : v.$ref.split(".");
    if (!values.has(name) && !logs.has(name)) throw new Error(`Nothing is held as ${name}`);
    return follow(values.has(name) ? values.get(name) : logs.get(name), path);
  }
  if (v.$log) {
    const { returns, fresh, table, throws, names, as } = await held({ ...v, $log: undefined });
    return (...args: any[]) => {
      const row = as === undefined ? args : [as, ...args];
      logs.set(v.$log, [...(logs.get(v.$log) ?? []), row]);
      if (throws !== undefined) throw new Error(throws);
      if (fresh !== undefined) return structuredClone(fresh);
      // Name the first arguments, then add the members of the next one.
      if (names) {
        const named = names.map((name: string, i: number) => [name, args[i]]);
        return { ...Object.fromEntries(named), ...args[names.length] };
      }
      return table && String(args[0]) in table ? table[String(args[0])] : returns;
    };
  }
  // Text and entries keep the key order that Rust would sort.
  if (typeof v.$json === "string") return JSON.parse(v.$json);
  if (v.$object) return Object.fromEntries(await held(v.$object));
  if (v.$set) return new Set(await held(v.$set));
  if (v.$map) return new Map(await held(v.$map));
  if (v.$symbol) return Symbol(v.$symbol);
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(v)) {
    const get = v[key]?.$getter && (await held(v[key].$getter));
    if (get) Object.defineProperty(out, key, { get, enumerable: true, configurable: true });
    else out[key] = await held(v[key]);
  }
  return out;
}
function wire(v: any, above: unknown[] = []): unknown {
  if (v === undefined) return { $undefined: true };
  if (typeof v === "number" && (!Number.isFinite(v) || Object.is(v, -0)))
    return { $number: Object.is(v, -0) ? "-0" : String(v) };
  if (typeof v === "function") return { $function: true };
  if (typeof v === "symbol") return { $symbol: v.description };
  if (v === null || typeof v !== "object" || v instanceof Date) return v;
  if (above.includes(v)) return { $cycle: true };
  const within = [...above, v];
  if (v instanceof Map || v instanceof Set) return [...v].map((item) => wire(item, within));
  if (Array.isArray(v)) return Array.from(v, (item) => wire(item, within));
  // Reporting a value must not run its getters.
  const getter = (key: string) => Object.getOwnPropertyDescriptor(v, key)?.get;
  return Object.fromEntries(
    Object.keys(v).map((key) => [key, getter(key) ? { $getter: true } : wire(v[key], within)]),
  );
}
const steps: Record<string, (...args: any[]) => unknown> = {
  $let: (name: string, value: unknown) => (values.set(name, value), wire(value)),
  $call(name: string | null, operation: (...args: unknown[]) => unknown, args: unknown[]) {
    try {
      const value = operation(...args);
      if (name !== null) values.set(name, value);
      return { value: wire(value) };
    } catch (error) {
      if (name !== null) values.set(name, error);
      const { name: kind, message } = error as Error;
      return { error: { name: kind, message } };
    }
  },
  $set: (target: any, key: string, value: unknown) => ((target[key] = value), wire(target)),
  $same: (a: unknown, b: unknown) => a === b,
  $show: (value: unknown) => wire(value),
  $text: (value: unknown) => JSON.stringify(value) ?? null,
  $calls: (name: string) => wire(logs.get(name) ?? []),
};
type Query = [string, unknown[]];
function live(_: string, v: any) {
  if (v && typeof v === "object") {
    for (const key of Object.keys(v)) if (v[key]?.$undefined === true) v[key] = undefined;
  }
  if (v?.$date !== undefined) return new Date(v.$date);
  if (v?.$intl) return new Intl.DateTimeFormat(v.$intl, { timeZone: "UTC" });
  if (v?.$cycle) return Object.assign(v, { arguments: v });
  if (v?.$callback) return () => v.$callback;
  if (v?.$whole !== undefined) return BigInt(v.$whole);
  if (v?.$unit !== undefined) return String.fromCharCode(v.$unit);
  if (v?.$ordered) return Object.fromEntries(v.$ordered);
  if (v?.$lookup) return (key: string) => v.$lookup[key];
  if (v?.$number === "infinity") return Infinity;
  if (typeof v?.$number === "string") return Number(v.$number);
  return v;
}
// `$reply` passes a live result of the same batch, with its functions and identities.
function linked(value: any, replies: unknown[], seen = new Set<unknown>()): unknown {
  if (value?.$reply) return value.$reply.reduce((at: any, key: string) => at[key], replies);
  if (value && typeof value === "object" && !seen.has(value)) {
    seen.add(value);
    for (const key of Object.keys(value)) value[key] = linked(value[key], replies, seen);
  }
  return value;
}
// A name with `#` is an export of the module at that path from the repository root.
async function exported(name: string) {
  const [module, member = name] = name.split("#");
  const from: Record<string, unknown> =
    member === name ? api : await import(new URL(`../../${module}`, import.meta.url).href);
  if (!Object.hasOwn(from, member)) throw new Error(`No export ${name}`);
  return from[member];
}
// Each line is one batch and gets one line of replies.
for await (const line of createInterface({ input: process.stdin })) {
  const replies: unknown[] = [];
  values.clear();
  logs.clear();
  for (const [name, args] of JSON.parse(line, live) as Query[]) {
    if (Object.hasOwn(steps, name)) {
      replies.push(steps[name](...(await held(args))));
      continue;
    }
    const found = await exported(name);
    replies.push(
      typeof found === "function"
        ? Reflect.apply(found, undefined, linked(args, replies) as unknown[])
        : found,
    );
  }
  const told = replies.map((value) => (value === undefined ? { $undefined: true } : value));
  process.stdout.write(JSON.stringify(told) + "\n");
}
