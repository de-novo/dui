// The components of the sheet of text formats (UITextFormattingViewController): groups of buttons
// on one capsule. A row is divided into equal units with 14 points between them, and a component
// takes 1 to 5 of them. The marks stand where the pictures show them.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { chevron, minus, plus } from "../shapes.mjs";
import { italic, lines, listMarks, pencil, pointer, struck, underlined, upDown } from "./format-icons.mjs";

export const ID = "text-format-panel";
const OTHERS = `${ID}-others`;
export const SHRUNK = 386 / 402;
export const small = (value) => round(value * SHRUNK);
export const [SIDE, GAP, HIGH] = [16, 14, 45].map((value) => value * SHRUNK);
/// The space between letters of the drawn size is wider than what is left of that of 17 points.
export const SPACING = -0.08;
/// How far below the top of the sheet its rows begin.
export const HEAD = 65.34;
const CHOSEN = { background: "$tint", color: "#ffffff" };

/// The middle of cell `cell` of `cells` in a component of `units` after `before` of `all` units.
function middleOf({ before, units, all, cell, cells }) {
  const unit = (370 * SHRUNK + GAP) / all;
  const width = units * unit - GAP;
  const wide = (width - (cells - 1) * SHRUNK) / cells;
  return SIDE + before * unit + cell * (wide + SHRUNK) + wide / 2;
}

/// The marks of one button at their measured places around its middle. `marks` pairs the name of
/// a mark with its shape, or its shapes, and a color of its own.
function icon(facts, id, place, row, marks) {
  const found = marks.map(([name]) => facts.probe(id, name));
  const [x, y] = [Math.min(...found.map((one) => one.x)), Math.min(...found.map((one) => one.y))];
  const [right, bottom] = [Math.max(...found.map((one) => one.x + one.width)), Math.max(...found.map((one) => one.y + one.height))];
  // The marks are read from the top of the cut picture, a part of a pixel above the sheet.
  const middle = facts.case(id).lower + HEAD + HIGH / 2 + row * (HIGH + GAP);
  const parts = marks.flatMap(([name, draw, color], at) => [draw(found[at])].flat().map((shape, layer) => {
    const glyph = `format-${name}${layer || ""}`;
    if (!facts.glyphs[glyph]) facts.glyph(glyph, shape);
    return { name, glyph, style: { position: "absolute", left: round(found[at].x - x), top: round(found[at].y - y), width: found[at].width, height: found[at].height, ...(color ? { color } : {}) } };
  }));
  return { name: "icon", style: { position: "relative", width: round(right - x), height: round(bottom - y), shrink: 0, marginStart: round((x + right) - 2 * middleOf(place)), marginTop: round((y + bottom) - 2 * middle) }, parts };
}

/// The second color of a mark, and what it is on a chosen button.
const SECOND = "$formatSecond";

/// A button of a component, chosen while `chosen` holds.
function cell(name, parts, chosen, more = {}) {
  return {
    name,
    style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, height: "fill", alignItems: "center", justifyContent: "center", background: "$formatGroup", ...more },
    ...(chosen ? { when: [{ if: [chosen], style: CHOSEN }] } : {}),
    parts,
  };
}
/// A capital of the system's font as the mark of a button.
const letter = (text, style) => ({ name: "letter", text, style: { whiteSpace: "nowrap", ...style } });

