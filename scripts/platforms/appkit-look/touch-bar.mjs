// The items of a Touch Bar that no other control draws: the stepper, the suggestions, the slider
// with what stands beside it, and the buttons that open the colors. AppKit gives each of them as
// a view, which the host drew in a window.
import { sideChevron } from "../shapes.mjs";
import { hues, MIDDLE, percent, wheel } from "./colors.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";
import { FONT } from "./scrubbers.mjs";
import { text } from "./shared.mjs";

const id = (variant) => `touch-bar-item.${variant}`;
const [STEPPER, SUGGESTIONS, CLOSED, COLOR] = ["stepper", "suggestions", "suggestions-collapsed", "color"].map(id);
const COLORS = "variant:color|color-stroke|color-text";
const HEIGHT = 30;
const CORNER = 6;
/// Where AppKit draws the wheel of colors, and how thick its ring is.
const WHEEL = { left: 12.25, top: 5, side: 14, ring: 1.25 };
/// How much of the pale middle of the wheel is left on the way out, in percents of its radius.
const PALE = [[1, 0], [0.55, 14], [0.24, 28], [0.08, 43], [0.03, 57], [0, 75]];
/// The part of that middle at a distance from it, in points.
function paleAt(distance) {
  const at = (100 * distance) / (WHEEL.side / 2);
  const next = PALE.findIndex(([, stop]) => stop > at);
  if (next < 0) return 0;
  const [[part, from], [after, to]] = [PALE[next - 1], PALE[next]];
  return part + ((after - part) * (at - from)) / (to - from);
}
const FILL = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };

/// The bar is as high as its items may be; what is around them, it does not show here.
export function touchBar() {
  return {
    source: "touchBar",
    open: [{ what: "The bar itself: AppKit shows it only on a Mac that has one, where the buttons have a look of their own. The items are drawn as in a window, and the space between them is not measured" }],
    root: { name: "bar", style: { alignItems: "center", gap: 8, height: HEIGHT }, slot: "content" },
  };
}

const colorsOf = (facts, of) => (token, probe, scheme) => facts.color(token, of, probe, scheme);

/// The number between two arrows. Only the arrow after the largest number turns pale.
function stepper(facts) {
  const color = colorsOf(facts, STEPPER);
  const { width } = facts.frame(STEPPER);
  const lines = ["line", "endLine"].map((name) => facts.probe(STEPPER, name).x);
  const arrow = (side, probe, when = []) => {
    const mark = facts.probe(STEPPER, probe);
    const glyph = `touch-${side}`;
    return { name: `${side}-arrow`, source: "measured", glyph, style: { ...placed(facts, glyph, mark, sideChevron(mark, side, "drawn")), color: color("touchMark", "arrow", "color") }, when };
  };
  const last = [{ if: ["!less:value=maximum"], style: { color: facts.color("touchMarkOff", `${STEPPER}-last`, "endArrow", "color") } }];
  return {
    name: "stepper",
    source: "measured",
    only: ["variant:stepper"],
    style: { position: "relative", alignItems: "center", width, height: HEIGHT, borderRadius: CORNER, background: color("touchFill", "fill", "color") },
    parts: [
      ...lines.map((left) => ({ name: "line", source: "measured", style: { position: "absolute", left, top: 0, bottom: 0, width: 1, background: color("touchLine", "line", "color") } })),
      arrow("left", "arrow"),
      arrow("right", "endArrow", last),
      { name: "number", source: "measured", style: { ...FILL, left: lines[0] + 1, right: width - lines[1], alignItems: "center", justifyContent: "center", color: "$onAccent", fontFamily: FONT, fontSize: 15 }, parts: [text("value", "content")] },
    ],
  };
}

/// The marks on the suggestions: white, which lets 15% of what is behind it through in the dark.
/// That gives the colors of both of their dark pictures.
function markColor(facts) {
  facts.add("suggestionMark", { light: "#ffffff", dark: "#ffffffd9", source: "measured" });
  return "$suggestionMark";
}

