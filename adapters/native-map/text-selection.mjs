// The selected text of a field. An application says it as places in its text, counted in UTF-16
// units; the model has one selection for the whole screen, between two text nodes, counted in
// UTF-8 bytes (`textSelection` in docs/en/source-model.md).
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isPlace = (value) => Number.isInteger(value) && value >= 0;

const rangeOf = (value) => {
  const { location, length } = value?.arguments ?? value ?? {};
  const pair = Array.isArray(value) ? value : [location, location + length];
  return pair.length === 2 && pair.every(isPlace) && pair[0] <= pair[1] ? pair : undefined;
};
const isRange = (value) => Array.isArray(value) && value.length === 2 && value.every(Number.isInteger);

/** The ranges that a value names: a Swift range, an `NSRange`, several of them, or an object of
 * SwiftUI that holds them. `undefined` for a place without a length, where only a text cursor
 * would show, and for anything else. */
export function rangesOf(value) {
  if (value == null) return [];
  if (isNode(value) && value.arguments?.location === undefined) {
    const { range, ranges } = value.arguments ?? {};
    return range === undefined && ranges === undefined ? undefined : rangesOf(range ?? ranges);
  }
  const ranges = (Array.isArray(value) && !isRange(value) ? value : [value]).map(rangeOf);
  return ranges.some((range) => !range || range[0] === range[1]) ? undefined : ranges;
}

/** `selects`: the argument names the selected text, which shows `always` or in one state only. */
export function selects(found, value, { rule }) {
  const ranges = rangesOf(value);
  if (!ranges) return false;
  if (ranges.length) found.selected = { ranges, while: rule.selects };
}

/** The text nodes in an element, or `undefined` when a picture between them takes a place too. */
function textsIn(nodes) {
  const texts = nodes.map((node) => (node.kind === "text" ? [node] : node.symbol || node.role === "image" || node.control ? undefined : textsIn(node.children ?? [])));
  return texts.includes(undefined) ? undefined : texts.flat();
}

const wordsOf = ({ parts }) => parts.map(({ value }) => value).join("");
const bytes = (text) => new TextEncoder().encode(text).length;
const isWithinPair = (text, at) => /[\ud800-\udbff]/.test(text[at - 1] ?? "") && /[\udc00-\udfff]/.test(text[at] ?? "");

/** The point `at` UTF-16 units into the texts. A start belongs to the text after it, an end to
 * the one before. */
function pointAt(texts, at, isStart) {
  let left = at;
  for (const node of texts) {
    const words = wordsOf(node);
    if (isStart ? left < words.length : left <= words.length) return isWithinPair(words, left) ? undefined : { node: node.id, offset: bytes(words.slice(0, left)) };
    left -= words.length;
  }
}

/** Puts what is selected in an element on the state of the screen. Answers why it cannot. */
export function selectIn(screen, element, { ranges, while: when }) {
  if (when !== "always" && !element.control?.state?.includes(when)) return;
  if (ranges.length > 1) return "The model has one range of selected text";
  if (screen.textSelection) return "The model has selected text in one place of the screen";
  const { text: ids } = element.control?.slots ?? {};
  const inside = (element.children ?? []).filter(({ id }) => !ids || ids.includes(id));
  const texts = textsIn(inside);
  const [start, end] = texts ? [pointAt(texts, ranges[0][0], true), pointAt(texts, ranges[0][1], false)] : [];
  if (!start || !end) return "The selected range is not one of the text that is shown";
  screen.textSelection = { start, end };
}
