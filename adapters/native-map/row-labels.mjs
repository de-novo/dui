// A label that is a row of a list: its icon stands in a column of its own, and a symbol is drawn
// larger there than beside a text. `labels` in the rule of the list names the class of the
// pictures and what the list makes of a symbol.
const isPicture = (value, type) => value?.type === type && value.arguments?.systemName !== undefined;

/** The label with its symbol as the list draws it, and whether it has an icon at all. */
export function rowLabel(label, { type, style }) {
  const { systemImage, ...given } = label.arguments ?? {};
  const icon = systemImage === undefined ? given.icon : { type, arguments: { systemName: systemImage } };
  if (icon === undefined || icon === null) return { label, hasIcon: given.image !== undefined };
  const drawn = isPicture(icon, type) ? { ...icon, declares: [...Object.entries(style), ...(icon.declares ?? [])] } : icon;
  return { label: { ...label, arguments: { ...given, icon: drawn } }, hasIcon: true };
}