/// The words the text could go on with, in fields of the same width, after the mark that
/// closes the list.
function suggestions(facts) {
  const color = colorsOf(facts, SUGGESTIONS);
  const [line, mark] = ["line", "arrow"].map((name) => facts.probe(SUGGESTIONS, name));
  const glyph = "touch-close";
  // A word stands a point over the middle of its field, and as far before it as its ink says.
  const [next, ink] = ["secondLine", "wordInk"].map((name) => facts.probe(SUGGESTIONS, name));
  const before = round(line.x + line.width + next.x - 2 * (ink.x + ink.width / 2));
  return {
    name: "suggestions",
    source: "measured",
    only: ["variant:suggestions", "!has:collapsed"],
    style: { position: "relative", alignItems: "stretch", width: facts.frame(SUGGESTIONS).width, height: HEIGHT, borderRadius: CORNER, paddingStart: line.x, background: color("suggestionFill", "fill") },
    parts: [
      { name: "close", source: "measured", glyph, style: { ...placed(facts, glyph, mark, sideChevron(mark, "right", "drawn")), color: markColor(facts) } },
      {
        name: "suggestion",
        source: "measured",
        repeat: "slot:content",
        style: { alignItems: "stretch", grow: 1, shrink: 1, width: 0 },
        parts: [
          { name: "line", source: "measured", style: { width: line.width, shrink: 0, background: color("suggestionLine", "line", "color") } },
          { name: "field", source: "measured", style: { grow: 1, alignItems: "center", justifyContent: "center", paddingEnd: before, paddingBottom: 2, color: color("suggestionText", "wordInk", "color"), fontSize: 15 }, parts: [text("word", "item")] },
        ],
      },
    ],
  };
}

/// The box around a keyboard, drawn along the middle of its line.
const LINE = 1.5;
function outline({ width, height }) {
  const [edge, corner] = [LINE / 2, 1.5];
  const [across, down] = [width - LINE - 2 * corner, height - LINE - 2 * corner];
  const turn = (x, y) => `a${corner} ${corner} 0 0 1 ${x} ${y}`;
  return `M${edge + corner} ${edge}h${across}${turn(corner, corner)}v${down}${turn(-corner, corner)}h${-across}${turn(-corner, -corner)}v${-down}${turn(corner, -corner)}Z`;
}

/// The keys in it: two rows of keys, and a wide key between two small ones.
function keyboard({ width }) {
  const [side, step] = [1.5, 2.5];
  const key = (x, y, long = side) => `M${round(x)} ${y}h${long}v${side}h${-long}Z`;
  const count = Math.floor((width - 4) / step);
  const at = (index) => round((width - (count * step - 1)) / 2 + index * step);
  const row = (y) => Array.from({ length: count }, (_, index) => key(at(index), y)).join("");
  return `${row(3)}${row(5.5)}${key(at(0), 8)}${key(at(1), 8, round((count - 2) * step - 1))}${key(at(count - 1), 8)}`;
}

/// The button that a closed list leaves. In a light window its white marks lie on white.
function closed(facts) {
  const color = markColor(facts);
  const [arrow, box] = ["chevron", "keyboard"].map((name) => facts.probe(CLOSED, name, "dark"));
  const drawn = (name, d, stroke) => placed(facts, name, box, { d, source: "drawn", ...(stroke && { stroke }) });
  return {
    name: "closed",
    source: "measured",
    only: ["variant:suggestions", "has:collapsed"],
    style: { position: "relative", width: facts.frame(CLOSED).width, height: HEIGHT, borderRadius: CORNER, background: facts.color("closedFill", CLOSED, "fill") },
    parts: [
      { name: "open", source: "measured", glyph: "touch-open", style: { ...placed(facts, "touch-open", arrow, sideChevron(arrow, "left", "drawn")), color } },
      { name: "keyboard", source: "measured", glyph: "touch-keyboard", style: { ...drawn("touch-keyboard", outline(box), LINE), color } },
      { name: "keys", source: "measured", glyph: "touch-keys", style: { ...drawn("touch-keys", keyboard(box)), color } },
    ],
  };
}

/// What stands at an end of a slider: a picture in the middle of its room, which looks the
/// same when nobody may press it.
function accessory() {
  return { name: "accessory", source: "measured", only: ["variant:accessory"], style: { alignItems: "center", justifyContent: "center", width: 36 }, slot: "icon" };
}

/// A slider with its label or an accessory at each end.
function slider() {
  const end = (slot) => ({ name: slot, style: { alignItems: "center", shrink: 0 }, slot });
  return {
    name: "slider",
    source: "measured",
    only: ["variant:slider"],
    style: { alignItems: "center", width: "fill" },
    when: [{ if: ["slot:label"], style: { paddingStart: 8, paddingEnd: 6, gap: 10 } }],
    parts: [
      { ...text("label", "label"), style: { whiteSpace: "nowrap", shrink: 0, color: "$secondaryLabel" } },
      end("leading"),
      { name: "track", style: { grow: 1, shrink: 1, width: 0 }, use: { kind: "slider", shared: ["value", "minimum", "maximum"], inherit: ["disabled", "inactive"] } },
      end("trailing"),
    ],
  };
}

