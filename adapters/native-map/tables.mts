// Node keeps the exception class and the limits of its own arrays and calls.
import { call, checkedProject } from "./rust.mts";
import { catalog } from "./content.mts";
import { transfer } from "./inputs.mts";
import { framed, scrolled } from "./window-host.mts";
import { Missing } from "./missing-fact.mts";

const ports = {
  call,
  transfer,
  catalog,
  typeError: (message: string) => new TypeError(message),
  framed,
  scrolled,
  missing: (message: string) => new Missing(message),
  sized: (length: number) => Array.from({ length }),
  push: (target: unknown[], items: unknown[]) => target.push(...items),
};
const live = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `tables.${name}`, args, undefined, undefined, ports);
const action = (name: string) => (found: object, value: unknown, context: object) =>
  live(name, found, value, context);
export const withParts = (widget: { platform: string; type?: string }) => live("parts", widget);
export const rows = action("rows");
export const columns = action("columns");
export const table = action("table");

const pagePorts = {
  apply: Reflect.apply,
  rows,
  fill: (content: unknown[], length: number, template: object) =>
    live("fill", content, length, template),
};
export const pagedRowsActions = {
  pagedRows: (found: object, value: unknown, context: object) =>
    checkedProject("window_content", "pagedRows", found, value, context, pagePorts),
};
