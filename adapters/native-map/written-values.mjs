// Values that code turns into a text, such as a date with a format. The producer runs that code
// and gives the text as the `output` of the format.
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const outputOf = (value) => (isNode(value) && isText(value.arguments?.output) ? value.arguments.output : undefined);
const hasOutput = (value) => isNode(value) && Object.hasOwn(value.arguments ?? {}, "output");

/** The text that a format wrote, as the children of the widget or in a slot of the control. */
export function output(found, value, { rule }) {
  const text = outputOf(value);
  if (text === undefined) return false;
  if (rule.output === "children") found.children.push(text);
  else (found.slots[rule.output] ??= []).push(text);
}

/** A text of several pieces: words, values with the text that was written for them, and views
 * such as an icon. Words beside each other are one text. */
export function pieces(found, value) {
  const read = [value].flat().map((piece) => (hasOutput(piece) ? outputOf(piece) : piece));
  if (!read.every((piece) => isText(piece) || isNode(piece))) return false;
  for (const piece of read) {
    const last = found.children.length - 1;
    if (isText(piece) && isText(found.children[last])) found.children[last] += piece;
    else found.children.push(piece);
  }
}
