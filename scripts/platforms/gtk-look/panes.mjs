// Bars, frames and pages: what holds other controls.
import { ALIKE_WIDE, icon, look, mark, text } from "./shared.mjs";
import { disabled } from "./buttons.mjs";

const EDGE = 1;

/// The line under the tabs, which the line of the selected tab covers.
export function tabStrip(facts) {
  const [strip, tab, next] = [facts.node("page", "header"), facts.node("page", "tab"), facts.node("page", "tab", 1)];
  return look({
    name: "strip",
    style: { width: "fill", height: strip.height, paddingX: tab.x - strip.x, borderBottom: 1, borderBottomColor: facts.paint("page", "headerLine", "$border") },
    parts: [{ name: "items", style: { ...ALIKE_WIDE, gap: next.x - tab.x - tab.width }, slot: "content" }],
  });
}

export function tab(facts) {
  const [frame, word] = [facts.node("page", "tab"), facts.node("page", "label")];
  const [, height] = facts.probe("page", "line");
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
      { name: "attention", only: ["has:attention", "!is:attention=0"], style: { position: "absolute", right: 6, top: 9, square: 6, borderRadius: 3, background: "$accentText" } },
    ],
  });
}

export const page = (facts) =>
  look({
    name: "page",
    style: { direction: "column", width: "fill", border: EDGE, borderColor: facts.paint("page", "edge", "$border") },
    parts: [
      { name: "tab-bar", style: { width: "fill" }, slot: "tab-bar" },
      { name: "content", style: { direction: "column", grow: 1, minHeight: 0, background: facts.paint("page", "body", "$view") }, slot: "content" },
    ],
  });

export function sidebar(facts) {
  const [list, first, second] = [facts.case("navigation-sidebar").parts.nodes.find(({ name }) => name === "list"), facts.node("navigation-sidebar", "row"), facts.node("navigation-sidebar", "row", 1)];
  return look({
    name: "pane",
    style: { direction: "column", paddingX: first.x, paddingY: list.content.y, height: "fill", borderRightWidth: 1, borderRightStyle: "solid", borderRightColor: facts.paint("navigation-sidebar", "line", "$border"), color: "$text" },
    parts: [{ name: "items", style: { direction: "column", gap: second.y - first.y - first.height }, slot: "content" }],
  });
}

export function sidebarItem(facts) {
  const [row, word] = [facts.node("navigation-sidebar", "row"), facts.label("navigation-sidebar").frame];
  return look({
    name: "row",
    type: "body",
    style: { alignItems: "center", height: row.height, width: "fill", paddingX: word.x - row.x, gap: 8, borderRadius: facts.radius("navigation-sidebar") },
    when: [{ if: ["selected"], style: { background: facts.share("navigation-sidebar", "selected") } }],
    parts: [icon("icon"), text("label"), text("content")],
  });
}

export function groupBox(facts) {
  const [title] = [facts.label("group-box").frame];
  return look({
    name: "frame",
    type: "body",
    style: { direction: "column", border: 1, borderColor: facts.paint("group-box", "edge", "$border"), borderRadius: facts.radius("group-box"), overflow: "hidden", color: facts.ink("group-box", "label", "$text") },
    parts: [
      { name: "title", style: { padding: title.x - 1 }, slot: "title" },
      { name: "label", style: { padding: title.x - 1 }, slot: "label" },
      { name: "content", style: { direction: "column", grow: 1 }, slot: "content" },
    ],
  });
}

/// `when` says how a disabled one looks, and `ink` the opacity of the arrow.
export function expander(facts, { when = [disabled], ink = 0.7 } = {}) {
  const [head, arrow, label] = [facts.size("expander"), facts.node("expander", "expander"), facts.label("expander").frame];
  const chevron = (name, glyph, conditions) => ({ ...mark(name, glyph, { opacity: ink }), only: conditions });
  return look({
    name: "root",
    style: { direction: "column", width: "fill", color: facts.ink("expander", "label", "$text") },
    when,
    parts: [
      { name: "header", type: "body", style: { alignItems: "center", gap: label.x - arrow.width, minHeight: head.height }, parts: [chevron("closed", "right", ["!expanded"]), chevron("open", "down", ["expanded"]), { name: "title", slot: "title" }] },
      { name: "body", type: "body", style: { direction: "column" }, when: [{ if: ["!expanded"], style: { display: "none" } }], slot: "content" },
    ],
  });
}

const TINTS = { info: "$accent", question: "$accent", warning: "$warning", error: "$error", success: "$success" };

