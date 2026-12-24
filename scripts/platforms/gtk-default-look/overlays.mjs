// What GTK's own theme opens over a window: menus, popovers and dialogs.
import { icon, look, mark } from "../gtk-look/shared.mjs";
import { completion, inCell, listed } from "../gtk-look/overlays.mjs";
import { EDGE, disabled } from "./boxes.mjs";

const BELOW = "0px 1px 0px 0px #0000004c";
/// The edge lets what is behind the popover through, so the fill ends inside it.
const popup = (facts, id) => {
  facts.shown(id, { "column.edge.0": "$popoverLine", "column.below": BELOW.split(" ").at(-1) });
  return { direction: "column", border: EDGE, borderColor: "$popoverLine", borderRadius: facts.radius(id), fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "solid", color: facts.paint(id, "fill", "$popover") }, clip: "paddingBox" }] }, boxShadow: BELOW, color: "$text" };
};

export const popover = (facts) =>
  look({ name: "popover", style: { ...popup(facts, "popover"), padding: facts.label("popover").frame.x - EDGE }, parts: [{ name: "content", type: "body", style: { direction: "column" }, slot: "content" }] }, ["The arrow that points at the widget"]);

export function menu(facts) {
  const [frame, item] = [facts.size("menu"), facts.node("menu", "modelbutton")];
  return { ...look({ name: "menu", style: { ...popup(facts, "menu"), padding: item.x - EDGE, minWidth: frame.width }, when: [completion(facts, "$viewText", EDGE)], parts: [listed] }), plain: ["combo"] };
}

export function menuItem(facts) {
  const [item, word] = [facts.node("menu", "modelbutton"), facts.label("menu").frame];
  return look({
    name: "item",
    type: "body",
    style: { alignItems: "center", minHeight: item.height, width: "fill", paddingX: word.x - item.x, gap: 8, borderRadius: facts.radius("menu-pointed-hovered", "itemRadius") },
    when: [{ if: ["hovered"], style: { background: "$sidebarSelected" } }, inCell(facts), { if: ["has:cell", "hovered"], style: { color: "$viewText" } }, { ...disabled, style: { color: facts.ink("menu", "label", "$dimText", 1) } }],
    parts: [
      { ...mark("mark", "itemCheck"), only: ["checked"] },
      icon("icon"),
      { name: "label", style: { whiteSpace: "nowrap", grow: 1 }, slot: "label" },
      { name: "content", style: { whiteSpace: "nowrap", grow: 1 }, slot: "content" },
      { name: "shortcut", style: { opacity: 0.55, paddingStart: 8 }, slot: "shortcut" },
    ],
  }, [{ if: ["checked"], what: "The outline of the symbolic icon; an equivalent simple shape is drawn" }]);
}

export function menuSeparator(facts) {
  const [line, above] = [facts.node("menu", "separator"), facts.node("menu", "modelbutton", 1)];
  return look({ name: "line", style: { height: line.height, width: "fill", marginY: line.y - above.y - above.height, background: "$menuDivider" } });
}

/// The line below a menu bar lies on its last point.
export function menuBar(facts) {
  const line = facts.paint("menu-bar", "edge", "#00000019");
  return look({
    name: "bar",
    type: "body",
    style: { alignItems: "center", height: facts.size("menu-bar").height, boxShadow: `inset 0px -1px 0px 0px ${line}`, color: "$text" },
    parts: [{ name: "item", repeat: "slot:content", slot: "item" }],
  });
}
