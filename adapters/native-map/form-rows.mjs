// A form in columns: the titles of its fields stand in a column of their own, before the fields.
import { holds } from "./rule-conditions.mjs";

const isTold = (value) => value !== undefined && value !== null;

/** The title of a field that the form writes beside it, and the field without it. */
function titled(one, names) {
  const given = one?.arguments ?? {};
  const name = names?.find((candidate) => isTold(given[candidate]));
  if (!name) return { title: "", field: one };
  const { [name]: title, ...others } = given;
  return { title, field: { ...one, arguments: others } };
}

/** The rows of a form with a title and a field each, one after the other, when a field has a title.
 * `$titles` of rules/input/content.v1.json names the arguments that hold one, by class. */
export function inColumns(node, rule, { read, write }) {
  if (!holds(rule, node.arguments ?? {})) return node;
  const rows = read(node).map((one) => titled(one, rule.of[one?.type]));
  if (!rows.some(({ title }) => title !== "")) return node;
  const cells = rows.flatMap(({ title, field }) => [{ type: rule.cell, content: [title].flat() }, field]);
  return { ...write(node, cells), gives: { ...node.gives, numbers: { ...node.gives?.numbers, titled: 1 } } };
}
