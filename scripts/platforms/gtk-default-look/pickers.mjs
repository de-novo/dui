// The calendar and the color chooser of GTK's own theme.
import { look, mark } from "../gtk-look/shared.mjs";
import { palette as plainPalette } from "../gtk-look/pickers.mjs";
import { EDGE, NONE, box, graded } from "./boxes.mjs";

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const centered = { alignItems: "center", justifyContent: "center" };

/// GTK shares the width between the seven columns in whole points; a column here is a seventh.
export function calendar(facts) {
  const id = "calendar";
  const [frame, head] = [facts.size(id), facts.node(id, "header")];
  const [previous, months] = [facts.node(id, "button"), facts.node(id, "stack")];
  const labels = facts.case(id).parts.nodes.filter(({ name }) => name === "label").map((node) => node.frame);
  const [, year, sunday] = labels;
  const step = (name, glyph) => ({ name, style: { ...centered, width: previous.width, height: previous.height, color: facts.ink(id, "image", "$text") }, when: [{ if: ["inactive"], style: { color: facts.ink(id, "image", "$dimText", 0, true) } }], parts: [mark("mark", glyph)] });
  const name = (slot, width) => ({ name: slot, style: { width, justifyContent: "center", whiteSpace: "nowrap" }, slot });
  const cell = { ...centered, width: { percent: 100 / 7 }, height: sunday.height };
  const around = (slot) => ({ name: slot, style: { ...cell, color: facts.ink(id, "label", "$viewText/0.3", 9) }, repeat: `slot:${slot}`, slot: "item" });
  return {
    ...look(
      {
        name: "box",
        type: "body",
        style: { direction: "column", width: frame.width, minHeight: frame.height, border: EDGE, borderColor: facts.paint(id, "edge", "$line"), background: facts.paint(id, "view", "$view"), color: facts.ink(id, "label", "$viewText") },
        parts: [
          {
            name: "head",
            style: { alignItems: "start", justifyContent: "spaceBetween", height: head.height, borderBottom: EDGE, borderBottomColor: facts.paint(id, "line", "$line") },
            parts: [
              { name: "months", style: { alignItems: "center" }, parts: [step("previous", "left"), name("month", months.width), step("next", "right")] },
              { name: "years", only: ["slot:year"], style: { alignItems: "center" }, parts: [step("previous", "left"), name("year", year.width), step("next", "right")] },
            ],
          },
          { name: "weekdays", style: { width: "fill" }, parts: [{ name: "weekday", style: cell, repeat: 7, texts: WEEKDAYS }] },
          {
            name: "days",
            style: { width: "fill", wrap: "wrap" },
            parts: [
              around("before"),
              {
                name: "day",
                style: { ...cell, borderRadius: facts.radius(id, "currentRadius") },
                when: [
                  { if: ["first", "!slot:before"], style: { marginStart: { times: "firstWeekday", percent: 100 / 7 } } },
                  { if: ["current"], style: { background: facts.paint(id, "current", "$accent"), color: "$onAccent" } },
                ],
                repeat: "days",
                text: "{n}",
              },
              around("after"),
            ],
          },
        ],
      },
      [{ if: ["!slot:month"], what: "The month to show is not known" }, { if: ["!slot:before|after"], what: "The days of the months before and after" }],
    ),
    defaults: { firstWeekday: 0, days: 30 },
  };
}

/// The boxes of the theme in the color chooser. The knob on the hues lets them through.
export function palette(facts) {
  const id = "color-picker-custom";
  facts.paint(id, "swatchLine", "$swatchLine over #99c1f1");
  return plainPalette(facts, {
    swatch: { border: EDGE, borderColor: "$swatchLine" },
    chosen: "chosen",
    add: { border: EDGE, borderColor: "$line", ...graded("raised") },
    field: { border: EDGE, ...box(facts, "text-field", { edge: "$line", fill: "$view", below: NONE }), color: "$viewText" },
    knob: { border: EDGE, borderColor: "$line", ...graded("raised"), opacity: 0.8 },
  });
}