/// The button that opens the colors: a wheel of them, a ring for the color of a line, and a
/// letter for that of a text.
function colors(facts) {
  const around = hues(facts, "touchHue", COLOR);
  const pale = facts.color("touchHueMiddle", COLOR, "middle");
  const conic = wheel(around);
  const glow = { paint: { kind: "radialGradient", shape: "circle", extent: "closestSide", center: MIDDLE, stops: PALE.map(([part, at]) => ({ color: part === 1 ? pale : `${pale}/${part}`, start: percent(at) })) } };
  const { left, top, side, ring } = WHEEL;
  const fill = facts.color("touchButton", COLOR, "fill");
  const idle = facts.color("touchButtonDisabled", `${COLOR}-disabled`, "fill");
  const fades = [{ if: ["disabled"], style: { opacity: 0.5 } }];
  const circle = { position: "absolute", pixelSnapping: "half-down", left, top, width: side, height: side, borderRadius: side / 2 };
  return {
    name: "colors",
    source: "measured",
    only: [COLORS],
    style: { position: "relative", width: facts.frame(COLOR).width, height: facts.frame(COLOR).height, borderRadius: CORNER, background: fill },
    when: [
      { if: ["variant:color-text"], style: { width: facts.frame(id("color-text")).width } },
      { if: ["disabled"], style: { background: idle } },
    ],
    parts: [
      { name: "wheel", source: "measured", only: ["variant:color"], style: { ...circle, fillLayers: { kind: "fillLayers", layers: [conic, glow] } } },
      // Half of the button over the whole wheel: two layers of paint that each fade are not the same.
      { name: "faded", source: "measured", only: ["variant:color", "disabled"], style: { position: "absolute", left: left - 1, top: top - 1, width: side + 2, height: side + 2, background: `${idle}/0.5` } },
      { name: "ring", source: "measured", only: ["variant:color-stroke"], when: fades, style: { ...circle, fillLayers: { kind: "fillLayers", layers: [conic] } } },
      { name: "inside", source: "measured", only: ["variant:color-stroke"], style: { position: "absolute", left: left + ring, top: top + ring, width: side - 2 * ring, height: side - 2 * ring, borderRadius: side / 2 - ring, background: fill } },
      ...letter(facts, around, pale).map((part) => ({ ...part, when: fades })),
    ],
  };
}

/// The strokes of a letter A in short pieces, each in the color that the wheel has in its
/// direction from the middle of the letter, and over it the part of the pale middle there.
function letter(facts, around, pale) {
  const [left, top, width, height] = [13, 6, 9, 12];
  const [middle, pieces] = [{ x: 5, y: 5.9 }, 8];
  const strokes = [
    [0.9, 11, 4.5, 0.9],
    [4.5, 0.9, 8.1, 11],
    [2, 7.7, 7, 7.7],
  ];
  const [byHue, byPale] = [new Map(), new Map()];
  const add = (map, key, d) => map.set(key, (map.get(key) ?? "") + d);
  for (const [x, y, endX, endY] of strokes) {
    const at = (share) => [round(x + (endX - x) * share), round(y + (endY - y) * share)];
    for (let piece = 0; piece < pieces; piece += 1) {
      const [atX, atY] = at((piece + 0.5) / pieces);
      const turn = Math.atan2(atX - middle.x, middle.y - atY) / (2 * Math.PI);
      const step = Math.round((turn + 1) * 12) % 12;
      const d = `M${at(piece / pieces).join(" ")}L${at((piece + 1) / pieces).join(" ")}`;
      add(byHue, step, d);
      const part = Math.round(10 * paleAt(Math.hypot(atX - middle.x, atY - middle.y))) / 10;
      if (part) add(byPale, part, d);
    }
  }
  const colored = [
    ...[...byHue].map(([step, d]) => ({ name: step, d, color: around[step] })),
    ...[...byPale].map(([part, d]) => ({ name: `pale-${10 * part}`, d, color: `${pale}/${part}` })),
  ];
  return colored.map(({ name, d, color }) => {
    const glyph = `touch-letter-${name}`;
    facts.glyph(glyph, { viewBox: `0 0 ${width} ${height}`, d, source: "drawn", stroke: 1.25 });
    return { name: "letter", source: "measured", only: ["variant:color-text"], glyph, style: { position: "absolute", left, top, width, height, color } };
  });
}

export function touchBarItem(facts) {
  return {
    source: "touchBar",
    defaults: { minimum: 0, maximum: 1, value: 0 },
    open: [
      { if: ["variant:stepper"], ...DRAWN("Each arrow") },
      { if: ["variant:suggestions"], ...DRAWN("The arrow and the keyboard") },
      { if: ["variant:color-text"], what: "The letter runs through the colors of the wheel; it is drawn in short pieces of one color each" },
    ],
    root: { name: "item", source: "measured", style: { alignItems: "center" }, when: [{ if: ["variant:slider"], style: { width: "fill" } }], parts: [stepper(facts), suggestions(facts), closed(facts), slider(), accessory(), colors(facts)] },
  };
}
