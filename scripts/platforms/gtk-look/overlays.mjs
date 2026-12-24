// What GTK opens over a window: menus, popovers and dialogs.
import { icon, look, mark, text } from "./shared.mjs";
import { button, disabled } from "./buttons.mjs";

/// The edge and the two soft shadows of a popover: `y blur spread opacity`, fitted to the
/// opacity the pictures show above, beside and below its box, within two of 255 steps.
const SHADOWS = [[0, 0, 1, 0.05], [1, 6, 1, 0.1], [2, 14, 2, 0.04]];
const CLOSE = 2 / 255;
export const POPOVER_SHADOW = SHADOWS.map(([y, blur, spread, alpha]) => `0px ${y}px ${blur}px ${spread}px #000000${Math.round(alpha * 255).toString(16).padStart(2, "0")}`).join(", ");

/// The normal distribution, by the approximation 26.2.17 of Abramowitz and Stegun.
function normal(z) {
  if (z < 0) return 1 - normal(-z);
  const t = 1 / (1 + 0.2316419 * z);
  const tail = t * (0.31938153 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
  return 1 - (Math.exp((-z * z) / 2) / Math.sqrt(2 * Math.PI)) * tail;
}

/// The opacity of the shadows at a point beside a box: a blur of b is a Gaussian of b / 2.
export function shadowAt({ width, height }, x, y) {
  let clear = 1;
  for (const [down, blur, spread, alpha] of SHADOWS) {
    const edge = (from, to, at) => (blur ? normal((2 * (to - at)) / blur) - normal((2 * (from - at)) / blur) : Number(at >= from && at <= to));
    clear *= 1 - alpha * edge(-spread, width + spread, x) * edge(down - spread, down + height + spread, y);
  }
  return 1 - clear;
}

function checkShadow(facts, id) {
  const box = facts.size(id);
  const { above, beside, below } = facts.probe(id, "shadow");
  const place = (at) => at / 2 + 0.25;
  const off = (seen, x, y) => Math.abs(seen - shadowAt(box, x, y)) > CLOSE;
  const wrong = [
    ...above.filter((seen, at) => off(seen, box.width / 2, -place(at))),
    ...beside.filter((seen, at) => off(seen, box.width + place(at), box.height / 2)),
    ...below.filter((seen, at) => off(seen, box.width / 2, box.height + place(at))),
  ];
  if (wrong.length) throw new Error(`the shadow of ${id} is not the one of the look at ${wrong.length} places`);
}

function popup(facts, id) {
  checkShadow(facts, id);
  return { direction: "column", borderRadius: Math.round(facts.probe(id, "radius")), background: facts.paint(id, "fill", "$popover"), color: "$text", boxShadow: POPOVER_SHADOW };
}

const ARROW = "The arrow that points at the widget";

export const popover = (facts) =>
  look({ name: "popover", style: { ...popup(facts, "popover"), padding: facts.label("popover").frame.x }, parts: [{ name: "content", type: "body", style: { direction: "column" }, slot: "content" }] }, [ARROW]);

/// The rows of a menu. Those of a completion stand on a view, which in the dark is not as light as a menu.
export const listed = { name: "items", style: { direction: "column" }, when: [{ if: ["variant:completion"], style: { grow: 1, background: "$view" } }], slot: "content" };

export function menu(facts) {
  const [frame, item] = [facts.size("menu"), facts.node("menu", "modelbutton")];
  return { ...look({ name: "menu", style: { ...popup(facts, "menu"), padding: item.x, minWidth: frame.width }, when: [completion(facts, "$text")], parts: [listed] }), plain: ["combo"] };
}

/// The rows of an open combo box have their text in a cell, and those of a completion are the
/// rows of a list that fills the box between its corners.
const CELL = 2;
export const inCell = (facts) => {
  const [item, cell] = [facts.node("menu-combo", "modelbutton"), facts.node("menu-combo", "cellview")];
  return { if: ["has:cell"], style: { paddingStart: cell.x - item.x + CELL } };
};
/// GTK gives the list of a completion a least height, which two rows do not fill.
export const completion = (facts, color, edge = 0) => ({ if: ["variant:completion"], style: { padding: facts.node("menu-completion", "treeview").x - edge, minWidth: 0, minHeight: facts.size("menu-completion").height, color } });

export function menuItem(facts) {
  const [item, word] = [facts.node("menu", "modelbutton"), facts.label("menu").frame];
  return look({
    name: "item",
    type: "body",
    style: { alignItems: "center", minHeight: item.height, width: "fill", paddingX: word.x - item.x, gap: 8, borderRadius: facts.radius("menu-pointed-hovered", "itemRadius") },
    when: [{ if: ["hovered"], style: { background: facts.paint("menu-pointed-hovered", "hovered", "$text/0.1", { ground: "$popover" }) } }, inCell(facts), disabled],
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
  return look({ name: "line", style: { height: line.height, width: "fill", marginY: line.y - above.y - above.height, background: facts.paint("menu", "separator", "$border", { ground: "$popover" }) } });
}

export function menuBar(facts) {
  return look({
    name: "bar",
    type: "body",
    style: { alignItems: "center", minHeight: facts.size("menu-bar").height, borderBottom: 1, borderBottomColor: facts.paint("menu-bar", "line", "$border"), color: "$text" },
    parts: [{ name: "item", repeat: "slot:content", slot: "item" }],
  });
}

export function menuBarItem(facts) {
  const [item, word] = [facts.node("menu-bar", "item"), facts.label("menu-bar").frame];
  return look({ name: "item", type: "body", style: { alignItems: "center", justifyContent: "center", height: item.height, paddingX: word.x - item.x, color: facts.ink("menu-bar", "label", "$text") }, parts: [text("label"), text("content")] });
}

export function alertDialog(facts) {
  const id = "alert-dialog-info";
  const [frame, words, title, detail] = [facts.size(id), facts.node(id, "box", 3), facts.label(id).frame, facts.label(id, 1).frame];
  const [first, second] = [facts.node(id, "button"), facts.node(id, "button", 1)];
  return {
    ...look({
      name: "dialog",
      style: { direction: "column", background: facts.paint(id, "fill", "$dialog"), color: "$text", overflow: "hidden" },
      parts: [
        {
          name: "texts",
          style: { direction: "column", alignItems: "center", paddingX: words.x, paddingBottom: words.height - detail.y - detail.height, gap: detail.y - title.y - title.height, textAlign: "center" },
          parts: [
            // GTK gives a line of text a whole number of points.
            { name: "title", type: "heading", style: { minHeight: title.height }, slot: "title" },
            { name: "text", type: "body", slot: "text" },
            { name: "content", type: "body", style: { direction: "column" }, slot: "content" },
          ],
        },
        {
          name: "actions",
          only: ["slot:actions"],
          style: { padding: [first.y - words.height, first.x, frame.height - first.y - first.height, first.x], gap: second.x - first.x - first.width },
          parts: [{ name: "action", style: { grow: 1, flexBasis: 0, direction: "column" }, repeat: "slot:actions", slot: "item", stretch: true }],
        },
      ],
    }, ["The window around the dialog and its shadow"]),
    // GTK draws every type of a message alike.
    plain: ["info", "warning", "question", "error", "other"],
  };
}

/// A button of a dialog is a button.
export function dialogAction(facts) {
  const { root, ...rest } = button(facts);
  return { ...rest, root: { ...root, style: { ...root.style, background: facts.paint("alert-dialog-info", "action", "$text/0.1", { ground: "$dialog" }) } } };
}
