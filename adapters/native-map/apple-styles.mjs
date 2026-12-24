// The shape styles of SwiftUI that name a role and not a color: `.primary` to `.quinary`,
// `.foreground`, `.tint`, `.background`, `.fill` and their like. Which color a role has follows
// from what stands around the view: the nearest `foregroundStyle`, `tint` and `backgroundStyle`,
// and whether it lies on a prominent background. The names with their usual colors are the
// `values` of rules/input/native-surroundings.v1.json (measured with ImageRenderer and
// NSHostingView, macOS 26.5, over each of these surroundings in the light and the dark scheme).
import { Missing } from "./missing-fact.mjs";

/** What a level leaves of the opacity of a color: `.secondary` of it is half as strong. */
const SHARES = [1, 0.5, 0.25, 0.18, 0.18];
const LEVELS = ["primary", "secondary", "tertiary", "quaternary", "quinary"];

const isNode = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const lastName = (style) => (typeof style?.api === "string" ? style.api.split(".").at(-1) : undefined);

const thinned = (style, level) => (level === 0 ? style : { api: "SwiftUICore.ShapeStyle.opacity(_:)", args: { self: { value: style }, opacity: { value: SHARES[level] } } });

/** What the names of a platform say about a style: `{ level }` for `.secondary`, or nothing for
 * a color, of which `.green.secondary` is one too. */
const roleOf = (style, rule) => (isNode(style) && /ShapeStyle\.\w+$/.test(style.api) && !style.args?.self ? rule.only[lastName(style)] : undefined);

/** The styles of the nearest `foregroundStyle`, one for each level from the first on, or `null`
 * where the label colors of the platform show. */
function foregroundAround({ rule, around, fact }) {
  const given = around(rule.foreground, "the foreground style around the view");
  if (given === null) return null;
  const styles = Array.isArray(given) && !given.every(Number.isFinite) ? given : [given];
  if (styles.length > 1 && /foregroundStyle/.test(fact.path)) throw new Missing("What a level means on a view with several foreground styles around it is not measured");
  if (roleOf(styles[0], rule)?.foreground) throw new Missing("The foreground style around the view is that of a view further out");
  return styles;
}

const wordOf = (value) => lastName(value) ?? String(value).split(".").at(-1);

function labelColor({ rule, around }, level) {
  const prominence = wordOf(around(rule.prominence, "whether the background behind the view is prominent"));
  if (!["standard", "increased"].includes(prominence)) throw new Missing(`The background prominence ${prominence} is not known`);
  return prominence === "increased" ? rule.prominent[level] : { api: rule.labels[level] };
}

/** `.primary` to `.quinary` under what is around it. */
function leveled(context, level) {
  const styles = foregroundAround(context);
  // A level around the view changes `.foreground` and leaves what the levels count from.
  if (styles === null || roleOf(styles[0], context.rule)?.level !== undefined) return labelColor(context, level);
  if (wordOf(context.around.ifGiven(context.rule.prominence)) === "increased") throw new Missing("What a foreground style becomes on a prominent background is not measured");
  return styles.length > 1 ? styles[Math.min(level, styles.length - 1)] : thinned(styles[0], level);
}

function foreground(context) {
  const styles = foregroundAround(context);
  return styles === null ? labelColor(context, 0) : styles[0];
}

/** A role with colors of its own, which something around the view may replace. */
function usual({ rule, around }, name, level) {
  const { around: replacing, usual: colors, isClosed } = rule.only[name];
  const given = replacing ? around(replacing, `the ${name} style around the view`) : null;
  if (given !== null) return thinned(given, level);
  if (colors[level]) return { api: colors[level] };
  if (isClosed) throw new Missing(`The ${LEVELS[level]} level of ${name} is not measured`);
  return thinned({ api: colors[0] }, level);
}

/** The level of a style that the app names: `.green.secondary`, `.tint.tertiary`. */
function levelOf(context, style, level) {
  const role = roleOf(style, context.rule);
  if (role?.usual) return usual(context, lastName(style), level);
  if (role) return role.foreground ? thinned(foreground(context), level) : leveled(context, level);
  if (style?.api === context.rule.primary) return labelColor(context, level);
  if (style?.api === context.rule.secondary || style?.args?.self) throw new Missing("A level of a style that is one itself is not measured");
  return thinned(style, level);
}

export const appleChoices = {
  shapeStyle(context) {
    const { rule, name, args } = context;
    const role = rule.only[name];
    const receiver = args.self && (isNode(args.self) && "value" in args.self ? args.self.value : args.self);
    if (receiver) return levelOf(context, receiver, role.level);
    if (role.foreground) return foreground(context);
    return role.usual ? usual(context, name, 0) : leveled(context, role.level);
  },

  /** `Color.primary` and `Color.secondary`, which only a prominent background changes. */
  labelOnGround: ({ rule, around }) => (wordOf(around.ifGiven(rule.prominence)) === "increased" ? rule.prominent : { api: rule.usual }),

  /** The same names in another type or framework. */
  sameStyle: ({ rule, name, args }) => ({ api: `${rule.of}.${name}`, args }),
};
