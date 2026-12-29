import { checkedProject } from "./rust.mts";
// A single reader handles the whole table, including hidden columns and
// descendants. Only framing and scrolling have separate preparation steps.
import { contentRules } from "./content.mts";
import { transfer } from "./inputs.mts";
import { framed, scrolled } from "./window-host.mts";
import { Missing } from "./missing-fact.mts";

type Action = "rows" | "columns" | "table";
type Found = {
  slots: Record<string, unknown[]>;
  numbers: object;
  states?: string[];
  variant?: string;
};
type Context = { platform: string; name?: string; rule: object; given: Record<string, unknown> };
const read = (tables: Action | "parts", value: object) =>
  transfer({ op: "widget", action: { tables } }, value);

export function withParts(widget: { platform: string; type?: string }) {
  const rule = contentRules(widget.platform, widget.type ?? "", "").exact;
  if (!rule) return widget;
  if (rule.$frame) return framed(widget, rule.$frame);
  const placed = rule.$scroll ? scrolled(widget, rule.$scroll) : widget;
  if (
    !(rule.$passes || rule.$gathers || rule.$rows || rule.$list || rule.$titles || rule.$sections)
  )
    return placed;
  return read("parts", placed);
}

function action(op: Action) {
  return (found: Found, value: unknown, { platform, name, rule, given }: Context) => {
    // Direct arguments already travel in the ordered record. A page of
    // computed rows, on the other hand, is supplied by the caller.
    const source = name !== undefined && given[name] === value ? { name } : { value };
    const result: Found & { ok: boolean; states: string[]; missing?: string } = read(op, {
      platform,
      rule,
      arguments: given,
      ...source,
    });
    if (result.missing) throw new Missing(result.missing);
    for (const [key, items] of Object.entries(result.slots))
      (found.slots[key] ??= []).push(...items);
    Object.assign(found.numbers, result.numbers);
    if (result.states.length) (found.states ??= []).push(...result.states);
    if (result.variant !== undefined) found.variant = result.variant;
    if (!result.ok) return false;
  };
}
export const rows = action("rows");
export const columns = action("columns");
export const table = action("table");

// JS call spread preserves the host's array length and argument limits.
const pagePorts = {
  apply: Reflect.apply,
  rows,
  fill: (content: unknown[], length: number, template: { control: object; platform: unknown }) =>
    content.push(
      ...Array.from({ length }, () => ({
        control: { ...template.control },
        content: [],
        platform: template.platform,
      })),
    ),
};
export const pagedRowsActions = {
  pagedRows: (found: object, value: unknown, context: object) =>
    checkedProject("window_content", "pagedRows", found, value, context, pagePorts),
};
