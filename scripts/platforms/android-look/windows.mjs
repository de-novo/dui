// Menus and dialogs: what opens in a window of its own over a page.
import { centred, look, rule, text } from "./shared.mjs";

export function menu(facts) {
  const { width } = facts.size("menu");
  return look({
    name: "menu",
    style: { direction: "column", minWidth: width, borderRadius: facts.corner("menu"), background: facts.paint("menu", "fill", "$background"), color: "$textPrimary", elevation: facts.elevation("menu") },
    parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
  });
}

/// An item keeps its color when it is disabled: its text appearance has one color only.
export function menuItem(facts) {
  const { height, width } = facts.size("menu-item");
  const box = facts.view("menu-item-checked", "CheckBox");
  const side = facts.label("menu-item").frame.x;
  facts.textColor("menu-item-disabled", "$textPrimary");
  const words = (name, style) => text(name, "menu", { whiteSpace: "nowrap", ...style });
  return look({
    name: "item",
    style: { alignItems: "center", height, width: "fill", paddingStart: side, paddingEnd: width - box.x - box.width, gap: 16, color: facts.textColor("menu-item", "$textPrimary") },
    when: [rule(["variant:header"], { color: "$accent" })],
    parts: [
      { name: "icon", style: { square: 24 }, slot: "icon" },
      { name: "texts", style: { direction: "column", grow: 1, shrink: 1 }, parts: [words("label"), words("content"), words("shortcut", { color: "$textSecondary" })] },
      { name: "box", only: ["checked"], style: { ...centred, square: box.width, color: "$accent" }, parts: [{ name: "mark", style: { square: 18 }, glyph: "checkedBox" }] },
    ],
  });
}

/// The window of a dialog; an alert has the same one.
export function dialog(facts) {
  const id = "alert-dialog";
  const panel = (name) => facts.case(id).parts.nodes.find((node) => node.id === name).frame;
  const [title, message] = [facts.label(id).frame, facts.label(id, 1).frame];
  const bar = panel("buttonPanel");
  const [first, last] = [facts.view(id, "Button"), facts.view(id, "Button", 1)];
  const [above, side] = [first.y - bar.y, bar.width - last.x - last.width];
  return look({
    name: "surface",
    style: { direction: "column", minWidth: 280, borderRadius: facts.corner(id), background: facts.paint(id, "fill", "$background"), color: facts.textColor(id, "$textPrimary"), elevation: facts.elevation(id) },
    parts: [
      // Android rounds the lines of a text to the pixels of the device, half a point here.
      { name: "title-row", only: ["slot:title"], style: { alignItems: "center", height: title.y + title.height, paddingTop: title.y, paddingX: title.x }, parts: [{ name: "icon", style: { square: 32, marginEnd: 8 }, slot: "icon" }, text("title", "title")] },
      text("text", "subhead", { paddingX: message.x, minHeight: panel("contentPanel").height }),
      { name: "content", style: { direction: "column" }, slot: "content" },
      { name: "buttons", style: { justifyContent: "end", padding: [above, side, above, side] }, slot: "actions" },
    ],
  });
}
