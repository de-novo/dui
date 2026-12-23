// The sheet of text formats (UITextFormattingViewController). It stands 8 points inside a screen
// of 402 points, and iOS draws it smaller by that share.
import { MIDDLE, percent } from "../appkit-look/colors.mjs";
import { TURNS } from "../ios-panels-places.mjs";
import { round } from "../look-facts.mjs";
import { cross } from "../shapes.mjs";
import { COMPONENTS, GAP, HEAD, HIGH, ID, SIDE, SHRUNK, SPACING, small } from "./format-cells.mjs";
import { pair, placed } from "./shared.mjs";

const UNITS = { mini: 1, small: 2, regular: 3, large: 4, "extra-large": 5 };
const HOLDER = { shrink: 1, flexBasis: 0, minWidth: 0, height: HIGH };
/// The rows of a sheet that an application does not put together itself.
const OWN = [[["font-attributes", "extra-large"], ["text-color", "mini"]], [["font-picker", "regular"], ["font-point-size", "small"], ["highlight", "mini"]], [["text-alignment", "regular"], ["list-styles", "regular"]]];
const FULL = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };

/// The corners of a sheet that floats over the bottom of the screen, below as round as the screen.
/// iOS bends them slowly; superellipses of these sizes stay within half a point of the pictures.
const TOP = 48.5;
const BOTTOM = 68.5;
const sheetCorners = {
  borderTopLeftRadius: TOP, borderTopRightRadius: TOP, borderBottomLeftRadius: BOTTOM, borderBottomRightRadius: BOTTOM,
  ...Object.fromEntries(["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((at) => [`corner${at}Shape`, 1.52])),
};
/// The light inside the edge of a sheet of glass, which fades out within a point.
const rim = (facts, token, id) => [0, 1, 2].map((at) => `inset 0px 0px 0px ${round((at + 1) / 3)}px ${facts.color(`${token}${at}`, id, `rim.${at}`)}`).join(", ");
const END = round(HIGH / 2);
/// The buttons with the round ends of their capsule.
const rounded = (cells) => cells.map((one, at) => ({
  ...one,
  style: { ...one.style, ...(at === 0 ? { borderTopLeftRadius: END, borderBottomLeftRadius: END } : {}), ...(at === cells.length - 1 ? { borderTopRightRadius: END, borderBottomRightRadius: END } : {}) },
}));

/// The buttons of a component on their capsule.
const capsule = (facts, key, isWide) => ({
  name: "group",
  style: { grow: 1, shrink: 1, minWidth: 0, height: "fill", marginX: round(GAP / 2), gap: round(SHRUNK) },
  parts: rounded(COMPONENTS[key](facts, { isWide })),
});

const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
/// The veil that turns the ring of colors into the paler one inside it: over a color c it shows
/// c (1 - a) + v a, which is a straight line through the colors of the two rings.
function veil(facts, scheme) {
  const seen = (name) => Array.from({ length: TURNS }, (_, at) => channels(facts.probe(ID, `${name}.${at}`, scheme))).flat();
  const [under, over] = [seen("hue"), seen("pale")];
  const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
  const [x, y] = [mean(under), mean(over)];
  const slope = mean(under.map((value, at) => (value - x) * (over[at] - y))) / mean(under.map((value) => (value - x) ** 2));
  const color = Math.min(Math.max((y - slope * x) / (1 - slope), 0), 255);
  const byte = (value) => Math.round(value).toString(16).padStart(2, "0");
  return `#${byte(color).repeat(3)}${byte((1 - slope) * 255)}`;
}
function pale(facts) {
  facts.add("formatPale", { light: veil(facts, "light"), dark: veil(facts, "dark"), source: "measured" });
  return "$formatPale";
}

/// The ring of colors around the color of the text. The pictures give the ring at each of its
/// places, and how much of it shows through the paler ring inside.
function well(facts) {
  const stops = Array.from({ length: TURNS + 1 }, (_, at) => {
    const token = `formatHue${at % TURNS}`;
    facts.add(token, { ...pair(facts, ID, `hue.${at % TURNS}`), source: "measured" });
    return { color: `$${token}`, start: percent(round((at * 100) / TURNS)) };
  });
  const circle = (side) => ({ position: "absolute", left: round((40.33 - side) / 2), top: round((40.33 - side) / 2), width: side, height: side, borderRadius: round(side / 2) });
  return {
    name: "well",
    style: { position: "relative", width: 40.33, height: 40.33, shrink: 0 },
    parts: [
      { name: "hues", style: { ...FULL, borderRadius: 20.17, fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "conicGradient", fromAngle: 0, center: MIDDLE, stops } }] } } },
      { name: "pale", style: { ...circle(31.69), background: pale(facts) } },
      { name: "color", style: { ...circle(25.93), background: { author: "accentColor", else: "$formatInk" } } },
    ],
  };
}

