// The sheet that chooses photos (UIImagePickerController): the ways to look at the library, what the
// application may see of it, the photos and the buttons below them.
import { DRAWN } from "../appkit-look/marks.mjs";
import { round } from "../look-facts.mjs";
import { cross, magnifier } from "../shapes.mjs";
import { apart, placed } from "./shared.mjs";
import { bent, floats, wide, words } from "./sheets.mjs";
import type { Facts, Glyph, Look, Mark, Part, Point, Style } from "./look-types.mts";

const ID = "photo-picker";
/// The card with what the application may see, and where its words begin.
const CARD = { x: 20, y: 78, height: 150, words: 62.33 };
/// The photos: three in a row, this far apart.
const GRID = { top: 240, side: 133, gap: 1.67, columns: 3, rows: 2 };
/// The round buttons at the lower edge.
const TOOL = { x: 28, y: 727, side: 48 };

/// Three lines, each shorter than the one above.
function lines({ width, height, area }: Mark): Glyph {
  const lengths = [width, 17, 12.33];
  const stroke = area / lengths.reduce((sum, length) => sum + length, 0);
  const d = lengths.map((length, at) => `M${round((width - length + stroke) / 2)} ${round(stroke / 2 + (at * (height - stroke)) / 2)}h${round(length - stroke)}`).join("");
  return { viewBox: `0 0 ${width} ${height}`, d, source: "drawn", stroke: round(stroke) };
}

/// The arrow of a place: a sharp shape towards the upper right with a notch at its lower left.
function arrow({ width, height }: Mark): Glyph {
  const at = (x: number, y: number) => `${round(x * width)} ${round(y * height)}`;
  const d = `M${at(0.84, 0.02)}Q${at(1.05, -0.05)} ${at(0.98, 0.16)}L${at(0.6, 0.95)}Q${at(0.52, 1.07)} ${at(0.47, 0.93)}L${at(0.45, 0.58)}Q${at(0.44, 0.55)} ${at(0.41, 0.55)}L${at(0.06, 0.53)}Q${at(-0.06, 0.48)} ${at(0.05, 0.4)}Z`;
  return { viewBox: `0 0 ${width} ${height}`, d, source: "drawn" };
}

const sign = (facts: Facts, name: string, draw: (mark: Mark, source: string) => Glyph, from?: Point): Part => {
  const mark = facts.probe(ID, name);
  return placed(facts, `photo-${name}`, mark, draw(mark, "drawn"), from);
};
const glass = (facts: Facts, name: string, style: Style & { height: number }, parts: Part[]): Part => ({
  name,
  source: "measured",
  style: { position: "absolute", ...bent(style.height / 2), background: facts.color("photoGlass", ID, "close"), boxShadow: floats("14"), color: "$photoMark", ...style },
  parts,
});
const text = (name: string, shown: string, style: Style): Part => ({ name, text: shown, source: "measured", style: { ...words(style), position: "absolute" } });

function ways(facts: Facts): Part {
  const way = (name: string, shown: string, style: Style): Part => ({ name, style: { height: "fill", alignItems: "center", justifyContent: "center", ...bent(20), ...style }, parts: [{ name: "name", text: shown, style: words({ fontSize: 15, lineHeight: 20, fontWeight: 500, color: "$photoInk" }) }] });
  return glass(facts, "ways", { left: 106, top: 14, width: 190, height: 48, padding: 4 }, [
    way("chosen", "Photos", { width: 87, shrink: 0, background: facts.color("photoChosen", ID, "chosen") }),
    way("way", "Collections", { grow: 1 }),
  ]);
}

