// Where the pictures of the navigation bar of iOS are read (ios-panels-host/Bars.swift), in points
// from the corner of the bar, which starts under the status bar. The toolbar and the tab bar show
// nothing of what an application gives their ground, so they are not here.
const PAGE = { light: "#ffffff", dark: "#000000" };
const [RED, BLUE] = ["#ff0000", "#3366ff"];
/// The picture of the host: two halves next to each other.
const halves = (height) => [RED, BLUE].map((color) => ({ block: { color, width: 201, ...(height ? { height } : {}) } }));

const bar = (slots, more = {}) => ({
  kind: "navigation-bar", frame: { x: 0, y: 62, width: 402, height: 60 }, page: PAGE,
  slots: { title: ["Title"], leading: [{ kind: "toolbar-button", label: "Edit" }], ...slots },
  ...more,
});

export const BAR_PLACES = {
  "navigation-bar-opaque": bar({}, { numbers: { opaque: 1, line: 1 }, points: { line: [201, 54.17] } }),
  "navigation-bar-color": bar({ background: [{ cover: BLUE }] }),
  "navigation-bar-image": bar({ background: halves() }),
  "navigation-bar-line": bar({ line: [{ cover: RED }] }),
  "navigation-bar-shadow": bar({ shadow: halves(6) }),
};
