// The rows of a table and its header, for the rule `rows` of rules/input/content.v1.json.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

const inside = (item, names) => names.map((name) => own(item?.arguments, name)).find((part) => part !== undefined);

/** What a cell shows: a text, or the content its class holds, faded when it only stands in. */
function contentOf(cell, { rows: names, faded: [argument, opacity] = [] }) {
  const content = isText(cell) ? cell : inside(cell, names);
  if (!isText(content) && !isNode(content)) return;
  if (own(cell.arguments, argument) !== true) return content;
  return { type: cell.type, declares: [["opacity", opacity]], children: [content] };
}

/** The column a table is sorted by, as a number of its header: `ascending` or `descending`. */
function sortOf({ sorted: [column, ascending] = [] }, given) {
  const at = own(given, column) ?? null;
  if (at === null) return {};
  const name = (own(given, ascending) ?? true) ? "ascending" : "descending";
  return Number.isInteger(at) ? { [name]: at } : undefined;
}

/** A row of a table, or a list of them. `cells` names the argument that holds the cells. */
export function rows(found, value, { platform, rule, given }) {
  if (!Array.isArray(value)) return false;
  const lines = rule.cells ? value.map((row) => [inside(row, [rule.cells]) ?? [], row.arguments?.selected]) : [[value]];
  const numbers = sortOf(rule, given);
  if (!numbers) return false;
  for (const [cells, selected] of lines) {
    const content = cells.map((cell) => contentOf(cell, rule));
    if (content.includes(undefined)) return false;
    const control = {
      kind: "table-row",
      ...(rule.variant && { variant: rule.variant }),
      ...(selected && { state: ["selected"] }),
      ...(Object.keys(numbers).length && { numbers }),
    };
    (found.slots.content ??= []).push({ control, content, platform });
  }
}
