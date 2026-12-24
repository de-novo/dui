// The tooltip of a widget. It is no part of the picture until the application or the producer says
// that it shows; then it stands over the page beside the middle of its widget. `tooltips` of
// rules/input/content says which classes hold one and where the platform puts it.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const without = (given, names) => Object.fromEntries(Object.entries(given).filter(([name]) => !names.includes(name)));

/** The widget as it stands on the page: one whose tooltip does not show is the widget alone, and a
 * tooltip that another class has as an argument becomes the class that shows tooltips. */
export function withTooltip(node, { shown, text, holder, holders = {}, entries = [], worded = {}, names = {} } = {}) {
  if (!shown) return node;
  const { [shown]: isShown, ...args } = node.arguments ?? {};
  if (own(holders, node.type)) {
    const child = args.child;
    return child === undefined || isShown === true ? node : isNode(child) ? { ...child, environment: { ...node.environment, ...child.environment } } : child;
  }
  if (isShown === undefined || entries.includes(node.type)) return node;
  const word = own(args, text) ?? undefined;
  const bare = { ...node, arguments: without(args, [text]) };
  if (isShown !== true || (word === undefined && !own(worded, node.type))) return bare;
  const { location, environment } = node;
  return { type: holder, ...(location && { location }), ...(environment && { environment }), arguments: { ...(word === undefined ? { [names.of]: node.type } : { [names.message]: word }), [shown]: true, child: bare } };
}

/** The place of a tooltip `gap` away from the middle of its widget, centered on it. */
const placeOf = (isBelow, gap) => [
  ["position", "absolute"],
  [isBelow ? "top" : "bottom", "50%"],
  [isBelow ? "marginTop" : "marginBottom", gap],
  ["left", "50%"],
  ["width", 0],
  ["display", "flex"],
  ["justifyContent", "center"],
];

/** The widget of a tooltip that shows, with the tooltip over the page beside it. Answers the node
 * itself for a tooltip without a widget, which is the box with the text. */
export function besideTarget(node, { shown, holders = {}, names = {} } = {}) {
  const rule = own(holders, node.type);
  if (!rule) return node;
  const { child, [shown]: _, [names.offset]: gap = rule.offset, [names.below]: isBelow = true, [names.enabled]: isEnabled = true, ...args } = node.arguments ?? {};
  if (child === undefined) return node;
  if (isEnabled === false) return child;
  const { facts, ...target } = node;
  const built = rule.builder ? own(args, rule.builder) : { ...node, arguments: args };
  const box = built && { type: "overlay", declares: placeOf(isBelow, gap), children: [{ type: "content", declares: [["shrink", 0]], children: [built].flat() }] };
  const open = rule.builder ? { ...without(args, [rule.builder]), ...(built === undefined && { [rule.builder]: null }) } : {};
  return { ...target, ...(rule.builder && facts ? { facts } : {}), type: rule.builder ? node.type : "tooltip target", arguments: open, declares: [["position", "relative"]], children: [child, ...(box ? [box] : [])] };
}
