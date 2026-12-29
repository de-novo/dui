// A field whose words are tokens (`NSTokenField`): each a filled box, or plain words with a comma
// after each but the last. Every token style keeps the bezel of a text field, in a height of its own.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";
import { field as fieldLook } from "./fields.mjs";

const KIND = "token-field";
const PLAIN = "plain";
const idOf = (variant, size) => [variant ? `${KIND}.${variant}` : KIND, size].join("-");
/// How far "Ada" reaches in the system font of 13 points, as `NSString.size(withAttributes:)` says.
const ADA = 23.31;

/// Where the line of the words begins, from their ink: the words of the plain style stand in the
/// middle of their field, so their ink says how far below its line the ink of the same words begins.
function lineTop(facts, variant, size) {
  const plain = idOf(PLAIN, size);
  const { ascender, descender } = facts.cell(plain).font;
  const middle = (facts.frame(plain).height - Math.round(ascender) - Math.round(-descender)) / 2;
  return round(facts.probe(idOf(variant, size), "words").y - facts.probe(plain, "words").y + middle);
}

/// The room beside the words of a token, from the places of the first two in the regular size: the
/// first begins at `start` with `side` before its words, the second `next` after it.
const besideWords = ({ start, side, next }) => ({ start, side, gap: Math.round(next - ADA - 2 * side) });

/// The filled token of a variant: a box of its own height under the top edge of the field.
function filled(facts, variant) {
  const regular = idOf(variant, "regular");
  const [[start], [second]] = facts.probe(regular, "along");
  const words = facts.probe(regular, "words");
  const place = (size) => {
    const [{ start: top, end }] = facts.probe(idOf(variant, size), "down");
    return { top, height: end - top };
  };
  return { ...besideWords({ start, side: Math.round(words.x - words.bearing - start), next: second - start }), place };
}

/// Words with room around them and no box.
function bare(facts, variant) {
  const [words, second] = ["words", "second"].map((name) => facts.probe(idOf(variant, "regular"), name));
  const { x: start } = facts.text(idOf(PLAIN, "regular"));
  const place = (size) => ({ top: 0, height: facts.frame(idOf(variant, size)).height });
  return { ...besideWords({ start, side: Math.round(words.x - words.bearing - start), next: second.x - words.x }), place };
}

/// The styles of a part in each size of a variant. The rounded one names no variant.
function during(variant, of, others = {}) {
  const own = variant ? [`variant:${variant}`] : [];
  const { regular, entries } = sized(of);
  return [...(variant ? [{ if: own, style: { ...regular, ...others } }] : []), ...entries.map((entry) => ({ if: [...own, ...entry.if], style: entry.style }))];
}

export function tokenField(facts) {
  const look = fieldLook(facts);
  const [rounded, squared, apart] = [filled(facts), filled(facts, "squared"), bare(facts, "plain-squared")];
  const plain = { ...bare(facts, "plain-squared"), side: 0, gap: 0, place: (size) => ({ top: 0, height: facts.frame(idOf(PLAIN, size)).height }) };
  const variants = [[undefined, rounded], ["squared", squared], [PLAIN, plain], ["plain-squared", apart]];
  const clear = { background: "#00000000", borderRadius: 0 };
  const field = (variant, { start, gap }) => (size) => ({ height: facts.frame(idOf(variant, size)).height, paddingStart: start, gap });
  const token = ({ side, place }) => (size) => ({ marginTop: place(size).top, height: place(size).height, paddingX: side });
  const words = (variant, { place }) => (size) => ({ marginTop: round(lineTop(facts, variant, size) - place(size).top) });
  const { root } = look;
  const WORDS = `variant:${PLAIN}|plain-squared`;
  Object.assign(root.style, { alignItems: "start", overflow: "hidden", ...field(undefined, rounded)("regular") });
  root.when = [...root.when, ...variants.flatMap(([variant, one]) => during(variant, field(variant, one)))];
  root.parts = [
    {
      name: "token",
      source: "measured",
      repeat: "slot:content",
      style: { alignItems: "start", shrink: 0, borderRadius: Math.round(facts.probe(idOf(undefined, "regular"), "corner")), background: facts.color("token", idOf(undefined, "regular"), "token"), ...token(rounded)("regular") },
      when: [...variants.flatMap(([variant, one]) => during(variant, token(one))), { if: [WORDS], style: clear }],
      parts: [
        { name: "words", style: { whiteSpace: "nowrap", ...words(undefined, rounded)("regular") }, when: variants.flatMap(([variant, one]) => during(variant, words(variant, one))), slot: "item" },
        // Between tokens that keep a space the comma takes none.
        { name: "comma", only: [WORDS, "!last"], style: { marginTop: lineTop(facts, PLAIN, "regular") }, when: [...variants.slice(2).flatMap(([variant, one]) => during(variant, words(variant, one))), { if: ["variant:plain-squared"], style: { width: 0 } }], text: "," },
      ],
    },
  ];
  return look;
}
