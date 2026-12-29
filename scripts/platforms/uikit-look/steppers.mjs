// The stepper: a capsule with a minus and a plus, and its label at the start of the row.
import { minus, plus, opacity, uikitPair as pair, uikitSeen as seen, uikitText as text, uikitOpen as unmeasured } from "../../../target/look-tools/look-facts.cjs";
import { reachingOver } from "./in-row.mjs";

/// A stepper: a capsule split by a divider, a minus on the left half and a plus on the right,
/// each where the host measured it. The minus is dimmed at the minimum, where the host's case
/// sits; elsewhere it takes the plus's color.
export function stepper(facts) {
  const id = "stepper";
  const { width, height } = facts.frame(id);
  const fill = pair(facts, id, "fill");
  const mark = (name, draw) => {
    const box = facts.probe(id, name);
    facts.glyph(`stepper-${name}`, draw(box, "drawn"));
    return { position: "absolute", left: box.x, top: box.y, width: box.width, height: box.height };
  };
  const divider = facts.probe(id, "divider");
  const plusColor = facts.color("stepperSymbol", id, "plus", "color", fill);
  const bezel = {
    name: "bezel",
    style: {
      position: "relative", width, height, shrink: 0, borderRadius: height / 2,
      // The ground shows through it, as in a row of a list.
      background: `$label/${opacity("#000000", seen(facts, id, "fill"), "#ffffff")}`,
    },
    when: [{ if: ["has:inRow"], style: reachingOver(facts, "stepper", height) }],
    parts: [
      {
        name: "minus",
        glyph: "stepper-minus",
        style: { ...mark("minus", minus), color: plusColor },
        when: [{ if: ["!above:0"], style: { color: facts.color("stepperSymbolDimmed", id, "minus", "color", fill) } }],
      },
      {
        name: "divider",
        style: {
          position: "absolute",
          left: divider.x,
          top: divider.y,
          width: divider.width,
          height: divider.height,
          background: facts.color("stepperDivider", id, "divider", "color", fill),
        },
      },
      { name: "plus", glyph: "stepper-plus", style: { ...mark("plus", plus), color: plusColor } },
    ],
  };
  return {
    source: "stepper",
    defaults: { value: 0 },
    open: [
      { what: "The minus and plus are our own drawing from plain geometry at the measured box and stroke; the symbols UIKit draws have their own ends" },
      unmeasured("The plus at the maximum"),
    ],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", color: "$label" },
      when: [{ if: ["slot:label"], style: { width: "fill" } }],
      parts: [text("label", "label", { grow: 1, shrink: 1, minWidth: 0 }), bezel],
    },
  };
}
