// Keep SDK object references, locale callbacks and JS string coercion live.
import { checkedProject } from "./rust.mts";
const ports = {
  string: String,
  // Capture JS destructuring errors and getters before selecting the key.
  activator: (
    {
      type,
      arguments: { trigger, character, ...given } = {},
    }: { type?: unknown; arguments?: Record<string, unknown> } = {},
    { say, targetPlatform }: { say?: unknown; targetPlatform?: unknown },
  ) => ({
    type,
    arguments: { trigger, character, ...given },
    say: (key: string) => (say as (label: string) => unknown)(key),
    targetPlatform,
  }),
  count: (items: unknown[]) => items.length,
  characters: (key: string) => [...key],
  capitalize: (name: string) => name[0].toUpperCase() + name.slice(1),
  join: (names: unknown[], separator: string) => names.join(separator),
};
function label(name: string, value: unknown, options?: unknown) {
  return checkedProject("shortcut_label", name, value, options, ports);
}
export const acceleratorKeys = (value: unknown) => label("acceleratorKeys", value);
export const acceleratorOf = (key: unknown, modifiers: unknown = []) =>
  label("acceleratorOf", key, modifiers);
export const keySigns = (key: unknown, modifiers: unknown = ["command"]) =>
  label("keySigns", key, modifiers);
export const shortcutText = (value: unknown = {}, speaker: unknown) =>
  label("shortcutText", value, speaker);
function action(name: string) {
  return (found: object, value: unknown, context: object) =>
    checkedProject("shortcut_action", name, found, value, ports, context);
}
export const shortcutActions = {
  gesture: action("gesture"),
  shownSection: action("shownSection"),
  keyColumns: action("keyColumns"),
  keys: action("keys"),
  shortcut: action("shortcut"),
  activator: action("activator"),
  signs: action("signs"),
};
export const gtkAppsActions = { installed: action("installed"), appButtons: action("appButtons") };
