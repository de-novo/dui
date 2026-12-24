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

export const COLUMN_PLACES = {
  columns: split({}, { points: { panel: [170, 700], "rim.0": [10.25, 700], "rim.1": [10.75, 700] }, marks: { toggle: [280, 8, 38, 30] } }),
  "columns-hidden": split(HIDDEN, { points: { disc: [16, 22] }, marks: { toggle: [16, 8, 32, 28] } }),
  "columns-over": split({ over: 1 }, { points: { panel: [170, 700], page: [700, 700] } }),
  "columns-end": split({ "end-sidebar": 1 }, { marks: { toggle: [714, 8, 38, 30] } }),
  "columns-plain": split({ "plain-sidebar": 1 }, { points: { line: [320.25, 700] }, marks: { toggle: [272, 8, 32, 28] } }),
  "columns-no-button": split({ "no-button": 1 }),
  "columns-hidden-no-button": split({ ...HIDDEN, "no-button": 1 }),
  "columns-three": three({}),
  "columns-three-one": three(HIDDEN),
  "columns-three-button": three({ ...HIDDEN, "expand-button": 1 }),
};
