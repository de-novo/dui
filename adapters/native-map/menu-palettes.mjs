// The items of a palette, a menu whose items stand beside each other in one row. AppKit makes them
// from a list of colors: each is a disc of its color, or the template picture in it.
const isColor = (value) => typeof value === "string" && /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value);

export const paletteActions = {
  swatches(found, colors, { rule, given }) {
    if (!Array.isArray(colors) || !colors.length || !colors.every(isColor)) return false;
    const picture = given[rule.picture];
    const items = colors.map((color) => ({
      control: { kind: "menu-swatch" },
      declares: [["accentColor", { kind: "color", value: color.toLowerCase() }]],
      ...(picture ? { slots: { icon: [picture] } } : {}),
    }));
    (found.slots[rule.swatches] ??= []).push(...items);
  },
};
