// A label that is a row of a list: its icon stands in a column of its own, and a symbol is drawn
// larger there than beside a text. `labels` in the rule of the list names the class of the
// pictures and what the list makes of a symbol.
const isPicture = (value, type) => value?.type === type && value.arguments?.systemName !== undefined;

const isColor = (value) => typeof value === "string" && /^#[0-9a-f]{6,8}$/i.test(value);

/** The color that a section or a row gives the symbols of its labels: a color by itself, or
 * one that the application prefers or fixes. `undefined` for a tint without a color of its own. */
export function tintColor(tint) {
  const color = tint?.type ? tint.arguments?._ : tint;
  return isColor(color) ? { kind: "color", value: color.toLowerCase() } : undefined;
}

/** The label with its symbol as the list draws it, and whether it has an icon at all. */
export function rowLabel(label, { type, style = {} }, color) {
  const { systemImage, ...given } = label.arguments ?? {};
  const icon = systemImage === undefined ? given.icon : { type, arguments: { systemName: systemImage } };
  if (icon === undefined || icon === null) return { label, hasIcon: given.image !== undefined };
  const drawn = isPicture(icon, type) ? { ...icon, declares: [...Object.entries(style), ...(color ? [["color", color]] : []), ...(icon.declares ?? [])] } : icon;
  return { label: { ...label, arguments: { ...given, icon: drawn } }, hasIcon: true };
}
