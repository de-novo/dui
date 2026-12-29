// The bars of an iPhone where they differ from those of the UIKit host under Mac Catalyst: the room
// at the sides, and the texts, which stand on the pixels of a screen with three for a point. The
// labels of the pictures say where.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { film, label, pair } from "./shared.mjs";

/// How far the first capsule stands from the side of the screen, in all the pictures of the bar.
const SIDE = 16;
const [BAR, NAMED, TABS] = ["navigation-bar-line", "navigation-bar-back-named", "tab-bar"];

/// A part tree in which the parts at the paths of `styles`, such as `titles/title`, have those
/// values too. A path leaves out the parts between its names.
function restyled(part, styles) {
  const inside = Object.fromEntries(Object.entries(styles).map(([path, style]) => [path.startsWith(`${part.name}/`) ? path.slice(part.name.length + 1) : path, style]));
  const { [part.name]: own, ...rest } = inside;
  const parts = part.parts?.map((one) => restyled(one, own ? rest : inside));
  return { ...part, ...(own ? { style: { ...part.style, ...own } } : {}), ...(parts ? { parts } : {}) };
}
const withStyles = (look, styles) => ({ ...look, root: restyled(look.root, styles) });

/// The place of a line of text in a row that puts it in its middle.
const inMiddle = ({ y, height }, row) => ({ lineHeight: height, marginTop: round(2 * y + height - row) });

/// The arrow back and the name beside it, from the start of their capsule.
function named(facts) {
  const { frame } = label(facts, NAMED, "Home");
  const arrow = facts.probe(NAMED, "arrow");
  return {
    start: round(arrow.x - SIDE),
    parts: { "bar-back": { marginTop: arrow.y }, label: { lineHeight: frame.height, marginTop: frame.y, marginStart: round(frame.x - arrow.x - arrow.width) } },
  };
}

/// The room around a picture of the application in place of the arrow, beside a name.
const PICTURED = ["slot:icon", "slot:label"];
function besidePicture(facts) {
  const id = `${NAMED}-image`;
  const { x, width } = facts.probe(id, "picture");
  return { before: round(x - SIDE), after: round(label(facts, id, "Home").frame.x - x - width) };
}

const titlesAt = ({ y, height }) => ({
  row: { paddingX: SIDE },
  ...Object.fromEntries(["titles", "titles-first"].flatMap((name) => [[name, { marginTop: y }], [`${name}/title`, { lineHeight: height }]])),
});

const middle = ({ x, width }) => x + width / 2;

/// The items of the tab bar: how wide each is, and how much of it lies over the one before. The first
/// and the last text say how far apart they stand, on whole points.
function tabs(facts, bar) {
  const [first, last] = ["One", "Three"].map((text) => label(facts, TABS, text).frame);
  // Where the capsule of the chosen item ends, which stands out more from the dark bar.
  const { x, width: rest } = facts.case(TABS).scenes.dark.measured["selected.end"];
  const width = 2 * Math.round(x + rest - middle(first));
  const step = Math.round((middle(last) - middle(first)) / 2);
  const placed = (part) =>
    part.name === "item"
      ? { ...part, style: { ...part.style, width }, when: [{ if: ["!first"], style: { marginStart: round(step - width) } }] }
      : { ...part, ...(part.parts ? { parts: part.parts.map(placed) } : {}) };
  return { ...bar, root: placed(bar.root) };
}

export function phoneBars(facts, controls) {
  const [title, words] = ["Title", "Edit"].map((text) => label(facts, BAR, text).frame);
  const { start, parts } = named(facts);
  const back = withStyles(controls["back-button"], parts);
  const { before, after } = besidePicture(facts);
  const when = [
    ...back.root.when.map((one) => (one.if.join() === "slot:label" ? { ...one, style: { ...one.style, paddingStart: start } } : one)),
    { if: PICTURED, style: { paddingStart: before } },
  ];
  const nearer = back.root.parts.map((part) => (part.name === "label" ? { ...part, when: [...(part.when ?? []), { if: PICTURED, style: { marginStart: after } }] } : part));
  const item = label(facts, TABS, "Two").frame;
  return {
    "navigation-bar": withStyles(controls["navigation-bar"], titlesAt(title)),
    "toolbar-button": withStyles(controls["toolbar-button"], { label: inMiddle(words, controls["toolbar-button"].root.style.height) }),
    "back-button": { ...back, root: { ...back.root, when, parts: nearer } },
    "tab-bar": tabs(facts, controls["tab-bar"]),
    "tab-bar-item": withStyles(controls["tab-bar-item"], { label: { top: round(item.y - controls["tab-bar"].root.parts.find(({ name }) => name === "tabs").parts[0].style.padding), lineHeight: item.height } }),
  };
}

/// Gives the glass of the bars and what stands on it the colors of an iPhone. Its glass lets the
/// ground through: the white and the black page, and a bar in the blue of the host. The pictures of
/// the Mac have one ground only, and all that has the color of its bar there is the same glass.
export function phoneGlass(facts) {
  const { barFill: ofMac, ...others } = facts.tokens;
  delete facts.tokens.barFill;
  film(facts, "barFill", [
    { id: BAR, name: "glass", under: ["#ffffff", "#000000"] },
    { id: "navigation-bar-color", name: "glass", under: ["#3366ff", "#3366ff"] },
  ]);
  const same = Object.keys(others).filter((token) => others[token].light === ofMac.light && others[token].dark === ofMac.dark);
  for (const token of same) facts.tokens[token] = { ...facts.tokens.barFill };
  for (const [token, name] of Object.entries({ tabSelected: "selected", tabChosen: "chosen", tabItem: "item" })) Object.assign(facts.tokens[token], pair(facts, TABS, name));
}
