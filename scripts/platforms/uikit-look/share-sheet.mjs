// The sheet that shares things (UIActivityViewController): what is shared, the applications that
// take it, and what iOS itself does with it. A text and a link have different marks and actions.
import { MIDDLE, layers, percent } from "../appkit-look/colors.mjs";
import { DRAWN } from "../appkit-look/marks.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { compass, cursor, folder, glasses, letterA, pages } from "./share-marks.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, rim, SHEET, sheetCorners, words } from "./sheets.mjs";

const ID = "share-sheet";
const LINK = "share-sheet-link";
const IS_LINK = "variant:link";
/// The first of the columns of applications and of actions, and how far they are apart.
const COLUMN = { x: 24.33, width: 70, gap: 18.33 };
const [CARD, PLATE] = [64, 68];

const line = (facts, top) => ({ name: "line", source: "measured", style: { position: "absolute", left: COLUMN.x, right: COLUMN.x, top, height: 1, background: facts.color("shareLine", ID, "line") } });
const sign = (facts, id, name, draw, from) => {
  // The dark pictures show the marks on an even ground.
  const mark = facts.probe(id, name, "dark");
  return placed(facts, `share-${name}`, mark, draw(mark), from);
};

/// The picture of what is shared: the application's own, or a mark for its kind.
function card(facts) {
  const from = { x: COLUMN.x, y: COLUMN.x };
  return {
    name: "card",
    style: { position: "absolute", left: from.x, top: from.y, width: CARD, height: CARD, ...bent(15.4), background: "#ffffff", color: facts.color("shareMark", ID, "typed", "color"), overflow: "hidden" },
    parts: [
      { name: "picture", only: ["slot:image"], style: { width: "fill", height: "fill", alignItems: "center", justifyContent: "center" }, slot: "image" },
      { name: "text", only: ["!slot:image", `!${IS_LINK}`], parts: [sign(facts, ID, "typed", letterA, from), { ...placed(facts, "share-cursor", facts.probe(ID, "typed"), cursor(facts.probe(ID, "typed")), from) }] },
      { name: "link", only: ["!slot:image", IS_LINK], parts: [sign(facts, LINK, "compass", compass, from)] },
    ],
  };
}

function shared(facts) {
  const row = (style) => words({ fontSize: 15, lineHeight: 20, ...style });
  return {
    name: "shared",
    source: "measured",
    parts: [
      card(facts),
      {
        name: "words",
        style: { position: "absolute", left: 103.33, right: COLUMN.x, top: COLUMN.x + 0.33, height: CARD, direction: "column", justifyContent: "center" },
        when: [{ if: ["slot:title"], style: { paddingBottom: 2 } }],
        parts: [
          { name: "title", only: ["slot:title"], style: row({ fontWeight: 600, color: "$shareInk" }), slot: "title" },
          { name: "label", only: ["slot:label"], style: row({ color: facts.color("shareSecond", ID, "words.label", "color") }), slot: "label" },
        ],
      },
    ],
  };
}

/// A picture over its name in one of the columns.
const column = (at, name, top, picture, text, gap, more = {}) => ({
  name,
  source: "measured",
  style: { position: "absolute", left: round(COLUMN.x + at * (COLUMN.width + COLUMN.gap)), top, width: COLUMN.width, direction: "column", alignItems: "center" },
  parts: [picture, { name: "name", text, style: { fontSize: 12, lineHeight: 16, letterSpacing: 0.12, textAlign: "center", color: "$shareInk", marginTop: gap, width: 74, shrink: 0 } }],
  ...more,
});

function applications(facts) {
  const top = 120.33;
  const plate = (parts) => ({ name: "plate", style: { position: "relative", width: PLATE, height: PLATE, shrink: 0, ...bent(14.8), background: "#ffffff", boxShadow: "0px 0px 16px 0px #00000010" }, parts });
  const { width, height } = facts.probe(ID, "more");
  const from = { x: COLUMN.x + COLUMN.width + COLUMN.gap + 1, y: top };
  const mark = facts.probe(ID, "more");
  const dots = Array.from({ length: 3 }, (_, at) => ({ name: "dot", style: { position: "absolute", left: round(mark.x - from.x + (at * (width - height)) / 2), top: round(mark.y - from.y), width: height, height, borderRadius: height / 2, background: facts.probe(ID, "more").color } }));
  return [column(0, "application", top, plate([]), "Reminders", 7.3), column(1, "more", top, plate(dots), "More", 7.3)];
}

function actions(facts) {
  const top = 244.33;
  const glow = { kind: "radialGradient", shape: "circle", extent: "closestSide", center: MIDDLE, stops: [{ color: facts.color("shareDiscMiddle", ID, "discMiddle"), start: percent(30) }, { color: facts.color("shareDisc", ID, "disc"), start: percent(100) }] };
  const disc = (at, parts) => ({ name: "disc", style: { position: "relative", width: COLUMN.width, height: COLUMN.width, shrink: 0, borderRadius: COLUMN.width / 2, fillLayers: layers(glow), color: "$shareInk" }, parts: parts({ x: COLUMN.x + at * (COLUMN.width + COLUMN.gap), y: top }) });
  return [
    column(0, "copy", top, disc(0, (from) => [sign(facts, ID, "pages", pages, from)]), "Copy", 5.3),
    column(1, "save", top, disc(1, (from) => [sign(facts, ID, "folder", folder, from)]), "Save to Files", 5.3, { only: [`!${IS_LINK}`] }),
    column(1, "read", top, disc(1, (from) => [sign(facts, LINK, "glasses", glasses, from)]), "Add to Reading List", 5.3, { only: [IS_LINK] }),
  ];
}

export function shareSheet(facts) {
  apart(facts, "shareInk", ID, "words.copy", "color");
  return {
    source: "shareSheet",
    open: [
      { what: "The pictures of applications are their own artwork; which of them stand in the row depends on the device" },
      { if: [IS_LINK, "!slot:title"], what: "The title and the picture that iOS loads from the page of a link" },
      { if: ["slot:activities"], what: "Where iOS places the actions of the application among its own" },
      { what: "The glass material: its blur and its shadow; one measured fill is drawn, with the light along its edge" },
      DRAWN("Every mark"),
    ],
    root: {
      name: "sheet",
      source: "measured",
      style: { position: "relative", width: "fill", height: 366.66, ...sheetCorners(SHEET.above, SHEET.below), background: facts.color("shareSheet", ID, "sheet"), boxShadow: rim(facts, "shareRim", ID) },
      parts: [shared(facts), line(facts, 104.33), ...applications(facts), line(facts, 227.33), ...actions(facts)],
    },
  };
}
