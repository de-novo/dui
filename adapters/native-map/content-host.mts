// Live rule objects, callbacks, and Node exceptions cannot cross JSON.
import { isDeepStrictEqual } from "node:util";
import { call, checkedProject, project as enter } from "./rust.mts";
import { transfer } from "./inputs.mts";
import { plan, prepareValue, returned, ungrouped } from "./observations.mts";
import { catalog, contentRules } from "./content.mts";
import { Missing } from "./missing-fact.mts";
import { request } from "./constructor-host.mts";
import { appearance } from "./appearance.mts";
import { dates } from "./calendar-interop.mts";
import { iconSymbol } from "./icon-host.mts";
import { textPorts } from "./rich-text.mts";
import * as text from "./rich-text.mts";
import * as shortcuts from "./shortcut-host.mts";
import * as windows from "./window-host.mts";
import * as tables from "./tables.mts";
import * as drawing from "./drawing.mts";
import * as widgets from "./widgets.mts";
import * as tree from "./tree.mts";
import { flutterActions } from "./flutter.mts";

const { overlay, topItem, tabItemNumbers, tintColor } = tree;
const { holds, contentPlan } = widgets;
type Speaker = {
  say(key: unknown): unknown;
  complete(view: object, words: unknown): unknown;
};
type Fields = Record<string, any>;
// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Fields, key: string, value: unknown) {
  return key === "itemAnchor" && this.containerAnchor === value ? undefined : value;
}
const rich = {
  ...textPorts,
  appearance,
  plan,
  meshView: drawing.meshView,
  particles: drawing.particles,
  iconSymbol,
  isCalendarValue: dates.bind(undefined, "isCalendarValue"),
  calendarParts: dates.bind(undefined, "calendarParts"),
  equal: isDeepStrictEqual,
  children: (found: object, value: unknown, context: object) =>
    content("registry.act", "children", found, value, context),
  string: String,
  control: (item: { control?: unknown }) => item.control,
  argumentsOf: ({ arguments: tick }: { arguments?: object }) => tick,
  typeOf: (value: unknown) => typeof value,
  fixed: (value: number, digits: number) => value.toFixed(digits),
  predicate:
    (mode: string, value: unknown, values: unknown[], key: string) =>
    (item: unknown, index: number): unknown =>
      text.rich("testSelection", { mode, value, values, key }, item, index, rich),
};
export const partOf = (item: unknown, part: unknown, state: unknown[] = []) =>
  text.rich("partOf", item, part, state, rich);
const ports = {
  plan,
  returned,
  contentRules,
  contentPlan,
  actions: undefined as Record<string, any> | undefined,
  partOf,
  read: readContent,
  set: () => new Set(),
  missing: (error: unknown) => error instanceof Missing,
  control: (item: { control?: unknown }) => item.control,
  concat: (before: unknown[], after: unknown[]) => [...before, ...after],
  slice: (children: unknown[], index: number, end: number) => children.slice(index, end),
  prepend: (style: unknown[], defaults: object) => style.unshift(...Object.entries(defaults)),
  prepareValue,
  ungrouped,
  number: Number,
  say: (speaker: Speaker, key: string) => speaker.say(key),
  push: (target: unknown[], items: unknown[]) => target.push(...items),
  pop: (target: unknown[]) => target.pop(),
  header: ({ content: _content, ...header }: { content?: unknown }) => header,
};
// What the actions of Rust need from Node, by the reader that asks for it.
const actionPorts = {
  call,
  project: enter,
  transfer,
  catalog,
  ungrouped,
  none: null,
  tintColor,
  indicators: enter("navigation_indicators"),
  widgets: ports,
  kits: {
    items: { missing: (message: string) => new Missing(message) },
    navigation: { plan, holds, overlay, topItem, tabItemNumbers },
    dialogs: { string: String, request },
    rich,
  },
  hosted: {
    ...tree.groundActions,
    column: tree.column,
    panes: tree.panes,
    selects: tree.selects,
    selectsTexts: tree.selectsTexts,
    ...windows,
    ...windows.sheetActions,
    ...windows.movedContentActions,
    ...windows.scrollViewActions,
    ...tables,
    ...tables.pagedRowsActions,
    ...drawing.partImageActions,
    ...flutterActions,
    ...widgets.sizingActions,
    ...widgets.maskActions,
    ...widgets.hiddenTextActions,
    ...shortcuts.shortcutActions,
    ...shortcuts.gtkAppsActions,
    ...text.annotatedTextActions,
  },
  missing: (message: string) => new Missing(message),
  typeError: (message: string) => new TypeError(message),
  say: ports.say,
  complete: (speaker: Speaker, view: object, words: unknown) => speaker.complete(view, words),
  add: (set: Set<unknown>, key: unknown) => set.add(key),
  anchored: (request: object) => call(request, anchor),
  items: (selectedCells: Iterable<unknown>) => [...selectedCells],
  two: ([first, second]: Iterable<unknown>) => [first, second],
};
export const content = (op: string, ...args: unknown[]) =>
  checkedProject("live_actions", op, args, undefined, undefined, actionPorts);
/** What each rule does with a value, by its name. Rust holds the table. */
export const ACTIONS: Record<string, (found: any, value: any, context?: any) => any> = content(
  "registry.table",
  (name: string) => (found: object, value: unknown, context?: object) =>
    content("registry.act", name, found, value, context),
);
ports.actions = ACTIONS;
function project(name: string, a: unknown, b?: unknown, c?: unknown) {
  return checkedProject("widget_content", name, a, b, c, ports);
}
export function readContent(node: object, pass = "all", plan?: unknown) {
  return project("readContent", node, pass, plan);
}
export const defaultContent = (node: object) => project("defaultContent", node);
export const withSelected = (items: unknown[], select: unknown, kindOf: unknown) =>
  project("withSelected", items, select, kindOf);
export const withContentColors = (rules: unknown, node: object, context: object) =>
  project("withContentColors", rules, node, context);
export const asCall = (rules: unknown, item: unknown, texts: unknown) =>
  project("asCall", rules, item, texts);
