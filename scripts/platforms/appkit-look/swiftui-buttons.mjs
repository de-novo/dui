// The button styles of SwiftUI on macOS that no bezel of AppKit draws, and the bordered ones, whose
// colors the tint of a view changes: rules/input/app-tint.v1.json.
import { appkitGlassEdge as glassEdge } from "../../../target/look-tools/look-facts.cjs";
import { SYSTEM_COLORS } from "./system-colors.mjs";

const CLEAR = "#00000000";

/// Every bezel but those that a tint leaves alone.
const TINTED = "!variant:accessory-bar|accessory-bar-plain";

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

/// A button of an accessory bar, which has no bezel before the pointer is over it: gray words in
/// the room of a push button.
function inAccessoryBar(facts) {
  const id = "button.accessory-bar-plain-swiftui";
  const variant = "variant:accessory-bar-plain";
  return [
    { if: [variant], style: { background: CLEAR, color: facts.color("accessoryBarInk", id, "ink") } },
    { if: [variant, "disabled"], style: { background: CLEAR, color: facts.color("accessoryBarInkDisabled", `${id}-disabled`, "ink") } },
  ];
}

/// The title of a disabled glass button of SwiftUI is paler than AppKit's in the dark.
export function paleGlass(facts) {
  const style = { color: facts.color("glassPaleInkDisabled", "button.glass-swiftui-regular-disabled", "ink") };
  return [
    { if: ["variant:glass", "has:pale-text", "disabled"], style },
    { if: ["variant:prominent-glass", "disabled"], style },
  ];
}

/// Clear glass is brighter in the dark, with what stands on it, and casts no shadow.
export function clearGlass(facts) {
  const clear = ["variant:glass", "has:clear"];
  const paint = (name, id) => ({
    background: facts.color(`${name}Fill`, id, "fill"),
    color: facts.color(`${name}Ink`, id, "ink"),
    ...glassEdge(facts, name, id, "fill", "rim"),
  });
  const id = "button.glass-clear-swiftui-regular";
  return [
    { if: clear, style: { boxShadow: "none", ...paint("glassClear", id) } },
    { if: [...clear, "disabled"], style: paint("glassClearDisabled", `${id}-disabled`) },
  ];
}

export const swiftUIButtons = (facts) => [...prominent(facts), ...inAccessoryBar(facts), ...bare(facts, "undecorated", "$controlText"), ...bare(facts, "link", "$link")];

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
