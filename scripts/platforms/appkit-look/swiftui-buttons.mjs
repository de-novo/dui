// The button styles of SwiftUI on macOS that no bezel of AppKit draws, and the bordered ones, whose
// colors the tint of a view changes: rules/input/app-tint.v1.json.
import { glassEdge } from "./paint.mjs";
import { SYSTEM_COLORS } from "./system-colors.mjs";

const CLEAR = "#00000000";

/// Every bezel but the one that a tint leaves alone.
const TINTED = "!variant:accessory-bar";

/// A color of the look under a name of its own.
export function likeSystem(facts, token, usual) {
  const name = usual.slice(1);
  facts.add(token, facts.tokens[name] ?? { ...facts.colors[SYSTEM_COLORS[name]], source: "colors" });
  return `$${token}`;
}

/// The fill and the title of a bordered button have names of their own, so that a tint can change
/// them; without one, and always in an inactive window, they are those of a push button.
export function bordered(facts) {
  const paint = (conditions, [fill, usualFill], [ink, usualInk]) => [
    { if: [TINTED, ...conditions], style: { background: likeSystem(facts, fill, usualFill), color: likeSystem(facts, ink, usualInk) } },
    { if: [TINTED, ...conditions, "inactive"], style: { background: usualFill, color: usualInk } },
  ];
  return [
    ...paint([], ["borderedFill", "$buttonFill"], ["borderedInk", "$controlText"]),
    ...paint(["disabled"], ["borderedFillDisabled", "$buttonDisabled"], ["borderedInkDisabled", "$disabledControlText"]),
  ];
}

/// A disabled prominent button keeps a pale fill, where AppKit's default button turns gray.
function prominent(facts) {
  const id = "button.bordered-prominent-swiftui-regular-disabled";
  return [
    {
      if: ["variant:bordered-prominent", "disabled"],
      style: { background: facts.color("prominentFillDisabled", id, "fill"), color: facts.color("prominentInkDisabled", id, "ink") },
    },
  ];
}

/// The words alone: a plain button in the color of a text, a link in that of a link.
function bare(facts, name, color) {
  const id = `button.${name}-swiftui`;
  const variant = `variant:${name}`;
  return [
    { if: [variant], style: { height: facts.frame(id).height, paddingX: 0, paddingTop: 0, paddingBottom: 0, borderRadius: 0, background: CLEAR, color } },
    { if: [variant, "disabled"], style: { background: CLEAR, color: facts.color(`${name}InkDisabled`, `${id}-disabled`, "ink") } },
  ];
}

export const swiftUIButtons = (facts) => [...prominent(facts), ...bare(facts, "undecorated", "$controlText"), ...bare(facts, "link", "$link")];

/// Glass in the accent color. In an inactive window, and disabled, it is the plain one.
export function prominentGlass(facts) {
  const id = "button.prominent-glass-swiftui-regular";
  return {
    if: ["variant:prominent-glass"],
    style: {
      background: facts.color("glassProminentFill", id, "fill"),
      color: facts.color("glassProminentInk", id, "ink"),
      ...glassEdge(facts, "glassProminent", id, "fill", "rim"),
    },
  };
}
