// Bars, frames and pages of GTK's own theme.
import { ALIKE_WIDE, icon, look, mark, text } from "../gtk-look/shared.mjs";
import { expander as plainExpander, image as plainImage, label as plainLabel } from "../gtk-look/panes.mjs";
import { EDGE, disabled } from "./boxes.mjs";

/// The line under the tabs, which the thick line of the selected tab covers.
export function tabStrip(facts) {
  const [strip, tab, next] = [facts.node("page", "header"), facts.node("page", "tab"), facts.node("page", "tab", 1)];
  return look({
    name: "strip",
    style: { width: "fill", height: strip.height, paddingX: tab.x - strip.x, background: facts.paint("page", "header", "$trough"), borderBottom: EDGE, borderBottomColor: "$line" },
    parts: [{ name: "items", style: { ...ALIKE_WIDE, gap: next.x - tab.x - tab.width }, slot: "content" }],
  });
}

export function tab(facts) {
  const [frame, word] = [facts.node("page", "tab"), facts.node("page", "label")];
  const [, height, color] = facts.probe("page", "tabLine");
  if (color !== facts.colors.accent.light) throw new Error(`the line of a tab is ${color}`);
  return look({
    name: "tab",
    type: "body",
    style: { alignItems: "center", justifyContent: "center", height: frame.height - EDGE, paddingX: word.x - frame.x, gap: 6, color: facts.ink("page", "label", "$text") },
    when: [disabled],
    parts: [
      icon("icon"),
      text("label"),
      text("content"),
      { name: "line", only: ["selected"], style: { position: "absolute", left: 0, right: 0, bottom: -EDGE, height, background: "$accent" } },
      { name: "attention", only: ["has:attention", "!is:attention=0"], style: { position: "absolute", right: 6, top: 9, square: 6, borderRadius: 3, background: "$attention" } },
    ],
  });
}

export const page = (facts) =>
  look({
    name: "page",
    style: { direction: "column", width: "fill", border: EDGE, borderColor: facts.paint("page", "edge", "$line") },
    parts: [
      { name: "tab-bar", style: { width: "fill" }, slot: "tab-bar" },
      { name: "content", style: { direction: "column", grow: 1, minHeight: 0, background: facts.paint("page", "body", "$view") }, slot: "content" },
    ],
  });

export function sidebar(facts) {
  const id = "navigation-sidebar";
  const [first, second] = [facts.node(id, "row"), facts.node(id, "row", 1)];
  return look({
    name: "pane",
    style: { direction: "column", padding: first.x, height: "fill", background: facts.paint(id, "fill", "$sidebar"), borderRightWidth: EDGE, borderRightStyle: "solid", borderRightColor: facts.paint(id, "line", "$line"), color: facts.ink(id, "label", "$viewText") },
    parts: [{ name: "items", style: { direction: "column", gap: second.y - first.y - first.height }, slot: "content" }],
  });
}

export function sidebarItem(facts) {
  const id = "navigation-sidebar";
  const [row, word] = [facts.node(id, "row"), facts.label(id).frame];
  return look({
    name: "row",
    type: "body",
    style: { alignItems: "center", height: row.height, width: "fill", paddingX: word.x - row.x, gap: 8, borderRadius: facts.radius(id) },
    when: [{ if: ["selected"], style: { background: facts.paint(id, "selected", "$sidebarSelected") } }],
    parts: [icon("icon"), text("label"), text("content")],
  });
}

export function groupBox(facts) {
  const id = "group-box";
  const title = facts.label(id).frame;
  const padding = title.x - EDGE;
  return look({
    name: "frame",
    type: "body",
    style: { direction: "column", border: EDGE, borderColor: facts.paint(id, "edge", "$line"), borderRadius: facts.radius(id), overflow: "hidden", color: facts.ink(id, "label", "$text") },
    parts: [
      { name: "title", style: { padding }, slot: "title" },
      { name: "label", style: { padding }, slot: "label" },
      { name: "content", style: { direction: "column", grow: 1 }, slot: "content" },
    ],
  });
}

/// The arrow has the color of the title.
export function expander(facts) {
  facts.paint("expander", "arrow.color", "$text");
  return plainExpander(facts, { when: [{ ...disabled, style: { color: facts.ink("expander-disabled", "label", "$dimText") } }], ink: 1 });
}

/// The theme gives every type of a message the same color; one of no type has none.
export function messageBar(facts) {
  const id = "message-bar-info";
  const [frame, content, close] = [facts.size(id), facts.node(id, "label"), facts.node(id, "button")];
  const other = facts.size("message-bar-other");
  for (const type of ["error", "question", "warning"]) facts.shown(`message-bar-${type}`, { fill: "$message", edge: "$divider" });
  return {
    ...look({
      name: "bar",
      type: "body",
      style: { alignItems: "center", minHeight: frame.height, width: "fill", paddingX: content.x, gap: 6, borderBottom: EDGE, borderBottomColor: facts.paint(id, "edge", "$divider"), background: facts.paint(id, "fill", "$message"), color: facts.ink(id, "label", "$text") },
      when: [{ if: ["variant:other"], style: { minHeight: other.height, borderBottom: 0, background: facts.paint("message-bar-other", "fill", "#00000000") } }],
      parts: [
        icon("icon"),
        { name: "texts", style: { alignItems: "center", grow: 1, shrink: 1, gap: 6 }, parts: [{ name: "title", type: "bold", slot: "title" }, { name: "text", slot: "text" }, { name: "content", slot: "content" }] },
        { name: "actions", style: { alignItems: "center", gap: 6 }, slot: "actions" },
        { name: "close", style: { alignItems: "center", justifyContent: "center", square: close.width }, when: [{ if: ["inactive"], style: { color: facts.ink(id, "image", "$dimText", 0, true) } }], parts: [mark("mark", "close")] },
      ],
    }),
    plain: ["info", "warning", "question", "error", "success"],
  };
}

export const divider = (facts) =>
  look({
    name: "line",
    style: { height: facts.size("divider").height, width: "fill", background: "$divider" },
    when: [{ if: ["variant:vertical"], style: { width: facts.size("divider-vertical").width, height: "fill" } }],
  });

export const label = (facts) => plainLabel(facts, { ...disabled, style: { color: facts.ink("text-label-disabled", "label", "$dimText") } });
export const image = (facts) => ({ ...plainImage(facts), root: { ...plainImage(facts).root, when: [{ if: ["disabled"], style: { opacity: 0.5 } }] } });
