import { verdictOf, verdicts } from "./verdict-host.mts";
import { nativeMotion } from "./motion-facts.mts";
import { inputWrites, convertNativeStyles } from "./style-facts.mts";
import { anchoredViews, withOwnConstraints } from "./geometry.mts";
import { iconSymbol } from "./icon-host.mts";
import { pangoMarkup, annotatedTextActions } from "./rich-text.mts";
import { readContent } from "./content-host.mts";
import { sharedItems } from "./content-items.mts";
import { preparedActions } from "./prepared-host.mts";
import { pagedRowsActions } from "./tables.mts";
// Test transport for live Node dates, Intl, callbacks and the installed
// native-map Wasm module. Rust supplies every input and checks every reply.
import { createInterface } from "node:readline";
import { factProblem, resolveValues, sdkTags } from "./native-values.mts";
import { convertElement, foldSelection } from "./offline-styles.mts";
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
import { calendarFacts, calendarOf, isCalendarValue } from "./calendar-values.mts";
import { closedDays, dateIn, dateOf, secondsOf, yearsOf } from "./calendar-host.mts";
import {
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekOf,
  weekStartOf,
  weekdayNames,
} from "./calendar-interop.mts";
import { numbersAround, wheelsOf } from "./wheel-rows.mts";
import { controlTree, controlScreen } from "./controls.mts";
import { convertWidget } from "./proof-host.mts";

import { composedArguments } from "./device.mts";
import { layout } from "./tree.mts";
import { androidLayout } from "../../scripts/platforms/android.mjs";
import { androidPartRules } from "./android-context.mts";
import { definingInput } from "./inputs.mts";
import {
  convertCase,
  problemOf,
  surroundingProofs,
  surroundingFiles,
  readSurroundings,
} from "./context-proof.mts";
import { applePlaceRules, transformedColorRules, grayOf } from "./visual-context.mts";
const visualRules = { ...applePlaceRules, ...transformedColorRules };
import {
  acceleratorKeys,
  acceleratorOf,
  keySigns,
  shortcutText,
  gtkAppsActions,
  shortcutActions,
} from "./shortcut-host.mts";
import { speakerAt } from "./local-words.mts";
import { gtkAboutActions, gtkFontsActions, fontOf } from "./dialog-host.mts";
const contentActions = {
  ...gtkAppsActions,
  ...shortcutActions,
  ...gtkAboutActions,
  ...gtkFontsActions,
};
import { framed, sheetNumbers, scrollViewActions } from "./window-host.mts";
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

import { androidLook } from "./rust.mts";
import { colorsOf } from "./look-colors.mts";
const api = {
  held: (value: unknown) => value,
  keys: (value: object) => Object.keys(value),
  invoke: (call: (...args: unknown[]) => unknown, ...args: unknown[]) => call(...args),
  androidTable: androidLook.bind(undefined, "table"),
  paletteItems: (...args: Parameters<typeof colorsOf>) => Array.from(colorsOf(...args)),
  definingInput,
  surroundingFiles,
  surroundingEntries: () => [...surroundingProofs()],
  contextResults: (name: string) => {
    const { platform, cases } = readSurroundings(name);
    return {
      platform,
      cases: cases.map(
        (entry: Omit<Parameters<typeof convertCase>[0], "platform"> & { gives: unknown }) => ({
          entry,
          matches: isDeepStrictEqual(convertCase({ platform, ...entry }), entry.gives),
        }),
      ),
    };
  },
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
  iconSymbol,
  pangoMarkup,
  markupReferences(first: string, second: string) {
    const a = pangoMarkup(first)[0].declares;
    const b = pangoMarkup(second)[0].declares;
    return [a[0] === b[0], a[1] === b[1], a[1][1] === b[1][1]];
  },
  richAction(name: keyof typeof annotatedTextActions, value: unknown, rule: object, given: object) {
    const found = { children: [] };
    const answer = annotatedTextActions[name](found, value, { rule, given });
    return { found, answer };
  },
  readContent,
  prepared(
    name: keyof typeof preparedActions | "sharedItems",
    value: unknown,
    rule: object,
    given: object,
  ) {
    const found = { slots: {}, numbers: {}, style: [] };
    const answer = { ...preparedActions, sharedItems }[name](found, value, { rule, given });
    return { found, answer };
  },
  sheetNumbers,
  pictureFrame(view: { type: string }) {
    const result = framed(view, contentRules("macos", view.type, "").exact.$frame);
    return { result, same: result === view };
  },
  tablePage(source: object, given: object, environment: object) {
    const found = { numbers: {}, slots: {} };
    const result = pagedRowsActions.pagedRows(found, source, {
      platform: "flutter",
      rule: { pagedRows: { rows: ["child"], cells: "cells" } },
      given,
      speaker: speakerAt(environment),
    });
    return { result, found };
  },
  windowScroll(style: string, rule: object, given: object) {
    const found = { children: [{ type: "document", arguments: {} }], style: [] };
    scrollViewActions.scrollers(found, style, { rule, given });
    return found;
  },
  observeSdk,
  recordedSdk,
  fontOf,
  contentAction(name: keyof typeof contentActions, value: unknown, rule: object, given: object) {
    const found = { slots: {}, numbers: {}, children: [] };
    const answer = contentActions[name](found, value, { rule, given });
    return { found, answer };
  },
  acceleratorKeys,
  acceleratorOf,
  keySigns,
  shortcut: (value: unknown, environment: object) => shortcutText(value, speakerAt(environment)),
  grayOf,
  visual(
    name: keyof typeof visualRules,
    rule: object,
    value: unknown,
    near: unknown,
    scheme: unknown,
  ) {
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
  androidPartNames: () => Object.keys(androidPartRules),
  layout,
  androidLayout,
  composed(node: { arguments: object }) {
    const value = composedArguments(node);
    return [value, value === node.arguments];
  },
  calendarFacts,
  calendarOf,
  isCalendarValue,
  closedDays,
  dateIn,
  dateOf,
  secondsOf,
  yearsOf,
  daysAround,
  daysOf,
  decorationsOf,
  following,
  weekOf,
  weekStartOf,
  weekdayNames,
  numbersAround,
  wheelsOf,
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
  if (v?.$number) return v.$number === "infinity" ? Infinity : NaN;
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
  for (const [name, args] of JSON.parse(line, live) as Query[]) {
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
