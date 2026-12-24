// Where the pictures of the navigation bar of iOS are read (ios-panels-host/Bars.swift), in points
// from the corner of the bar, which starts under the status bar, and those of the tab bar. The toolbar
// and the tab bar show nothing of what an application gives their ground.
const PAGE = { light: "#ffffff", dark: "#000000" };
const [RED, BLUE] = ["#ff0000", "#3366ff"];
/// The picture of the host: two halves next to each other.
const halves = (height, width = 201) => [RED, BLUE].map((color) => ({ block: { color, width, ...(height ? { height } : {}) } }));
/// The picture in place of the arrow back.
const ARROW = halves(20, 6);
const HOME = (slots) => ({ kind: "back-button", slots: { label: ["Home"], ...slots } });

const bar = (slots, more = {}) => ({
  kind: "navigation-bar", frame: { x: 0, y: 62, width: 402, height: 60 }, page: PAGE,
  slots: { title: ["Title"], leading: [{ kind: "toolbar-button", label: "Edit" }], ...slots },
  ...more,
});

/// The tab bar over the bottom of the screen, and the picture of the host on each of its items.
const tab = (label, more) => ({ kind: "tab-bar-item", slots: { icon: [{ box: [20, 20] }], label: [label] }, ...more });
const tabs = (numbers) => ({
  kind: "tab-bar", frame: { x: 0, y: 791, width: 402, height: 72 }, page: PAGE, ...(numbers ? { numbers } : {}),
  slots: { content: [tab("One", { state: ["selected"] }), tab("Two"), tab("Three")] },
});

export const BAR_PLACES = {
  "tab-bar": { ...tabs(), points: { selected: [75, 31], chosen: [115, 24], item: [200, 24] }, marks: { "selected.end": [140, 36, 56, 2] } },
  "tab-bar-inline": tabs({ "inline-items": 1 }),
  "tab-bar-compact": tabs({ "compact-items": 1 }),
  "navigation-bar-opaque": bar({}, { numbers: { opaque: 1, line: 1 }, points: { line: [201, 54.17] } }),
  "navigation-bar-opaque-page": bar({}, { numbers: { opaque: 1, line: 1 }, page: { light: BLUE, dark: BLUE }, points: { line: [201, 54.17] } }),
  "navigation-bar-color": bar({ background: [{ cover: BLUE }] }, { points: { glass: [28, 36] } }),
  "navigation-bar-image": bar({ background: halves() }),
  "navigation-bar-line": bar({ line: [{ cover: RED }] }, { points: { glass: [28, 36] } }),
  "navigation-bar-shadow": bar({ shadow: halves(6) }),
  "navigation-bar-back": bar({ leading: [{ kind: "back-button", slots: { icon: ARROW } }] }),
  "navigation-bar-back-named": bar({ leading: [HOME()] }, { marks: { arrow: [24, 6, 24, 32] } }),
  "navigation-bar-back-named-image": bar({ leading: [HOME({ icon: ARROW })] }, { marks: { picture: [24, 8, 20, 28] } }),
  "navigation-bar-back-ground": bar({ leading: [HOME({ background: halves(30, 37.5) })] }),
  "navigation-bar-button-ground": bar({ leading: [{ kind: "toolbar-button", slots: { label: ["Edit"], background: halves(30, 20) } }] }),
};
