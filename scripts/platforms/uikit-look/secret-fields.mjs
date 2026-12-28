// The field that hides what a person writes: a text field whose characters are discs. UIKit draws
// a disc of its own; the bullet of the system font has the same shape, so the text is written in the
// size whose bullet is as large, where the host's pictures show the discs.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { field } from "./fields.mjs";

const PLAIN = "password-field";

/// The discs of a case: how wide one is, how far apart they stand, and the middle of the first.
function discs(facts, id, count) {
  const { x, y, width, height, area } = facts.probe(id, "bullets");
  // Each stands on whole pixels, so the box around one is as wide as it is high.
  return { size: 2 * Math.sqrt(area / count / Math.PI), step: (width - height) / (count - 1), first: { x: x + height / 2, y: y + height / 2 } };
}

/// The style in which the bullets of the system font stand where the discs do.
function written(facts) {
  const { parts, texts } = facts.case(PLAIN);
  const { size, step, first } = discs(facts, PLAIN, texts.string.length);
  const { bullet } = parts;
  const grown = size / bullet.box.width;
  const [middle, over] = [bullet.box.x + bullet.box.width / 2, bullet.box.y + bullet.box.height / 2];
  const { height } = facts.frame(PLAIN);
  return {
    position: "relative",
    fontSize: round(bullet.fontSize * grown),
    letterSpacing: round(step - bullet.advance * grown),
    marginStart: round(first.x - parts.textRect.x - middle * grown),
    // The middle of the line lies at the middle of the field.
    top: round(first.y - height / 2 - ((bullet.ascent - bullet.descent) / 2 - over) * grown),
    lineHeight: height,
  };
}

/// The words of a text field, with those that a person writes as discs.
const hidden = (facts, words) => words.map((part) => (part.slot === "text" ? { ...part, style: { ...part.style, ...written(facts), textMask: "disc" } } : part));

export function passwordField(facts) {
  const look = field(facts);
  const { root } = look;
  const bare = { if: ["variant:borderless"], style: { height: facts.frame(`${PLAIN}.borderless`).height } };
  return {
    source: "secretField",
    open: [...look.open, { if: ["styled:fontSize"], what: "How large the discs are in a font size that the application sets, which the UIKit host has not measured" }],
    root: { ...root, when: [...root.when, bare], parts: root.parts.map((part) => (part.name === "words" ? { ...part, parts: hidden(facts, part.parts) } : part)) },
  };
}
