// The colors of the `gtk` look, each as one picture or answer of the host shows it.
const SCHEMES = ["light", "dark"];
const measured = (light, dark, more = {}) => ({ light, dark, source: "measured", ...more });
/// The node of a title in the header of the tree.
const TREE_TITLE = 4;
const pair = (read) => measured(...SCHEMES.map(read));

const bytes = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const hex = (values) => `#${values.map((value) => Math.max(0, Math.min(255, Math.round(value))).toString(16).padStart(2, "0")).join("")}`;

/// Every graded fill and the case that shows it.
const GRADES = {
  raised: "button",
  moved: "button-hovered",
  suggested: "button-suggested",
  suggestedMoved: "button-suggested-hovered",
  destructive: "button-destructive",
  destructiveMoved: "button-destructive-hovered",
  check: "checkbox",
  checkMoved: "checkbox-hovered",
  checked: "radio-button-checked",
  checkedMoved: "radio-button-checked-hovered",
  header: "title-bar",
};

/// The three colors of a graded fill. The last pixel stands a quarter of a point above the
/// edge, so the color at the edge follows from it and the one a point above.
function grade(facts, name, id) {
  const fill = (at) => (scheme) => facts.probe(id, `column.fill.${at}`, scheme);
  const end = (scheme) => {
    const [low, last] = [fill(2)(scheme), fill(3)(scheme)].map(bytes);
    // Two neighbors within a step of a byte are one color.
    return hex(low.map((value, at) => (Math.abs(last[at] - value) <= 1 ? value : value + (last[at] - value) / 0.75)));
  };
  return { [name]: pair(fill(0)), [`${name}Low`]: pair(fill(2)), [`${name}End`]: pair(end) };
}

export function colorsOf(facts) {
  const seen = (id, name, ending = "") => pair((scheme) => facts.probe(id, name, `${scheme}${ending}`));
  const asked = (id, node, ending = "") => pair((scheme) => {
    const { scenes } = facts.case(id);
    return (scenes[`${scheme}${ending}`].colors ?? scenes.light.colors)[node];
  });
  const edge = (id, at = "column") => seen(id, `${at}.edge.0`);
  const flat = (id) => seen(id, "column.fill.1");
  return {
    text: asked("button", 1),
    viewText: asked("text-field", 1),
    dimText: asked("button-disabled", 1),
    inactiveDimText: asked("button-disabled", 1, "-inactive"),
    headText: asked("tree", TREE_TITLE),
    iconText: seen("search-field", "icons.0.color"),
    stepText: seen("number-field", "icons.1.color"),
    view: seen("text-area", "fill"),
    viewInactive: seen("list", "view", "-inactive"),
    dim: flat("button-disabled"),
    pressed: flat("button-pressed"),
    on: flat("toggle-button-checked"),
    onMoved: flat("toggle-button-checked-hovered"),
    onPressed: flat("toggle-button-checked-pressed"),
    onDim: flat("toggle-button-checked-disabled"),
    onInactive: seen("toggle-button-checked", "column.fill.1", "-inactive"),
    suggestedPressed: flat("button-suggested-pressed"),
    destructivePressed: flat("button-destructive-pressed"),
    checkPressed: flat("checkbox-pressed"),
    // The mark covers the middle.
    checkedPressed: seen("checkbox-checked-pressed", "column.fill.2"),
    flatMoved: seen("button-flat-hovered", "fill"),
    flatPressed: seen("button-flat-pressed", "fill"),
    ...Object.assign({}, ...Object.entries(GRADES).map(([name, id]) => grade(facts, name, id))),
    line: edge("button"),
    dimLine: edge("button-disabled"),
    suggestedLine: edge("button-suggested"),
    suggestedMovedLine: edge("button-suggested-hovered"),
    destructiveLine: edge("button-destructive"),
    destructiveMovedLine: edge("button-destructive-hovered"),
    checkLine: edge("checkbox"),
    checkedLine: edge("checkbox-checked"),
    accentLine: edge("switch-checked", "knobColumn"),
    headerLine: seen("title-bar", "line"),
    divider: seen("divider", "line"),
    menuDivider: seen("menu", "separator"),
    popoverLine: edge("menu"),
    headLine: seen("table", "headerLine"),
    keyLine: seen("keyboard-shortcuts-window-height-6", "keyLines.0.2"),
    keyFoot: seen("keyboard-shortcuts-window-height-6", "keyLines.2.2"),
    swatchLine: measured("#0000004d", "#1b1b1b"),
    swatchLight: measured("#0000001a", "#00000000"),
    pressShade: measured("#00000033", "#000000"),
    // GTK paints the selection of a label over its letters.
    nameSelected: measured("#3584e44d", "#15539ecc"),
    spoke: measured("#000000", "#000000"),
    accent: { ...seen("slider", "highlight"), author: "accentColor" },
    onAccent: asked("list-row-selected", 1),
    // The ring of a focused control, and that on a button that is filled with a color.
    ring: seen("button-flat-focused", "ring"),
    ringOnColor: measured("#ffffffcc", "#ffffff4d"),
    link: asked("link", 1),
    linkMoved: asked("link-hovered", 1),
    visited: asked("link-visited", 1),
    linkDim: asked("link-disabled", 1),
    errorText: asked("text-field-error", 1),
    success: seen("gauge-100", "fill"),
    trough: seen("slider", "trough"),
    gaugeTrough: seen("gauge-20", "track"),
    scrollTrough: seen("scrollbar", "trough"),
    thumb: seen("scrollbar", "thumb"),
    knobLine: measured("#b9b1a9", "#202020"),
    knobDimLine: measured("#d7d3d0", "#272727"),
    knobTop: measured("#f4f4f4", "#393939"),
    knobLow: measured("#e8e8e7", "#393939"),
    attention: seen("segmented-control-attention", "dot.color"),
    popover: seen("menu", "fill"),
    dialog: seen("alert-dialog-info", "fill"),
    message: seen("message-bar-info", "fill"),
    sidebar: seen("navigation-sidebar", "fill"),
    sidebarSelected: seen("navigation-sidebar", "selected"),
    tableSelected: seen("table", "selected"),
    tableSelectedInactive: seen("table", "selected", "-inactive"),
  };
}
