// What an application may change on the bezel of a button: its shape, and how strong its tint is.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";

const CAPSULE = "has:capsule";

/// The ends of a capsule are half circles. The smallest one is lower than the bezel it replaces.
export function capsule(facts) {
  const id = (size) => `button-capsule-${size}`;
  const { regular, entries } = sized((size) => {
    const { height } = facts.frame(id(size));
    const { cellSize, titleRect } = facts.cell(id(size));
    const [below, own] = [height - 2 * titleRect.y - titleRect.height, height !== facts.frame(`button-${size}`).height];
    const room = { height, paddingX: round((cellSize.width - titleRect.width) / 2), paddingTop: Math.max(0, -below), paddingBottom: Math.max(0, below) };
    return { borderRadius: height / 2, ...(own ? room : {}) };
  });
  return [{ if: [CAPSULE], style: regular }, ...entries.map((entry) => ({ if: [CAPSULE, ...entry.if], style: entry.style }))];
}

/// A button whose tint is of the second strength: a pale fill under a title in the accent. An
/// inactive window draws it like any other button.
export function tinted(facts) {
  const variant = "variant:tinted";
  const paint = (suffix, usual, ...states) => {
    const id = ["button.tinted-regular", ...states].join("-");
    const color = (name, probe) => facts.color(`tinted${name}${suffix}`, id, probe, undefined, undefined, { inactive: false });
    return [
      { if: [variant, ...states], style: { background: color("Fill", "fill"), color: color("Ink", "wordColor") } },
      { if: [variant, ...states, "inactive"], style: usual },
    ];
  };
  return [
    ...paint("", { background: "$buttonFill", color: "$controlText" }),
    ...paint("Pressed", { background: "$buttonPressed", color: "$controlText" }, "pressed"),
    ...paint("Disabled", { background: "$buttonDisabled", color: "$disabledControlText" }, "disabled"),
  ];
}

/// A pop-up button without its arrows has the same room on both sides of its title.
export function arrowless(facts) {
  const only = "has:no-arrow";
  const { regular, entries } = sized((size) => {
    const id = `drop-down-list-no-arrow-${size}`;
    const { cellSize, titleRect } = facts.cell(id);
    return { height: facts.frame(id).height, paddingEnd: round(cellSize.width - titleRect.x - titleRect.width) };
  });
  return [{ if: [only], style: regular }, ...entries.map((entry) => ({ if: [only, ...entry.if], style: entry.style }))];
}

/// A button that shows its bezel only under the pointer: a pale title on nothing until the press.
export const hoverBorder = [
  { if: ["has:hover-border", "!pressed", "!hovered"], style: { background: "#00000000", color: "$secondaryLabel" } },
  { if: ["has:hover-border", "disabled"], style: { background: "#00000000", color: "$tertiaryLabel" } },
];
