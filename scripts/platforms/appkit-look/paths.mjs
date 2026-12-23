// A path control: the way to a file as pictures and titles, or its last step with arrows.
import { chevron } from "../shapes.mjs";
import { round, sized, sizeName } from "./facts.mjs";
import { DRAWN, only } from "./marks.mjs";
import { plain, text } from "./shared.mjs";

const POP_UP = "variant:pop-up";
const MEASURED = ["mini", "small", "regular"];
const id = (size, variant = "", part = "") => [`path-control${variant && `.${variant}`}`, part, size].filter(Boolean).join("-");
/// The host measured the two larger sizes only in the standard style, where they are the regular one.
const measured = (size) => (MEASURED.includes(size) ? size : "regular");
const heights = (facts, name) => sized((size) => ({ height: facts.frame(id(measured(size), ...name)).height }));

/// The whole points around a mark: a drawing of this box is never scaled to whole pixels.
function room({ x, y, width, height }) {
  const [left, top] = [Math.floor(x), Math.floor(y)];
  return { x: left, y: top, width: Math.ceil(x + width) - left, height: Math.ceil(y + height) - top };
}

/// The arrows at the end of the pop-up style, in the sizes the host measured.
function arrows(facts, color) {
  return MEASURED.flatMap((size) =>
    ["up", "down"].map((direction) => {
      const arrow = facts.probe(id(size, "pop-up"), `${direction}Arrow`);
      const mark = room(arrow.reach);
      const glyph = `path-${direction}-${sizeName(size)}`;
      facts.glyph(glyph, {
        ...chevron({ ...arrow, ...arrow.reach }, direction, "drawn"),
        viewBox: [mark.x - arrow.reach.x, mark.y - arrow.reach.y, mark.width, mark.height].map(round).join(" "),
      });
      return {
        name: `${direction}-arrow`,
        source: "measured",
        only: [POP_UP, only(size)],
        glyph,
        style: { position: "absolute", right: round(facts.frame(id(size, "pop-up")).width - mark.x - mark.width), top: mark.y, width: mark.width, height: mark.height, color },
      };
    }),
  );
}

export function pathControl(facts) {
  const color = (token, name, probe) => facts.color(token, id("regular", ...name), probe, "color");
  const standard = heights(facts, []);
  const popUp = heights(facts, ["pop-up"]);
  const empty = heights(facts, ["", "empty"]);
  const inVariant = (condition, { regular, entries }) => [
    { if: [condition], style: regular },
    ...entries.map((entry) => ({ ...entry, if: [condition, ...entry.if] })),
  ];
  const mark = facts.probe(id("regular"), "chevron");
  facts.glyph("path-step", chevron(mark, "right", "drawn"));
  // The mark stands at the end of the room of its step, half a point below the middle.
  return {
    source: "path",
    hands: ["size", "variant"],
    plain: plain([...standard.entries]),
    open: [DRAWN("The mark between two steps"), { if: ["!variant:pop-up"], what: "AppKit shortens and hides the titles when the steps do not fit the width" }],
    root: {
      name: "path",
      source: "measured",
      style: { position: "relative", width: "fill", alignItems: "center", ...standard.regular, color: color("pathStep", ["", "texts"], "ink") },
      when: [
        ...standard.entries,
        ...inVariant("slot:placeholder", empty),
        ...inVariant(POP_UP, popUp),
        { if: [POP_UP], style: { color: color("pathChosen", ["pop-up", "text"], "ink") } },
      ],
      parts: [
        {
          name: "step",
          repeat: "slot:content",
          style: { position: "relative", alignItems: "center", height: "fill" },
          when: [{ if: [POP_UP, "!last"], style: { display: "none" } }],
          parts: [
            { name: "item", slot: "item" },
            {
              name: "mark",
              source: "measured",
              only: ["!last"],
              glyph: "path-step",
              style: { position: "absolute", right: 1, top: "50%", marginTop: round(0.5 - mark.height / 2), width: mark.width, height: mark.height, color: color("pathMark", [], "chevron") },
            },
          ],
        },
        {
          name: "placeholder",
          source: "measured",
          style: { whiteSpace: "nowrap", marginStart: 8, color: color("pathPlaceholder", ["", "empty"], "ink") },
          when: fonts(facts).entries,
          slot: "placeholder",
        },
        ...arrows(facts, color("pathArrows", ["pop-up"], "arrows")),
      ],
    },
  };
}

const fonts = (facts) => sized((size) => ({ fontSize: facts.cell(id(size)).font.pointSize }));

/// One step: its picture, at the size of the control, and its title. The room of a step holds the
/// mark to the next one.
export function pathItem(facts) {
  const side = (size) => facts.probe(id(size), "picture");
  const { regular, entries } = fonts(facts);
  const picture = sized((size) => ({ square: side(size).width }));
  return {
    source: "path",
    plain: plain([...entries, ...picture.entries]),
    root: {
      name: "step",
      source: "measured",
      style: { alignItems: "center", gap: 4, paddingStart: 4, paddingEnd: 12, ...regular },
      when: [
        ...entries,
        { if: ["slot:icon"], style: { paddingStart: side("regular").x, paddingEnd: 10 } },
        { if: [POP_UP], style: { paddingStart: facts.probe(id("regular", "pop-up"), "picture").x, paddingEnd: 0 } },
      ],
      parts: [
        { name: "icon", source: "measured", style: picture.regular, when: picture.entries, slot: "icon" },
        text("label", "label"),
        text("content", "content"),
      ],
    },
  };
}
