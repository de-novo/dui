// Node keeps the speaker, its case mapping and the live Map of replacements.
// Rust names the rules and actions and applies their changes to live facts.
import { call, checkedProject } from "./rust.mts";

const ports = {
  call,
  typeError: (message: string) => new TypeError(message),
  map: (rows: [unknown, unknown][]) => new Map(rows),
  say: (speaker: { say(key: string): unknown }, key: string) => speaker.say(key),
  upper: (word: string) => word.toUpperCase(),
};
const live = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `flutter.${name}`, args, undefined, undefined, ports);
type Rule = (scope: object) => any;
type Action = (found: object, value: unknown, context: object) => unknown;
export const flutterRules: Record<string, Rule> = live(
  "rules",
  () => (scope: object) => live("surroundings", scope),
);
export const flutterActions: Record<string, Action> = live(
  "actions",
  (name: string) => (found: object, value: unknown, context: object) =>
    live("content", name, found, value, context),
);
export const adapted = (rules: object | undefined, node: object, theme: object) =>
  live("adapted", rules, node, theme);
export const slotIcons = (
  rule: object,
  data: string,
  facts: object[] | undefined,
  location: object,
) => live("icons", rule, data, facts, location);
export const withWheelBands = (control: object, slots: object, bands?: unknown[]) =>
  live("wheels", control, slots, bands);
export const withFlutterStyles = (node: object, kind?: string) => live("styles", node, kind);