const component = (facts, key, isWide) => (key === "text-color"
  ? { name: "color", style: { width: "fill", height: "fill", alignItems: "center", justifyContent: "center" }, parts: [well(facts)] }
  : capsule(facts, key, isWide));

/// One component that an application puts into a row.
export function formatItem(facts) {
  return {
    source: "formats",
    open: [
      { what: "The size that iOS picks for a component of automatic size", if: ["!size:mini|small|regular|large|extra-large"] },
      { what: "Which buttons a component shows in a size that the pictures do not hold", if: ["size:mini|regular|large", "variant:font-attributes"] },
    ],
    root: {
      name: "place",
      source: "measured",
      style: { ...HOLDER, grow: 3 },
      when: Object.entries(UNITS).map(([size, grow]) => ({ if: [`size:${size}`], style: { grow } })),
      parts: ["text-color", ...Object.keys(COMPONENTS)].flatMap((key) => {
        const only = [`variant:${key}`];
        if (key !== "font-attributes") return [{ ...component(facts, key), only }];
        const wide = "size:large|extra-large";
        return [{ ...component(facts, key, true), only: [...only, wide] }, { ...component(facts, key, false), only: [...only, `!${wide}`] }];
      }),
    },
  };
}

/// A row of components.
export const formatRow = () => ({
  source: "formats",
  root: { name: "row", source: "measured", style: { width: "fill", height: round(HIGH), shrink: 0, marginBottom: round(GAP) }, slot: "content" },
});

/// A style of the text that an application offers: a word on a capsule, blue when it is chosen.
export const formatStyle = () => ({
  source: "formats",
  defaults: { "font-size": 17, "font-weight": 400 },
  root: {
    name: "style",
    source: "measured",
    style: { position: "relative", left: round(GAP / 2), height: round(HIGH), paddingX: small(17), borderRadius: END, alignItems: "center", shrink: 0, fontSize: { times: "font-size", dp: SHRUNK }, fontWeight: { times: "font-weight" }, letterSpacing: SPACING, whiteSpace: "nowrap" },
    when: [{ if: ["selected"], style: { background: "$tint", color: "#ffffff" } }],
    slot: "label",
  },
});

function header(facts) {
  const { lower } = facts.case(ID);
  const box = { x: 328.39, y: 13.63 };
  const side = 42.25;
  return {
    name: "header",
    style: { position: "relative", height: HEAD, shrink: 0 },
    parts: [
      { name: "title", text: "Format", style: { position: "absolute", left: round(SIDE), top: round(22.59 - lower), fontSize: small(21), letterSpacing: SPACING, lineHeight: small(25.33), fontWeight: 600, whiteSpace: "nowrap", color: "$formatInk" } },
      {
        name: "close",
        style: { position: "absolute", left: box.x, top: round(box.y - lower), width: side, height: side, borderRadius: round(side / 2), background: facts.color("formatClose", ID, "close"), color: facts.color("formatCross", ID, "cross", "color") },
        parts: [placed(facts, "format-cross", facts.probe(ID, "cross"), cross(facts.probe(ID, "cross"), "drawn"), box)],
      },
    ],
  };
}

export function formatPanel(facts) {
  facts.color("formatInk", ID, "words.title", "color");
  facts.color("formatGroup", ID, "group");
  facts.color("formatSecond", ID, "discLines", "color");
  facts.color("formatSecondChosen", `${ID}-marked`, "discLines", "color");
  facts.color("formatArrow", ID, "open", "color");
  const row = (components) => ({ name: "row", only: ["!slot:content"], style: { height: round(HIGH), marginBottom: round(GAP) }, parts: components.map(([key, size]) => ({ name: "place", style: { ...HOLDER, grow: UNITS[size] }, parts: [component(facts, key, size === "extra-large")] })) });
  return {
    source: "formats",
    hands: ["bold", "italic", "underline", "strikethrough", "alignment", "list"].map((name) => `number:${name}`),
    open: [{ what: "The glass material: its blur and its shadow; one measured fill is drawn, with the light along its edge" }],
    root: {
      name: "sheet",
      source: "measured",
      style: {
        width: "fill", direction: "column", ...sheetCorners, color: "$formatInk", paddingBottom: round(48 - GAP),
        background: facts.color("formatSheet", ID, "sheet"), boxShadow: rim(facts, "formatRim", ID),
      },
      parts: [header(facts), { name: "rows", style: { direction: "column", paddingX: round(SIDE - GAP / 2) }, parts: [...OWN.map(row), { name: "given", only: ["slot:content"], style: { direction: "column" }, slot: "content" }] }],
    },
  };
}
