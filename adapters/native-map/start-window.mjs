// The window that Android shows while an application starts: the icon of the theme in a circle at
// the middle and its branding picture near the bottom. `startWindow` of rules/input/content has the
// names of the attributes and the measures.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const dp = (value) => ({ kind: "length", value, unit: "px" });
const middle = [["display", "flex"], ["alignItems", "center"], ["justifyContent", "center"]];
const square = (length) => [["width", dp(length)], ["height", dp(length)], ["shrink", 0]];
const isClear = (color) => color == null || /^(#00[0-9a-f]{6}|#0[0-9a-f]{3}|.*[./]transparent|transparent)$/i.test(color);

/** The start window with its two pictures, where the theme names them. */
export function withStartWindow(rule, node) {
  if (!rule || !rule.types.includes(node.type)) return node;
  const { names, icon, branding } = rule;
  const args = node.arguments ?? {};
  const [picture, brand, plate, behind] = [names.icon, names.branding, names.plate, names.background].map((name) => own(args, name));
  const used = [names.icon, names.branding];
  const rest = Object.fromEntries(Object.entries(args).filter(([name]) => ![...used, names.plate, names.background].includes(name)));
  const image = (src, declares) => ({ type: rule.image, location: node.location, arguments: { src }, declares });
  const parts = [];
  const isBare = isClear(plate) || plate === behind;
  if (picture != null) {
    // An icon without a plate of another color is larger, and its picture reaches out of the circle.
    const length = isBare ? icon.size * icon.bare : icon.size;
    const fill = isBare ? [] : [["background", plate]];
    const circle = [["borderRadius", dp(length / 2)], ["overflowX", "hidden"], ["overflowY", "hidden"]];
    parts.push({ type: "icon", declares: [...square(length), ...middle, ...circle, ...fill], children: [image(picture, square(length * icon.picture))] });
  }
  if (brand != null) {
    const place = [["position", "absolute"], ["left", 0], ["right", 0], ["bottom", dp(branding.bottom)], ...middle];
    parts.push({ type: "branding", declares: place, children: [image(brand, [["width", dp(branding.width)], ["height", dp(branding.height)]])] });
  }
  const color = isClear(behind) ? [] : [["background", behind]];
  const whole = [["position", "relative"], ["width", "100%"], ["height", "100%"], ...middle, ...color];
  return { ...node, arguments: rest, declares: [...(node.declares ?? []), ...whole], children: [...parts, ...(node.children ?? [])] };
}