/// What the application may see of the library, with its name in the text of iOS.
function access(facts: Facts): Part {
  const line = (parts: Part[], at: number): Part => ({ name: "line", style: { position: "absolute", left: CARD.words, top: round(37.33 + at * 20), height: 20, alignItems: "center", ...words({ fontSize: 15, lineHeight: 20 }), color: facts.color("photoSecond", ID, "words.told", "color") }, parts });
  const said = (shown: string): Part => ({ name: "told", text: shown });
  const from = { x: CARD.x, y: CARD.y };
  return {
    name: "access",
    source: "measured",
    style: { position: "absolute", left: CARD.x, right: CARD.x, top: CARD.y, height: CARD.height, ...bent(16), background: facts.color("photoCard", ID, "card"), overflow: "hidden" },
    parts: [
      { name: "application", style: { position: "absolute", left: 12.33, top: 10.33, width: 37.33, height: 37.33, ...bent(8.5), background: "#ffffff" } },
      text("title", "Private Access to Photos", { fontWeight: 600, left: CARD.words, top: 11.33, color: "$photoInk" }),
      line([said("Your photo library is shown here, but")], 0),
      line([
        said("“"),
        { name: "owner", only: ["slot:title"], slot: "title" },
        { name: "unknown", only: ["!slot:title"], style: { width: 48, height: 12, borderRadius: 3, background: "$photoLine" } },
        said("”\u00a0can only access the items you"),
      ], 1),
      line([said("select.")], 2),
      { ...sign(facts, "leave", cross, from), style: { ...sign(facts, "leave", cross, from).style, color: facts.color("photoLeave", ID, "leave", "color") } },
      { name: "divider", style: { position: "absolute", left: CARD.words, right: 0, top: 107.33, height: 0.33, background: "$photoLine" } },
      text("learn", "Learn More…", { left: CARD.words, top: 117.33, color: facts.color("photoLink", ID, "words.learn", "color") }),
    ],
  };
}

/// Where the photos of the person stand; what they show is on the device alone.
const photos = (): Part => ({
  name: "photos",
  source: "measured",
  style: { position: "absolute", left: 0, top: GRID.top, width: "fill", height: GRID.rows * GRID.side + (GRID.rows - 1) * GRID.gap },
  parts: Array.from({ length: GRID.rows * GRID.columns }, (_, at) => ({
    name: "photo",
    style: { position: "absolute", left: round((at % GRID.columns) * (GRID.side + GRID.gap)), top: round(Math.floor(at / GRID.columns) * (GRID.side + GRID.gap)), width: GRID.side, height: GRID.side, ...bent(2), background: "$photoCard" },
  })),
});

const tools = (facts: Facts): Part[] => [
  glass(facts, "tool", { left: TOOL.x, top: TOOL.y, width: TOOL.side, height: TOOL.side }, [sign(facts, "bars", lines, TOOL)]),
  { ...sign(facts, "arrow", arrow), source: "measured" },
  text("location", "Location Is Included", { fontSize: 15, lineHeight: 20, fontWeight: 600, left: 139, top: 740.33 }),
  glass(facts, "tool", { right: TOOL.x, top: TOOL.y, width: TOOL.side, height: TOOL.side }, [sign(facts, "magnifier", magnifier, { x: 402 - TOOL.x - TOOL.side, y: TOOL.y })]),
];

export function photoSheet(facts: Facts): Look {
  apart(facts, "photoInk", ID, "words.title", "color");
  apart(facts, "photoMark", ID, "cross", "color");
  apart(facts, "photoLine", ID, "line");
  return {
    source: "photoSheet",
    open: [
      { what: "The photos are those of the person on the device; their places are drawn" },
      { what: "The picture of the application Photos is its own artwork" },
      { if: ["!slot:title"], what: "The name of the application, which iOS writes into the text of the card" },
      { what: "The glass material: its blur and its shadow; one measured fill is drawn" },
      DRAWN("Every mark"),
    ],
    root: {
      name: "sheet",
      source: "measured",
      style: { ...wide(facts.frame(ID).height, { goesOn: true }), background: facts.color("photoSheet", ID, "sheet"), color: "$photoInk" },
      parts: [glass(facts, "close", { left: 16, top: 16, width: 44, height: 44 }, [sign(facts, "cross", cross, { x: 16, y: 16 })]), ways(facts), access(facts), photos(), ...tools(facts)],
    },
  };
}
