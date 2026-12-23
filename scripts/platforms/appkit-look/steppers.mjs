// The stepper: one bezel that holds both arrows, and the half that a limit dims.
import { sized } from "./facts.mjs";
import { arrows, shapeRadius } from "./buttons.mjs";
import { DRAWN } from "./marks.mjs";
import { plain } from "./shared.mjs";

/// A stepper that does not wrap around dims the arrow that leads past its range.
const LIMITS = {
  upper: { reached: ["has:bounded", "!below:value=maximum"], case: "stepper-maximum-regular", edge: "top", corners: ["borderTopLeftRadius", "borderTopRightRadius"] },
  lower: { reached: ["has:bounded", "!below:minimum=value"], case: "stepper-minimum-regular", edge: "bottom", corners: ["borderBottomLeftRadius", "borderBottomRightRadius"] },
};

const id = (size) => ["stepper", size].join("-");

/// The line between the arrows, read just above the bezel's middle.
function line(facts) {
  const { regular, entries } = sized((size) => {
    const { x, y, width, height } = facts.probe(id(size), "middle");
    return { left: x, top: y, width, height };
  });
  return {
    name: "divider",
    source: "measured",
    style: { position: "absolute", background: facts.color("stepperDivider", id("regular"), "middle", "color"), ...regular },
    when: [
      ...entries,
      { if: ["disabled"], style: { background: facts.color("stepperDividerDisabled", "stepper-regular-disabled", "middle", "color") } },
    ],
  };
}

/// The half of the bezel at a limit, as pale as a disabled stepper, and the two halves of the
/// line over it, whose colors AppKit mixes from both sides.
function limit(facts, name) {
  const { reached, case: at, edge, corners } = LIMITS[name];
  const only = [...reached, "!disabled"];
  const half = sized((size) => {
    const { width, height } = facts.frame(id(size));
    const radius = shapeRadius(facts, id(size));
    return { width, height: height / 2, ...Object.fromEntries(corners.map((corner) => [corner, radius])) };
  });
  const rows = ["Upper", "Lower"].map((row, index) => {
    const place = sized((size) => {
      const { x, y, width, height } = facts.probe(id(size), "middle");
      return { left: x, top: y + (index * height) / 2, width, height: height / 2 };
    });
    const color = facts.color(`stepper${edge === "top" ? "Maximum" : "Minimum"}${row}`, at, `middle${row}`);
    return { name: `limit-line-${row.toLowerCase()}`, source: "measured", only, style: { position: "absolute", background: color, ...place.regular }, when: place.entries };
  });
  return [
    { name: `limit-${name}`, source: "measured", only, style: { position: "absolute", left: 0, [edge]: 0, background: "$buttonDisabled", ...half.regular }, when: half.entries },
    ...rows,
  ];
}

export function stepper(facts) {
  const { regular, entries } = sized((size) => ({
    width: facts.frame(id(size)).width,
    height: facts.frame(id(size)).height,
    borderRadius: shapeRadius(facts, id(size)),
  }));
  const divider = line(facts);
  const dims = { upArrow: LIMITS.upper.reached, downArrow: LIMITS.lower.reached };
  const { minimum, maximum, value } = facts.cases[id("regular")].numbers;
  return {
    source: "stepper",
    defaults: { minimum, maximum, value },
    plain: plain([...entries, ...divider.when]),
    open: [DRAWN("The arrow")],
    root: {
      name: "bezel",
      source: "measured",
      style: { position: "relative", background: "$buttonFill", ...regular },
      when: [...entries, { if: ["disabled"], style: { background: "$buttonDisabled" } }],
      parts: [
        divider,
        ...limit(facts, "upper"),
        ...limit(facts, "lower"),
        ...arrows(facts, "stepper", { upArrow: "up", downArrow: "down" }, "stepperArrow", dims),
      ],
    },
  };
}
