// The counter below a field with a greatest length: "3/10", or what the app's own code makes.
// `fieldCounter` of rules/input/content names the classes.
import { returned } from "./callback-results.mjs";

const isGiven = (value) => value !== undefined && value !== null;
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const letters = new Intl.Segmenter("en", { granularity: "grapheme" });

/** The field with its counter. A decoration with one of its own keeps that. */
export function withCounter(rules, node, nameOf) {
  if (!rules || !rules.fields.includes(nameOf(node.type, Object.fromEntries(rules.fields.map((name) => [name, true]))))) return node;
  const { buildCounter, maxLength, ...rest } = node.arguments ?? {};
  if (!isGiven(buildCounter) && !isGiven(maxLength)) return node;
  const decoration = isNode(rest.decoration) ? rest.decoration.arguments : rest;
  if (isGiven(decoration?.counter) || isGiven(decoration?.counterText)) return { ...node, arguments: rest };
  if (isGiven(buildCounter)) {
    const made = returned(buildCounter);
    if (made === undefined) return { ...node, arguments: { ...rest, buildCounter } };
    return { ...node, arguments: { ...rest, ...(made !== null && { counter: made }) } };
  }
  const most = maxLength === rules.none.name ? rules.none.value : maxLength;
  if (typeof most !== "number") return node;
  const text = rest.controller?.arguments?.text ?? rest.text ?? rest.initialValue ?? "";
  if (typeof text !== "string") return node;
  const count = [...letters.segment(text)].length;
  const isOver = most > 0 && count > most;
  return { ...node, arguments: { ...rest, counterText: most > 0 ? `${count}/${most}` : `${count}`, ...(isOver && !isGiven(decoration?.errorText) && !isGiven(rest.errorText) && { errorText: "" }) } };
}
