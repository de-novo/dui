// The visual format language of Auto Layout, such as `H:|-12-[name(>=80@700)]-[price]-|`, as
// the constraints that it stands for.
//
// Facts: https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/AutolayoutPG/VisualFormatLanguage.html
// for the grammar. What each part makes was read from
// `NSLayoutConstraint.constraints(withVisualFormat:options:metrics:views:)` of UIKit 26 under
// Mac Catalyst and AppKit 26 on macOS 26.5.2:
// - The space `-` is 8 points between two views. Between a view and its superview it is the
//   layout margin of the superview in UIKit, and 20 points in AppKit.
// - An option that aligns ties each view to the next one.
// - `directionRightToLeft` starts at the right edge.

const AXES = {
  leading: ["leading", "trailing"],
  left: ["left", "right"],
  right: ["right", "left"],
  vertical: ["top", "bottom"],
};
const RELATIONS = { "==": "equal", "<=": "lessThanOrEqual", ">=": "greaterThanOrEqual" };
const PART = /^(\||\[([A-Za-z_]\w*)(?:\(([^()\]]*)\))?\])/;
const SPACE = /^(-(?:([\w.]+)-|\(([^()]*)\)-)?)?/;
const NUMBER = /^-?(?:\d+\.?\d*|\.\d+)$/;

class Unreadable extends Error {}
const number = (text, metrics) => {
  const found = NUMBER.test(text) ? Number(text) : metrics[text];
  if (!Number.isFinite(found)) throw new Unreadable(text);
  return found;
};

/** `>=50@700,<=90` as `{ relation, object, priority }`, whose object is a number or a name. */
const predicates = (text, metrics) =>
  text.split(",").map((one) => {
    const [, sign = "==", object, , priority] = /^\s*(==|<=|>=)?\s*(-?[\w.]+)\s*(@\s*(\w+))?\s*$/.exec(one) ?? [];
    if (object === undefined) throw new Unreadable(one);
    return { relation: RELATIONS[sign], object, priority: priority === undefined ? 1000 : number(priority, metrics) };
  });

/** The views and the spaces between them, in the order of the text. */
function parts(text, metrics) {
  const list = [];
  let rest = text.replace(/\s+/g, "");
  while (rest) {
    const [all, , name, size] = PART.exec(rest) ?? [];
    if (all === undefined) throw new Unreadable(rest);
    rest = rest.slice(all.length);
    const [space, given, plain, several] = SPACE.exec(rest);
    rest = rest.slice(space.length);
    const gap = given === undefined ? [] : plain || several ? predicates(plain ?? several, metrics) : "standard";
    list.push({ name: name ?? "|", size: size === undefined ? [] : predicates(size, metrics), gap: given === undefined ? "none" : gap });
  }
  return list;
}

/** The constraints of `format`, or nothing when a part of it cannot be read. */
export function visualConstraints({ format, options = [], metrics = {}, views = {} }, platform) {
  const [, axis = "H", text] = /^(?:([HV]):)?(.*)$/s.exec(format) ?? [];
  const direction = options.includes("directionRightToLeft") ? "right" : options.includes("directionLeftToRight") ? "left" : "leading";
  const [start, end] = AXES[axis === "V" ? "vertical" : direction];
  const item = (name) => views[name] ?? (name === "|" ? "superview" : `#${name}`);
  const side = (name, attribute) => ({ item: item(name), attribute });
  const make = (first, second, { relation = "equal", priority = 1000 }, constant) => ({ firstAnchor: first, relation, secondAnchor: second, constant, priority });

  // The space before `next`: measured onwards along the axis, whatever way it runs.
  const between = (before, next, rule, constant, margin) => {
    const edge = margin ? "Margin" : "";
    const near = side(before.name, before.name === "|" ? start + edge : end);
    const far = side(next.name, next.name === "|" ? end + edge : start);
    // The view that lies further along the axis comes first, and the superview at its end.
    return direction === "right" && axis !== "V" ? make(near, far, rule, constant) : make(far, near, rule, constant);
  };
  const spaces = (before, next) => {
    if (before.gap === "none") return [between(before, next, {}, 0)];
    if (before.gap !== "standard") return before.gap.map((rule) => between(before, next, rule, number(rule.object, metrics)));
    const outer = before.name === "|" || next.name === "|";
    if (!outer) return [between(before, next, {}, 8)];
    return [platform === "macOS" ? between(before, next, {}, 20) : between(before, next, {}, 0, true)];
  };
  const sizes = ({ name, size }) => {
    const own = side(name, axis === "V" ? "height" : "width");
    return size.map((rule) =>
      NUMBER.test(rule.object) || Object.hasOwn(metrics, rule.object)
        ? make(own, null, rule, number(rule.object, metrics))
        : make(own, side(rule.object, own.attribute), rule, 0),
    );
  };
  const aligned = options.filter((name) => name.startsWith("alignAll")).map((name) => name["alignAll".length].toLowerCase() + name.slice("alignAll".length + 1));
  try {
    const list = parts(text, metrics);
    const named = list.filter(({ name }) => name !== "|");
    if (!named.length || list.slice(1, -1).some(({ name }) => name === "|")) return;
    return [
      ...list.slice(1).flatMap((next, at) => spaces(list[at], next)),
      ...list.flatMap(sizes),
      ...named.slice(1).flatMap((next, at) => aligned.map((attribute) => make(side(named[at].name, attribute), side(next.name, attribute), {}, 0))),
    ];
  } catch (error) {
    if (error instanceof Unreadable) return;
    throw error;
  }
}
