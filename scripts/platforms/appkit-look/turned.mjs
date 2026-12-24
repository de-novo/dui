// A control turned a quarter against the clock, as AppKit draws a vertical one: what lay from left to
// right goes from the bottom to the top.
const SIDES = { left: "bottom", right: "top", top: "left", bottom: "right", width: "height", height: "width" };

const turn = (style) => Object.fromEntries(Object.entries(style).map(([key, value]) => [SIDES[key] ?? key, value]));

/// A part with all that is in it, in the place it has after the turn. Shadows keep falling down.
export const turned = (part) => ({
  ...part,
  style: turn(part.style),
  ...(part.when ? { when: part.when.map((entry) => ({ ...entry, style: turn(entry.style) })) } : {}),
  ...(part.parts ? { parts: part.parts.map(turned) } : {}),
});
