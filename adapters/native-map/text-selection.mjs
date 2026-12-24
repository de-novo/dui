// The selected text of a field. An application says it as places in its text, counted in UTF-16
// units; the model has one selection for the whole screen, between two text nodes, counted in
// UTF-8 bytes (`textSelection` in docs/en/source-model.md).
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const isPlace = (value) => Number.isInteger(value) && value >= 0;

// `NSRange`, `TextRange` of Compose and `TextSelection` of Flutter. The last two can run
// backwards, from where the user began.
function endsOf({ location, length, start, end, baseOffset, extentOffset }) {
  if (location !== undefined) return [location, location + length];
  const ends = baseOffset === undefined ? [start, end] : [baseOffset, extentOffset];
  return ends.sort((a, b) => a - b);
}
const rangeOf = (value) => {
  const pair = Array.isArray(value) ? value : endsOf(value?.arguments ?? value ?? {});
  return pair.length === 2 && pair.every(isPlace) && pair[0] <= pair[1] ? pair : undefined;
};
const NAMED = ["location", "start", "baseOffset"];
const isRange = (value) => Array.isArray(value) && value.length === 2 && value.every(Number.isInteger);

/** The ranges that a value names: a Swift range, an `NSRange`, several of them, an object of
 * SwiftUI that holds them, or a range of Compose or Flutter. `undefined` for a place without a length, where only a text cursor
 * would show, and for anything else. */
export function rangesOf(value) {
  if (value == null) return [];
  if (isNode(value) && !NAMED.some((name) => value.arguments?.[name] !== undefined)) {
    const { range, ranges } = value.arguments ?? {};
    return range === undefined && ranges === undefined ? undefined : rangesOf(range ?? ranges);
  }
  const ranges = (Array.isArray(value) && !isRange(value) ? value : [value]).map(rangeOf);
  return ranges.some((range) => !range || range[0] === range[1]) ? undefined : ranges;
}

// The place of the text cursor, of `TextRange(3)` or `TextSelection.collapsed(offset: 3)`, which is -1 for none.
function cursorOf({ arguments: { index, offset, start, end, baseOffset, extentOffset } = {} } = {}) {
  const [from = index ?? offset, to = from] = baseOffset === undefined ? [start, end] : [baseOffset, extentOffset];
  return from === to ? from : undefined;
}

/** `selects`: the argument names the selected text, which shows `always` or in one state only.
 * `cursor`: the look draws the text cursor of a focused field, behind its text. */
export function selects(found, value, { rule }) {
  const cursor = rule.cursor && isNode(value) ? cursorOf(value) : undefined;
  // A field of Flutter without a place moves the cursor to the end when it takes the focus.
  if (cursor === -1) return;
  if (cursor !== undefined) return void (found.selected = { cursor });
  const ranges = rangesOf(value);
  if (!ranges) return false;
  if (!ranges.length) return;
  found.selected = { ranges, while: rule.selects };
  // No text cursor stands in a field while some of its text is selected.
  if (rule.cursor) found.numbers.selecting = 1;
}

/** The selected texts themselves, one for each text of a container that holds a part of the selection. */
export function selectsTexts(found, value, { rule }) {
  const texts = [value].flat().map((text) => (isNode(text) ? text.arguments?.text : text));
  if (!texts.every((text) => typeof text === "string")) return false;
  const words = texts.join("");
  if (words) found.selected = { words, while: rule.selectsTexts };
}

/** The range of `words` in a text, or `undefined` when they stand there twice or not at all. */
function rangeWith(text, words) {
  const at = text.indexOf(words);
  return at >= 0 && text.indexOf(words, at + 1) < 0 ? [at, at + words.length] : undefined;
}

/** The text nodes in an element, or `undefined` when a picture between them takes a place too. */
function textsIn(nodes) {
  const texts = nodes.map((node) => (node.kind === "text" ? [node] : node.symbol || node.role === "image" || (node.control && node.control.kind !== "text-label") ? undefined : textsIn(node.children ?? [])));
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
export function selectIn(screen, element, { cursor, words, ranges = [], while: when }) {
  const { text: ids } = element.control?.slots ?? {};
  const texts = textsIn((element.children ?? []).filter(({ id }) => !ids || ids.includes(id)));
  if (cursor !== undefined) {
    const isShown = element.control?.state?.includes("focused");
    return isShown && cursor !== texts?.map(wordsOf).join("").length ? "The look draws the text cursor behind the text only" : undefined;
  }
  if (when !== "always" && !element.control?.state?.includes(when)) return;
  if (ranges.length > 1) return "The model has one range of selected text";
  if (screen.textSelection) return "The model has selected text in one place of the screen";
  const range = words && texts ? rangeWith(texts.map(wordsOf).join(""), words) : ranges[0];
  const [start, end] = texts && range ? [pointAt(texts, range[0], true), pointAt(texts, range[1], false)] : [];
  if (!start || !end) return "The selected range is not one of the text that is shown";
  screen.textSelection = { start, end };
}
