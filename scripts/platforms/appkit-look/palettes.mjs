// The palette of a menu: a row of items beside each other, as discs of a color or as pictures.
import { check } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";

const RING = 1;
const PICTURE = ["slot:icon"];
const centered = (size) => ({ position: "absolute", width: size, height: size, left: "50%", top: "50%", marginStart: -size / 2, marginTop: -size / 2 });

/// What stands in the items of a palette. AppKit lists each of them twice, as a view and as what it
/// draws, and a chosen one half a point aside.
const items = (facts, id) => facts.case(id).parts.images.map((image) => image.frame).filter((_, at) => at % 2 === 0);

/// The box of an item, which is as wide as the others and fills with the ground of a chosen picture.
const box = (facts, id) => facts.case(id).parts.corners.find(({ radius, width }) => width > 0 && radius < 10);

/// The room between two items: the pitch of a menu that is wider than its palette less one box.
function gap(facts) {
  const [first, second] = items(facts, "menu-palette-wide");
  return Math.round(second.x - first.x - box(facts, "menu-palette-wide").width);
}

/// Where the first box begins.
const start = (facts) => {
  const [first] = items(facts, "menu-palette-two");
  return first.x + first.width / 2 - box(facts, "menu-palette-two").width / 2;
};

/// Around the items of a menu that is as wide as its palette there is less room at the end than in a
/// wider one, and the menu asks for less than its items would fill, so each of them gives a little.
function room(facts) {
  const [few, many] = ["menu-palette", "menu-palette-many"].map((id) => ({ count: items(facts, id).length, width: facts.frame(id).width }));
  const pitch = (many.width - few.width) / (many.count - few.count);
  const between = gap(facts);
  const [{ width }, own] = [facts.frame("menu-palette-many"), box(facts, "menu-palette-many").width];
  const from = start(facts);
  const tight = round(width - from - many.count * own - (many.count - 1) * between);
  const asked = round(width - from - many.count * pitch + between);
  return { from, between, item: pitch - between, asked, given: tight - asked, more: from - tight };
}

/// The height of the row above and below the boxes of its items.
const rowRoom = (facts, id) => (facts.frame(id).height - facts.frame("menu").height - box(facts, id).height) / 2;

export function menuPalette(facts) {
  const { from, between, asked, given, more } = room(facts);
  return {
    source: "menuPalette",
    root: {
      name: "row",
      source: "measured",
      style: { width: "fill", paddingStart: from, paddingEnd: asked, paddingY: rowRoom(facts, "menu-palette") },
      parts: [
        { name: "items", style: { grow: 1, shrink: 1, minWidth: 0, gap: between }, slot: "content" },
        // A share of the width asks for nothing while the menu looks for its own width.
        { name: "end", source: "measured", style: { width: "100%", maxWidth: given, shrink: 0 } },
        { name: "wide-end", source: "measured", style: { grow: 1000, width: 0, maxWidth: more } },
      ],
    },
  };
}

export function menuSwatch(facts) {
  const disc = items(facts, "menu-palette")[0].width + RING;
  const { item } = room(facts);
  const [colors, pictures] = [box(facts, "menu-palette"), box(facts, "menu-palette-pictures")];
  const [picture] = items(facts, "menu-palette-pictures");
  const mark = facts.probe("menu-palette-chosen", "mark");
  const chosen = items(facts, "menu-palette-chosen")[1];
  const drawn = placed(facts, "palette-check", mark, check(mark, "drawn"), { x: chosen.x - RING / 2, y: chosen.y - RING / 2 });
  return {
    source: "menuPalette",
    open: [{ if: ["checked", `!${PICTURE}`], ...DRAWN("The check mark") }],
    root: {
      name: "item",
      source: "measured",
      style: { position: "relative", grow: 1, shrink: 1, minWidth: 0, width: item, height: colors.height, alignItems: "center", justifyContent: "center", borderRadius: colors.radius },
      when: [
        { if: PICTURE, style: { width: picture.width + 8, height: pictures.height } },
        { if: [...PICTURE, "checked"], style: { background: facts.color("paletteChosen", "menu-palette-pictures", "ground") } },
      ],
      parts: [
        {
          name: "disc",
          source: "measured",
          only: [`!${PICTURE}`],
          style: { ...centered(disc), borderRadius: disc / 2, background: { author: "accentColor", else: "$label" }, pixelSnapping: "none" },
          parts: [
            { name: "inside", source: "measured", style: { position: "absolute", inset: RING, borderRadius: disc / 2 - RING, background: "#ffffff33" } },
            { name: "check", source: "measured", only: ["checked"], glyph: "palette-check", style: { ...drawn, color: "#ffffff" } },
          ],
        },
        { name: "icon", source: "measured", only: PICTURE, style: { width: picture.width, height: picture.height, shrink: 0, alignItems: "center", justifyContent: "center" }, when: [{ if: ["disabled"], style: { opacity: 0.4 } }], fills: [picture.width, picture.height], slot: "icon" },
      ],
    },
  };
}
