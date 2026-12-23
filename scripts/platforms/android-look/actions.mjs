// What stands in an app bar: its menu and its buttons.
import { centred, highlights, look, REACH, text } from "./shared.mjs";

/// The round highlight in the middle of a button of a bar.
const spot = { name: "halo", style: { position: "absolute", left: "50%", top: "50%", marginStart: -REACH, marginTop: -REACH, square: 2 * REACH, borderRadius: REACH }, when: highlights() };

/// The highlight of a pressed button has a softer edge, so the picture of a focused one gives its color.
const spotOf = (facts, id) => {
  facts.paint(`${id}-focused`, "halo", "$highlight");
  return spot;
};

export function toolbar(facts) {
  const { height } = facts.size("toolbar");
  return look({ name: "bar", style: { alignItems: "center", minHeight: height, color: "$textPrimary" }, parts: [{ name: "items", style: { alignItems: "center" }, slot: "content" }] });
}

/// The menu gives its items eight points at each side, whatever their style asks for.
export function toolbarButton(facts) {
  const [icon, side] = [facts.size("toolbar-button-icon"), facts.label("toolbar-button").frame.x];
  facts.textColor("toolbar-button-disabled", "$textPrimary");
  return look({
    name: "button",
    type: "button",
    style: { ...centred, minWidth: icon.width, minHeight: icon.height, paddingX: side, color: facts.textColor("toolbar-button", "$textPrimary") },
    parts: [spotOf(facts, "toolbar-button"), { name: "icon", style: { square: 24, color: "$control" }, slot: "icon" }, { ...text("label"), only: ["!slot:icon"] }, text("content")],
  });
}

export function menuButton(facts) {
  const { width, height } = facts.size("menu-button");
  // The dots stand nearer to the start, and the highlight around them too.
  const dots = facts.drawable("menu-button", "OverflowMenuButton", "image");
  return look({
    name: "button",
    style: { alignItems: "center", width, height, paddingStart: dots.x, color: "$control" },
    parts: [
      { name: "place", style: { ...centred, square: dots.width }, parts: [spotOf(facts, "menu-button"), { name: "i", only: ["!slot:icon"], style: { square: 24 }, glyph: "more" }, { name: "icon", style: { square: 24 }, slot: "icon" }] },
    ],
  });
}

export function backButton(facts) {
  const { width, height } = facts.size("back-button");
  return look({ name: "button", style: { ...centred, width, height, color: "$control" }, parts: [spotOf(facts, "back-button"), { name: "i", style: { square: 24 }, glyph: "back" }] });
}

/// A picture without a background of its own: it looks the same in every state.
export function zoomButton() {
  return look({ name: "button", style: centred, parts: [text("content")] });
}
