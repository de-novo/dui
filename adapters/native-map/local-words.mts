// The caller holds speaker closures and mutable screen records.
import { readFileSync } from "node:fs";
import { host } from "./calendar-interop.mts";
import { checkedProject } from "./rust.mts";
const { languages } = JSON.parse(
  readFileSync(new URL("../../rules/input/flutter-words.v1.json", import.meta.url), "utf8"),
);
const ports = {
  ...host,
  languages,
  apply: Reflect.apply,
  iterable: (values: Iterable<unknown>) => [...values],
  // Rust names the operation that a member of the speaker runs later.
  bound:
    (operation: string, held: unknown[]) =>
    (...given: unknown[]) =>
      words(operation, ...held, ...given),
};
const words = (operation: string, ...args: unknown[]) =>
  checkedProject("live_dates", operation, args, undefined, undefined, ports);
export const withLanguage = (node: object, outer?: object, rules?: object) =>
  words("withLanguage", node, outer, rules);
export const withWords = (slots: object, control: object, speaker: object, rules?: object) =>
  words("withWords", slots, control, speaker, rules);
export const speakerAt = (environment?: object, screen?: object, rules?: object) =>
  words("speakerAt", environment, screen, rules);
