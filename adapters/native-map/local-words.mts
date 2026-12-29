// The JS caller holds speaker closures, mutable screen records, and ICU
// instances. Deliver each request to the same Rust domain as its caller.
import { readFileSync } from "node:fs";
import { prepareValue } from "./observations.mts";
import { weekStartOf } from "./calendar-interop.mts";
import { checkedProject } from "./rust.mts";
const { languages } = JSON.parse(
  readFileSync(new URL("../../rules/input/flutter-words.v1.json", import.meta.url), "utf8"),
);
const ports = {
  apply: Reflect.apply,
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
  languages,
  cache: {},
  prepareValue,
  weekStartOf,
  remove: (obj: Record<string, unknown>, key: string) => delete obj[key],
  plural: (locale: string) => new Intl.PluralRules(locale),
  select: (plural: Intl.PluralRules, n: number) => plural.select(n),
  upper: (word: string) => word.toUpperCase(),
  error: (state: object, key: string) => () => project("say", state, key, {}),
  count: (state: object, key: string, plural: Intl.PluralRules) => (n: number) =>
    project("count", state, key, { plural, n }),
  iterable: (values: Iterable<unknown>) => [...values],
  join: (items: unknown[], separator: string) => items.join(separator),
  invalidText: (text: string) => text.replaceAll(/\$(\w+)/g, ""),

  code: (s: string, i: number) => s.charCodeAt(i),
};
function project(action: string, a: unknown, b?: unknown, c?: unknown): any {
  return checkedProject("speaker", action, a, b, c, ports);
}
export function withLanguage(node: object, outer: object = {}, rules: object = {}) {
  return project("language", node, outer, rules);
}
export function withWords(slots: object, control: object, speaker: object, rules: object = {}) {
  return project("words", slots, control, { speaker, rules });
}
export function speakerAt(environment: object = {}, screen: object = {}, rules: object = {}) {
  const state = project("speaker", environment, screen, rules);
  return {
    say: (label: string, values: object = {}) => project("say", state, label, values),
    isKnown: (label: string) => project("known", state, label),
    targetPlatform: state.targetPlatform,
    dates: (names: string[]) => project("dates", state, names),
    complete: (node: object, library: string) => project("complete", state, node, library),
  };
}
