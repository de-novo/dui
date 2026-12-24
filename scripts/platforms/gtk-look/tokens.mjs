// The colors of the `adwaita` look: those the pictures of the GTK host show, and those of the
// libadwaita documentation that a control only shows mixed with another color, which the
// builders check against the pictures.
const measured = (light, dark) => ({ light, dark, source: "measured" });
const documented = (light, dark = light) => ({ light, dark, source: "variables" });

/// The color of a link inside a text, which is as transparent as the text around it.
const faded = (link, text) => measured(...["light", "dark"].map((scheme) => link[scheme] + text[scheme].slice(7)));

export function colorsOf(facts) {
  const seen = (id, name, ending = "") => measured(...["light", "dark"].map((scheme) => facts.case(id).scenes[`${scheme}${ending}`].measured[name]));
  const asked = (id, node) => measured(...["light", "dark"].map((scheme) => {
    const { colors } = facts.case(id).scenes[scheme];
    return (colors ?? facts.case(id).scenes.light.colors)[node];
  }));
  return {
    text: asked("button", 1),
    view: seen("text-area", "fill"),
    border: seen("divider", "line"),
    accent: { ...seen("slider", "highlight"), author: "accentColor" },
    onAccent: asked("button-suggested", 1),
    accentText: asked("link", 1),
    accentTextHovered: asked("link-hovered", 1),
    visited: asked("link-visited", 1),
    errorText: asked("button-destructive", 1),
    error: documented("#e01b24", "#c01c28"),
    success: seen("gauge-100", "fill"),
    warning: documented("#e5a50a", "#cd9309"),
    header: seen("title-bar", "fill"),
    headerInactive: seen("title-bar", "fill", "-inactive"),
    headerLine: documented("#0000061f", "#0000065c"),
    shade: documented("#00000612", "#00000640"),
    popover: seen("menu", "fill"),
    dialog: seen("alert-dialog-info", "fill"),
    sidebar: documented("#ebebed", "#2e2e32"),
    knob: seen("slider", "knob"),
    // GTK paints the selection of a label over its letters.
    nameSelected: measured("#3584e44d", "#3584e44d"),
    linkInText: faded(asked("link", 1), asked("button", 1)),
    // The wheel in a cell of a tree view is black in both schemes.
    spoke: measured("#000000cc", "#000000"),
  };
}