const THIRDS = { before: 0, units: 1, all: 2, cells: 3 };
const ALIGNED = [["start", [1, 0.66, 1, 0.66], 0], ["middle", [1, 0.62, 1, 0.62], 0.5], ["end", [1, 0.66, 1, 0.66], 1]];
const paragraph = ([name, widths, side]) => [name, (mark) => lines(mark, widths.map((width) => width * mark.width), side)];
const align = (facts) => ALIGNED.map((one, at) => cell(one[0], [icon(facts, ID, { ...THIRDS, cell: at }, 2, [paragraph(one)])], `is:alignment=${at}`));
const justified = (facts) => {
  const mark = icon(facts, OTHERS, { before: 0, units: 3, all: 5, cells: 4, cell: 3 }, 0, [paragraph(["justified", [1, 1, 1, 0.66], 0])]);
  return cell("justified", [mark], "is:alignment=3");
};
const lists = (facts) => [["discs", "discLines"], ["dashes", "dashLines"], ["numbers", "numberLines"]].map(([name, beside], at) => {
  const long = (mark) => lines(mark, [1, 1, 1].map(() => mark.width));
  const dots = (mark) => listMarks(mark, name === "discs" ? 1 : 1.7);
  const place = { ...THIRDS, before: 1, cell: at };
  const own = name === "numbers" ? [] : [[name, dots]];
  const second = icon(facts, ID, place, 2, [...own, [beside, long, SECOND]]);
  if (name === "numbers") second.parts.push(...["1", "2", "3"].map((digit, row) => letter(digit, { position: "absolute", left: -5.2, top: round(-2.7 + row * 5.75), fontSize: 6, lineHeight: 6, fontWeight: 800 })));
  const parts = second.parts.map((part) => (part.style.color ? { ...part, when: [{ if: [`is:list=${at}`], style: { color: "$formatSecondChosen" } }] } : part));
  return cell(name, [{ ...second, parts }], `is:list=${at}`);
});
const attributes = (facts, hasStrike) => {
  const place = { before: 0, units: 5, all: 6, cells: 4 };
  const own = (name, at, draw) => icon(facts, ID, { ...place, cell: at }, 0, [[name, draw]]);
  return [
    cell("bold", [letter("B", { fontSize: 19.4, lineHeight: 20, fontWeight: 700, marginEnd: 1.3 })], "has:bold"),
    cell("italic", [own("italic", 1, italic)], "has:italic"),
    cell("underline", [own("underline", 2, underlined)], "has:underline"),
    ...(hasStrike ? [cell("strike", [own("strike", 3, struck)], "has:strikethrough")] : []),
  ];
};
const steps = (facts) => ["smaller", "larger"].map((name, at) => cell(name, [icon(facts, ID, { before: 3, units: 2, all: 6, cells: 2, cell: at }, 1, [[name, (mark) => (at ? plus : minus)(mark, "drawn")]])]));
const pen = (facts) => icon(facts, ID, { before: 5, units: 1, all: 6, cells: 1, cell: 0 }, 1, [["pen", pencil], ["penLine", (mark) => lines(mark, [mark.width]), SECOND]]);

/// The text beside an arrow that moves it.
const beside = (mark) => lines(mark, [1, 1, 1, 0.66].map((share) => share * mark.width));
const indents = (facts) => [["less", "left"], ["more", "right"]].map(([name, side], at) =>
  cell(name, [icon(facts, OTHERS, { before: 3, units: 2, all: 5, cells: 2, cell: at }, 0, [[name, (mark) => pointer(mark, side)], [`${name}Lines`, beside, SECOND]])]));
/// The marks at the two ends of the button that opens the heights of a line.
const lineHeight = (facts) => {
  const whole = { before: 0, units: 3, all: 5, cells: 1, cell: 0 };
  const [end, mark] = [SIDE + 3 * ((370 * SHRUNK + GAP) / 5) - GAP, facts.probe(OTHERS, "up")];
  const left = icon(facts, OTHERS, whole, 1, [["spacing", upDown], ["spacingLines", beside, SECOND]]);
  const right = icon(facts, OTHERS, whole, 1, ["up", "down"].map((name) => [name, (one) => chevron(one, name, "drawn"), "$formatArrow"]));
  left.style.marginStart = round(facts.probe(OTHERS, "spacing").x - SIDE);
  right.style = { ...right.style, marginStart: 0, marginEnd: round(end - mark.x - mark.width) };
  return cell("line-height", [left, right], undefined, { justifyContent: "spaceBetween" });
};
const picked = (facts) => {
  const { width, color } = facts.probe(OTHERS, "dot");
  return cell("picked", [{ name: "dot", style: { width, height: width, borderRadius: round(width / 2), background: { author: "accentColor", else: color } } }]);
};
/// The name of the font and the arrow to the page of fonts.
const fontName = (facts) => cell("font", [
  { name: "name", style: { grow: 1, shrink: 1, minWidth: 0, overflow: "hidden", whiteSpace: "nowrap", fontSize: small(17), letterSpacing: SPACING, lineHeight: small(22), marginBottom: 1.2, marginStart: small(17), color: "$formatInk" }, parts: [{ name: "given", slot: "font" }, { name: "none", only: ["!slot:font"], text: "Default Font" }] },
  open(facts),
]);
function open(facts) {
  const mark = facts.probe(ID, "open");
  if (!facts.glyphs["format-open"]) facts.glyph("format-open", chevron(mark, "right", "drawn"));
  return { name: "open", glyph: "format-open", style: { width: mark.width, height: mark.height, shrink: 0, marginEnd: round(186.34 - mark.x - mark.width), color: "$formatArrow" } };
}

/// The buttons of each component by its key. `extra` names the sizes with one button more.
export const COMPONENTS = {
  "font-attributes": (facts, { isWide }) => attributes(facts, isWide),
  "font-picker": (facts) => [fontName(facts)],
  "font-size": steps,
  "font-point-size": steps,
  "text-alignment": align,
  "alignment-and-justification": (facts) => [...align(facts), justified(facts)],
  indentation: indents,
  "line-height": (facts) => [lineHeight(facts)],
  "list-styles": lists,
  highlight: (facts) => [cell("highlight", [pen(facts)])],
  "highlight-picker": (facts) => [cell("highlight", [pen(facts)]), picked(facts)],
};