export function messageBar(facts) {
  const [frame, content, close] = [facts.size("message-bar-info"), facts.node("message-bar-info", "label"), facts.node("message-bar-info", "button")];
  facts.paint("message-bar-other", "line", "$shade");
  const tinted = Object.entries(TINTS).map(([name, token]) => {
    const fill = `${token}/0.3`;
    return { if: [`variant:${name}`], style: { background: name === "success" ? fill : facts.paint(`message-bar-${name}`, "fill", fill, { ground: "$window" }) } };
  });
  return {
    ...look({
      name: "bar",
      type: "body",
      style: { alignItems: "center", minHeight: frame.height, width: "fill", paddingX: content.x, gap: 6, borderBottom: 1, borderBottomColor: "$shade", color: facts.ink("message-bar-info", "label", "$text") },
      when: tinted,
      parts: [
        icon("icon"),
        { name: "texts", style: { alignItems: "center", grow: 1, shrink: 1, gap: 6 }, parts: [{ name: "title", type: "bold", slot: "title" }, { name: "text", slot: "text" }, { name: "content", slot: "content" }] },
        { name: "actions", style: { alignItems: "center", gap: 6 }, slot: "actions" },
        { name: "close", style: { alignItems: "center", justifyContent: "center", square: close.width }, parts: [mark("mark", "close")] },
      ],
    }),
    plain: ["other"],
  };
}

export function statusBar(facts) {
  const [frame, word] = [facts.size("status-bar"), facts.label("status-bar").frame];
  return look({ name: "bar", type: "body", style: { alignItems: "center", minHeight: frame.height, width: "fill", paddingX: word.x, color: facts.ink("status-bar", "label", "$text") }, parts: [{ name: "content", slot: "content" }, { name: "text", slot: "text" }] });
}

export const divider = (facts) =>
  look({
    name: "line",
    style: { height: facts.size("divider").height, width: "fill", background: facts.paint("divider", "line", "$border") },
    when: [{ if: ["variant:vertical"], style: { width: facts.size("divider-vertical").width, height: "fill" } }],
  });

/// The line between two panes. A wide one, which is easier to grab, is a line on each side.
export function paneDivider(facts, line = "$border") {
  // The box of a thin one may reach over the panes, where the pointer can take it too.
  const [thin, wide] = [facts.probe("pane-divider-vertical-thin", "lines.0.1"), facts.size("pane-divider-vertical-wide").width];
  facts.paint("pane-divider-vertical-thin", "lines.0.2", line);
  const edgeLine = (name, at) => ({ name, style: { position: "absolute", left: 0, right: 0, top: at, height: thin, background: line }, when: [{ if: ["variant:vertical"], style: { right: "auto", left: at, top: 0, bottom: 0, width: thin, height: "auto" } }] });
  for (const at of [0, 2]) facts.paint("pane-divider-vertical-wide", `lines.${at}.2`, line);
  return look({
    name: "divider",
    style: { direction: "column", height: thin, width: "fill" },
    when: [
      { if: ["has:wide"], style: { height: wide } },
      { if: ["variant:vertical"], style: { direction: "row", width: thin, height: "fill" } },
      { if: ["has:wide", "variant:vertical"], style: { width: wide } },
    ],
    parts: [edgeLine("line", 0), { ...edgeLine("second-line", wide - thin), only: ["has:wide"] }],
  });
}

/// The text is cut where the app says: `text-overflow` of an inscription is a style of its box.
const cut = { display: "block", minWidth: 0, shrink: 1, overflowX: { author: "overflowX", else: "visible" }, overflowY: { author: "overflowY", else: "visible" }, inlineTruncation: { author: "inlineTruncation", else: "clip" }, truncationPosition: { author: "truncationPosition", else: "end" } };

// Pango leaves the retained suffix flush with the far edge in either label slot.
const ellipsis = [
  { if: ["given:truncationPosition=start"], style: { truncationPosition: "start-flush" } },
  { if: ["given:truncationPosition=middle"], style: { truncationPosition: "middle-flush" } },
];

export const label = (facts, off = disabled) =>
  look({ name: "text", type: "body", style: { color: facts.ink("text-label", "label", "$text") }, when: [off], parts: [{ name: "content", style: cut, when: ellipsis, slot: "content" }, { name: "text", style: cut, when: ellipsis, slot: "text" }] });

export const image = (facts) => look({ name: "icon", style: { square: facts.size("icon").width, color: facts.ink("icon", "image", "$text") }, parts: [icon("content")] });
