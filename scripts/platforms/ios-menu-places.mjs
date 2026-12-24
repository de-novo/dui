// Where the pictures of the menus of iOS are read (ios-panels-host/Interactions.swift), in points from
// the corner of the menu, which opens at the upper left corner of its button.
const PAGE = { light: "#ffffff", dark: "#000000" };
const WIDTH = 250;
const item = (label, more = {}) => ({ kind: "menu-item", slots: { label: [label], ...more.slots }, ...(more.states ? { states: more.states } : {}), ...(more.variant ? { variant: more.variant } : {}), ...(more.numbers ? { numbers: more.numbers } : {}) });
const header = (label, variant) => item(label, { variant });
const LINE = { kind: "menu-separator" };
/// The picture of the host in front of a title.
const BLOCK = { icon: [{ block: [20, 16] }] };
const menu = (height, content, more = {}) => ({
  kind: "menu", frame: { x: 40, y: 140, width: WIDTH, height }, margin: 30, window: [-29, height / 2], page: PAGE, slots: { content },
  points: { surface: [200, 14], "rim.0": [0.17, height / 2], "rim.1": [0.5, height / 2], "rim.2": [0.83, height / 2] }, ...more,
});
/// What stands in the row that begins `top` points under the corner.
const row = (top, x, width) => [x, top + 10, width, 24];

export const MENU_PLACES = {
  "menu-plain": menu(146, ["One", "Two", "Three"].map((name) => item(name)), { words: { label: row(10, 24, 60) } }),
  "menu-titled": menu(144.3333, [header("Title", "title"), item("One"), item("Two")], { words: { title: [24, 14, 60, 26] } }),
  "menu-items": menu(332, [
    item("Image", { slots: BLOCK }), item("Subtitle", { slots: { subtitle: ["Second line"] } }), item("Checked", { states: ["checked"] }), item("Mixed", { states: ["mixed"] }),
    item("Delete", { slots: BLOCK, variant: "destructive" }), item("Off", { states: ["disabled"] }), item("More", { numbers: { submenu: 1 } }),
  ], {
    numbers: { "state-column": 1, "icon-column": 1 },
    marks: { check: row(112, 18, 24), mixed: row(154, 18, 24), arrow: row(280, 210, 24), icon: row(10, 40, 30) },
    words: { label: row(10, 74, 90), subtitle: [74, 84, 100, 18], destructive: row(196, 74, 90), disabled: row(238, 74, 90) },
  }),
  "menu-sections": menu(195.3333, [header("Section", "section-header"), item("One"), item("Two"), LINE, item("Three")], { words: { header: [24, 11, 100, 18] }, marks: { line: [10, 126, 230, 14] } }),
  "edit-menu": {
    kind: "text-selection-toolbar", frame: { x: 103.6667, y: 415, width: 202.6667, height: 44 }, margin: 30, window: [100, -29], page: PAGE, slots: { content: ["Cut", "Copy", "Paste"] },
    points: { surface: [100, 6], "rim.0": [100, 0.17], "rim.1": [100, 0.5], "rim.2": [100, 0.83] }, marks: { line: [57, 8, 8, 28] }, words: { label: [16, 12, 34, 22] },
  },
};
