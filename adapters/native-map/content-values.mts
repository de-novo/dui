// Keep host callbacks and the identity of the caller's collections on the
// Node side. Rust determines what to write, including writes before failure.
import { transfer } from "./inputs.mts";
import { namedEntries } from "./content.mts";
import { ungrouped, type Groups } from "./entry-groups.mjs";

type Fields = Record<string, unknown>;
type Found = {
  children: unknown[];
  first: unknown[];
  style: unknown[];
  states: string[];
  slots: Record<string, unknown[]>;
  numbers: Fields;
  calendar: Fields;
  replaced: Set<string>;
};
type Writes = Pick<Found, "children" | "first" | "states" | "numbers" | "style"> & {
  fields: Fields & { calendar?: Fields };
  slots: [string, unknown[]][];
  resetChildren: boolean;
  resetSlot: string | null;
  replaced: string | null;
  answer: boolean | number | null;
};
type Context = {
  platform: string;
  rule: Fields & { groups?: Groups };
  given: Fields;
  speaker: { say(key: unknown): unknown; complete(view: object, words: unknown): unknown };
};

function apply(found: Found, writes: Writes) {
  if (writes.resetChildren) found.children = writes.children;
  else if (writes.children.length) found.children.push(...writes.children);
  if (writes.resetSlot !== null) found.slots[writes.resetSlot] = [];
  if (writes.replaced !== null) found.replaced.add(writes.replaced);
  for (const [slot, values] of writes.slots) (found.slots[slot] ??= []).push(...values);
  for (const key of ["first", "style", "states"] as const) {
    if (writes[key].length) {
      const target: unknown[] = found[key];
      target.push(...writes[key]);
    }
  }
  const { calendar, ...fields } = writes.fields;
  if (calendar) Object.assign(found.calendar, calendar);
  if (Object.keys(writes.numbers).length) Object.assign(found.numbers, writes.numbers);
  Object.assign(found, fields);
  return writes.answer ?? undefined;
}

function spoken(value: unknown, { rule, speaker }: Context) {
  if (typeof value === "string" && typeof rule.atMost === "number" && value.length > rule.atMost)
    value = speaker.say(rule.longer);
  if (!rule.groups && !rule.words) return value;
  const items: unknown[] = ungrouped(value, rule.groups);
  if (!rule.words || !rule.entry) return items;
  return items.map((item) =>
    item && typeof item === "object" && "type" in item && typeof item.type === "string"
      ? speaker.complete(item, rule.words)
      : item,
  );
}

export const contentValue =
  (values: string) => (found: Found, input: unknown, context: Context) => {
    const { rule, platform, given } = context;
    const prior =
      values === "behind" || values === "barAt"
        ? found.children
        : values === "length" || values === "standsIn"
          ? found.slots[String(rule[values])]
          : undefined;
    const value = values === "slot" ? spoken(input, context) : input;
    const resolved =
      values === "stands" && typeof rule.stands === "string"
        ? { ...rule, stands: namedEntries(platform, rule.stands) }
        : rule;
    const writes: Writes = transfer(
      { op: "widget", action: { values } },
      { rule: resolved, value, arguments: given, prior },
    );
    return apply(found, writes);
  };
