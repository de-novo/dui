// Widgets that are another widget on some platforms, such as Flutter's `Radio.adaptive`, which
// is a CupertinoRadio on iOS and macOS: `themes.adaptive` of rules/input/content.v1.json. The
// theme around the widget names the platform.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

const without = (args, names) => Object.fromEntries(Object.entries(args).filter(([name]) => !names.includes(name)));

/** A size that another argument decides: `{ by, of, else }`. */
const sizeOf = (size, args) => own(size.of, lastName(args[size.by] ?? undefined)) ?? size.else;

/** The widget in the middle of a box of its own size. */
const boxed = (node, { width, height }, args) => ({
  type: "box",
  declares: [["width", width], ["height", sizeOf(height, args)], ["display", "flex"], ["alignItems", "center"], ["justifyContent", "center"]],
  children: [node],
  location: node.location,
});

/** The widget that a widget is in a theme: itself, or the one of the platform the theme names.
 * Arguments that only the other widget has mean nothing where it is not used. */
export function adapted({ by, platforms, types } = {}, node, theme) {
  const rule = own(types, node.type);
  const named = lastName(own(theme, by) ?? undefined);
  if (!rule || !named) return node;
  const args = node.arguments ?? {};
  if (!platforms.includes(named)) return { ...node, arguments: without(args, [rule.only]) };
  const taken = Object.entries(rule.takes).filter(([, from]) => args[from] !== undefined);
  const read = [...Object.values(rule.takes), ...(rule.box ? [rule.box.height.by] : [])];
  const unread = Object.keys(without(args, [...read, ...(rule.drops ?? [])]));
  const other = { ...node, type: rule.type, arguments: Object.fromEntries(taken.map(([name, from]) => [name, args[from]])), ...(unread.length ? { unread } : {}) };
  return rule.box ? boxed(other, rule.box, args) : other;
}
