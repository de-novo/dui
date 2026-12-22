// The look tables of rules/controls, by look, and the control a look draws for a kind: its
// own, or that of the one look it extends, as dui_core::controls reads them.
import { readFileSync, readdirSync } from "node:fs";

const folder = new URL("../../rules/controls/", import.meta.url);

/// Every look table, by its `look`.
export function lookTables() {
  return Object.fromEntries(
    readdirSync(folder)
      .filter((name) => name.endsWith(".v1.json") && !name.startsWith("bindings"))
      .map((name) => JSON.parse(readFileSync(new URL(name, folder), "utf8")))
      .map((table) => [table.look, table]),
  );
}

/// The entry that draws `kind` in `look`, with the table it comes from.
export function controlOf(tables, look, kind) {
  const own = tables[look];
  const base = own?.extends ? tables[own.extends] : undefined;
  const table = [own, base].find((one) => one?.controls[kind]);
  return table && { table, control: table.controls[kind] };
}
