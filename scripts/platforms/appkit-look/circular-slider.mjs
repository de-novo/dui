// A slider that AppKit draws as a knob to turn: a disc with a mark that stands at the top for the
// smallest value and goes round with the clock.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";
import { plain } from "./shared.mjs";

export function circularSlider(facts) {
  // At a quarter of the way the mark lies level, on the right.
  const id = (size, ...states) => ["circular-slider-quarter", size, ...states].join("-");
  const color = (token, name, ...states) => facts.color(token, id("regular", ...states), name, "color");
  const sizes = sized((size) => ({ square: facts.frame(id(size)).width, borderRadius: facts.frame(id(size)).width / 2 }));
  const marks = sized((size) => {
    const { width } = facts.frame(id(size));
    const mark = facts.probe(id(size), "mark");
    return { left: round((width - mark.height) / 2), top: round(width - mark.x - mark.width), width: mark.height, height: mark.width, borderRadius: mark.height / 2 };
  });
  return {
    source: "slider",
    defaults: { minimum: 0, maximum: 1, value: 0 },
    plain: plain([...sizes.entries, ...marks.entries]),
    root: {
      name: "disc",
      source: "measured",
      style: { position: "relative", ...sizes.regular, background: color("turnSliderFill", "disc") },
      when: [...sizes.entries, { if: ["disabled"], style: { background: color("turnSliderFillDisabled", "disc", "disabled") } }],
      parts: [
        {
          name: "turned",
          style: { position: "absolute", left: 0, top: 0, square: "100%", transformOriginX: "50%", transformOriginY: "50%", transform: { rotate: { times: "value", by: 360 } } },
          parts: [
            {
              name: "mark",
              source: "measured",
              style: { position: "absolute", background: color("turnSliderMark", "mark"), ...marks.regular },
              when: [...marks.entries, { if: ["disabled"], style: { background: color("turnSliderMarkDisabled", "mark", "disabled") } }],
            },
          ],
        },
      ],
    },
  };
}
