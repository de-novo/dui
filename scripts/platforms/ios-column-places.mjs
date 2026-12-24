// Where the pictures of the columns of an iPad are read (ios-panels-host/Columns.swift), in points
// from the corner of the split view, which starts under the status bar.
const PAGE = { light: "#ffffff", dark: "#000000" };
const FRAME = { x: 0, y: 32, width: 1032, height: 1344 };
const page = (title) => ({ kind: "navigation-bar", slots: { title: [title] } });

const split = (numbers = {}, { slots, ...more } = {}) => ({
  kind: "split-view", frame: FRAME, page: PAGE, ...(Object.keys(numbers).length ? { numbers } : {}),
  slots: { pane: [page("First")], content: [page("Page")], ...slots }, ...more,
});
const three = (numbers) => split(numbers, { slots: { supplementary: [page("Middle")] } });
const HIDDEN = { hiddenSidebar: 1 };

/// The bar of tabs, which stands over the page: the room of a navigation bar at the top.
const tab = (title, more) => ({ kind: "tab-bar-item", slots: { label: [title] }, ...more });
const PICTURE = [{ box: [20, 20] }];
const tabs = (items, more) => ({
  kind: "tab-bar", frame: { x: 0, y: 32, width: 1032, height: 60 }, page: PAGE, numbers: { "top-tabs": 1, "sidebar-button": 1 },
  slots: { content: [tab("One", { state: ["selected"] }), ...items] }, ...more,
});

export const COLUMN_PLACES = {
  columns: split({}, { points: { panel: [170, 700], "rim.0": [10.25, 700], "rim.1": [10.75, 700] }, marks: { toggle: [280, 8, 38, 30] } }),
  "columns-hidden": split(HIDDEN, { points: { disc: [16, 22] }, marks: { toggle: [16, 8, 32, 28] } }),
  "columns-over": split({ over: 1 }, { points: { panel: [170, 700], page: [700, 700] }, marks: { title: [494, 10, 42, 24] } }),
  "columns-end": split({ "end-sidebar": 1 }, { marks: { toggle: [714, 8, 38, 30] } }),
  "columns-plain": split({ "plain-sidebar": 1 }, { points: { line: [320.25, 700] }, marks: { toggle: [272, 8, 32, 28] } }),
  "columns-no-button": split({ "no-button": 1 }),
  "columns-hidden-no-button": split({ ...HIDDEN, "no-button": 1 }),
  "columns-three": three({}),
  "columns-three-one": three(HIDDEN),
  "columns-three-button": three({ ...HIDDEN, "expand-button": 1 }),
  "tabs-top": tabs([tab("Two"), tab("Three")], { points: { fill: [430, 4], "rim.0": [500, 0.25], "rim.1": [500, 0.75] } }),
  "tabs-top-sidebar": tabs([tab("Three")], { marks: { toggle: [430, 10, 32, 24] } }),
  "tabs-top-pinned": tabs([tab("Three"), { kind: "tab-bar-item", variant: "pinned", slots: { icon: PICTURE } }]),
};
