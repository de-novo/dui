// Where the pictures of the menus of iOS are read (ios-panels-host/Interactions.swift), in points from
// the corner of the menu, which opens at the upper left corner of its button.
const PAGE = { light: "#ffffff", dark: "#000000" };
const WIDTH = 250;
const item = (label, more = {}) => ({ kind: "menu-item", slots: { label: [label], ...more.slots }, ...(more.states ? { states: more.states } : {}), ...(more.variant ? { variant: more.variant } : {}), ...(more.numbers ? { numbers: more.numbers } : {}) });
const header = (label, variant) => item(label, { variant });
const LINE = { kind: "menu-separator" };
/// The columns that the rows of one part of a menu keep, and the rows with them.
const COLUMNS = { states: { "state-column": 1 }, icons: { "icon-column": 1 } };
const inColumns = (names, rows) => rows.map((one) => ({ ...one, numbers: { ...one.numbers, ...Object.assign({}, ...names.map((name) => COLUMNS[name])) } }));
/// The pictures of the host.
const block = (width, height) => ({ icon: [{ block: [width, height] }] });
const BLOCK = block(20, 16);
/// Pictures side by side, in a row of small or medium actions or a palette.
const side = (numbers, items) => ({ kind: "menu-palette", numbers, slots: { content: items.map((one) => ({ kind: "menu-swatch", ...one })) } });
const menu = (height, content, more = {}) => ({
  kind: "menu", frame: { x: 40, y: 140, width: WIDTH, height }, margin: 30, window: [-29, height / 2], page: PAGE, slots: { content },
  points: { surface: [200, 14], "rim.0": [0.17, height / 2], "rim.1": [0.5, height / 2], "rim.2": [0.83, height / 2] }, ...more,
});
/// What stands in the row that begins `top` points under the corner.
const row = (top, x, width) => [x, top + 10, width, 24];

export const MENU_PLACES = {
  "menu-plain": menu(146, ["One", "Two", "Three"].map((name) => item(name)), { words: { label: row(10, 24, 60) } }),
  "menu-titled": menu(144.3333, [header("Title", "title"), item("One"), item("Two")], { words: { title: [24, 14, 60, 26] } }),
  "menu-items": menu(332, inColumns(["states", "icons"], [
    item("Image", { slots: BLOCK }), item("Subtitle", { slots: { subtitle: ["Second line"] } }), item("Checked", { states: ["checked"] }), item("Mixed", { states: ["mixed"] }),
    item("Delete", { slots: BLOCK, variant: "destructive" }), item("Off", { states: ["disabled"] }), item("More", { numbers: { submenu: 1 } }),
  ]), {
    marks: { check: row(112, 18, 24), mixed: row(154, 18, 24), arrow: row(280, 210, 24), icon: row(10, 40, 30) },
    words: { label: row(10, 74, 90), subtitle: [74, 84, 100, 18], destructive: row(196, 74, 90), disabled: row(238, 74, 90) },
  }),
  "menu-sections": menu(195.3333, [header("Section", "section-header"), item("One"), item("Two"), LINE, item("Three")], { words: { header: [24, 11, 100, 18] }, marks: { line: [10, 126, 230, 14] } }),
  "menu-icons": menu(206, inColumns(["icons"], [
    item("Image", { slots: BLOCK }), item("Tall", { slots: block(16, 24) }), item("Plain"), item("More", { slots: { ...BLOCK, subtitle: ["Second line"] }, numbers: { submenu: 1 } }),
  ])),
  "menu-checks": menu(188, inColumns(["states"], [
    item("Checked", { states: ["checked"] }), item("Off", { states: ["checked", "disabled"] }), item("Plain"), item("Delete", { variant: "destructive" }),
  ])),
  "menu-headers": menu(222, [
    item("Title", { variant: "title", numbers: { line: 1 } }), header("First", "section-header"), item("One"), LINE, header("Second", "section-header"), ...inColumns(["icons"], [item("Two", { slots: BLOCK })]),
  ], { marks: { line: [10, 34, 230, 10] } }),
  "menu-long": menu(180, [item("A title that is much longer than the menu is wide", { slots: { subtitle: ["And a second line that is longer than the menu, too"] } }), item("One")]),
  "menu-small": menu(114.6667, [side({ small: 1 }, Array(4).fill({ slots: BLOCK })), LINE, item("One")]),
  "menu-medium": menu(140, [side({ medium: 1 }, ["Copy", "Share", "Mark"].map((name) => ({ slots: { ...BLOCK, label: [name] } }))), LINE, item("One")], { words: { name: [30, 44, 34, 16] } }),
  "menu-palette": menu(116, [side({}, Array.from({ length: 5 }, (_, at) => ({ slots: block(16, 16), ...(at === 1 ? { states: ["checked"] } : {}) }))), item("One")], { marks: { swatch: [49, 5, 23, 44] } }),
  "edit-menu": {
    kind: "text-selection-toolbar", frame: { x: 103.6667, y: 415, width: 202.6667, height: 44 }, margin: 30, window: [100, -29], page: PAGE, slots: { content: ["Cut", "Copy", "Paste"] },
    points: { surface: [100, 6], "rim.0": [100, 0.17], "rim.1": [100, 0.5], "rim.2": [100, 0.83] }, marks: { line: [57, 8, 8, 28] }, words: { label: [16, 12, 34, 22] },
  },
};
