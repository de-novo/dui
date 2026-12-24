// Views that Auto Layout places: edges, sizes and baselines tied to other views, and how
// strongly a view keeps to the size of its content.
import { BLUE, GREEN, GREY, RED, WHITE, dp, view } from "./given.mjs";

const paint = (color) => ["UIKit.UIView.backgroundColor", color];
const known = (value) => ({ value });
/// `own` attribute of the view, tied to `[item, attribute, constant, priority]`.
const tied = (relation) => (own, item, attribute, c = 0, priority) => [
  `UIKit.NSLayoutAnchor.constraint(${relation}:constant:)`,
  { self: known(`${own}Anchor`), anchor: known({ item, attribute: `${attribute}Anchor` }), c: dp(c), ...(priority ? { priority: known(priority) } : {}) },
];
const [equal, most, least] = ["equalTo", "lessThanOrEqualTo", "greaterThanOrEqualTo"].map(tied);
const times = (own, item, attribute, m, c = 0) => [
  "UIKit.NSLayoutDimension.constraint(equalTo:multiplier:constant:)",
  { self: known(`${own}Anchor`), anchor: known({ item, attribute: `${attribute}Anchor` }), m: known(m), c: dp(c) },
];
const made = (view1, attr1, view2, attr2, multiplier, c, priority) => [
  "UIKit.NSLayoutConstraint.init(item:attribute:relatedBy:toItem:attribute:multiplier:constant:)",
  { view1: known(view1), attr1: known(attr1), relation: known("equal"), view2: known(view2), attr2: known(attr2), multiplier: known(multiplier), c: dp(c), ...(priority ? { priority: known(priority) } : {}) },
];

const box = (id, color, facts) => ({ id, view: "UIView", facts: [paint(color), ...facts] });
const label = (id, text, size, facts) => ({
  id,
  view: "UILabel",
  text,
  facts: [["UIKit.UILabel.font", { pointSize: dp(size), familyName: known("Helvetica Neue") }], ["UIKit.UILabel.textColor", WHITE], ["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false], ...facts],
});
const place = (size, children) => ({ size, root: view("UIView", [0, 0, ...size], [paint(GREY)], { children }) });
const lines = (count) => ["UIKit.UILabel.numberOfLines", count];
const keeps = (call, priority) => [`UIKit.UIView.set${call}Priority(_:for:)`, { priority: known(priority), axis: known("horizontal") }];
const above = (id, below, top) => [equal("leading", "superview", "leading", 8), equal("top", ...(below ? [below, "bottom", top] : ["superview", "top", 8]))];

// Mac Catalyst puts the origin of a frame on a whole point at any scale, and rounds only its
// size to device pixels. A text of one line is a half point more than a whole number wide here, so the distances after one
// end on a half point.
/// Two labels in a row that has more room, or less, than they want.
const row = (width, first, second) =>
  place(
    [width, 40],
    [
      label("name", "Harbour", 20, [paint(BLUE), lines(1), equal("leading", "superview", "leading", 8), equal("top", "superview", "top", 8), ...first]),
      label("price", "Harbour", 20, [paint(GREEN), lines(1), equal("leading", "#name", "trailing", 7.5), equal("trailing", "superview", "trailing", -8.5), equal("top", "#name", "top"), ...second]),
    ],
  );

const VISUAL = "UIKit.NSLayoutConstraint.constraints(withVisualFormat:options:metrics:views:)";
const formats = (views, ...lines) =>
  lines.map(([format, ...opts]) => [VISUAL, { format: known(format), opts: known(opts), metrics: known({ gap: 10 }), views: known(Object.fromEntries(views.map((name) => [name, `#${name}`]))) }]);

/// A view with a frame in a parent that gets another size after it was put there.
const masked = (color, frame, ...mask) => view("UIView", frame, [paint(color), ["UIKit.UIView.autoresizingMask", mask]]);
const resized = (designed, size) => ({
  size,
  root: {
    ...view("UIView", [0, 0, ...size], [paint(GREY)], {
      children: [masked(BLUE, [10, 10, 30, 20], "flexibleWidth", "flexibleBottomMargin"), masked(GREEN, [50, 10, 40, 20], "flexibleLeftMargin", "flexibleHeight"), masked(RED, [20, 40, 60, 10], "flexibleLeftMargin", "flexibleRightMargin", "flexibleTopMargin")],
    }),
    designed,
  },
});

const LONG = "The harbour lights go out one after another";

export const constraints = {
  "constraint-edges": place([120, 80], [box("inner", BLUE, [equal("leading", "superview", "leading", 10), equal("trailing", "superview", "trailing", -20), equal("top", "superview", "top", 6), equal("bottom", "superview", "bottom", -14)])]),
  "constraint-shares": place(
    [160, 60],
    [
      box("one", BLUE, [equal("leading", "superview", "leading", 8), equal("top", "superview", "top", 8), equal("bottom", "superview", "bottom", -8)]),
      box("two", GREEN, [equal("leading", "#one", "trailing", 8), equal("trailing", "superview", "trailing", -8), equal("top", "#one", "top"), times("width", "#one", "width", 2), times("height", "self", "width", 0.25, 4)]),
    ],
  ),
  "constraint-limits": place(
    [160, 60],
    [
      box("one", BLUE, [equal("centerX", "superview", "centerX"), equal("top", "superview", "top", 8), equal("height", "superview", "height", -44), most("width", "superview", "width", -100), made("self", "width", null, "notAnAttribute", 1, 140, 750)]),
      box("two", RED, [least("leading", "#one", "leading", 10), equal("leading", "superview", "leading", 0, "defaultLow"), equal("trailing", "superview", "trailing", -4), equal("top", "#one", "bottom", 8), made("superview", "bottom", "self", "bottom", 1, 8)]),
    ],
  ),
  "constraint-hugging": row(240, [keeps("ContentHugging", 252)], [keeps("ContentHugging", 251)]),
  "constraint-hugging-last": row(240, [keeps("ContentHugging", 251)], [keeps("ContentHugging", 252)]),
  "constraint-resistance": row(140, [keeps("ContentCompressionResistance", 751)], [keeps("ContentCompressionResistance", 749)]),
  "constraint-resistance-last": row(140, [keeps("ContentCompressionResistance", 749)], [keeps("ContentCompressionResistance", 751)]),
  "constraint-formats": {
    size: [160, 80],
    root: view("UIView", [0, 0, 160, 80], [paint(GREY), ...formats(["one", "two", "three"], ["H:|-gap-[one(>=30,==40@700)]-[two(one)]-4-[three]-gap-|", "alignAllTop", "alignAllBottom"], ["V:|-8-[one(gap)]-(>=20)-|"], ["V:[one(30@900)]"])], {
      children: [box("one", BLUE, []), box("two", GREEN, []), box("three", RED, [])],
    }),
  },
  "constraint-mask-grown": resized([100, 60], [170, 90]),
  "constraint-mask-shrunk": resized([100, 60], [86, 54]),
  "constraint-wrapped": place(
    [180, 100],
    [
      label("name", LONG, 17, [paint(BLUE), lines(0), ...above("name"), equal("trailing", "superview", "trailing", -30)]),
      box("rule", RED, [...above("rule", "#name", 6), equal("trailing", "#name", "trailing"), equal("bottom", "superview", "bottom", -4)]),
    ],
  ),
  "constraint-baseline": place(
    [180, 60],
    [
      label("name", "Harbour", 24, [paint(BLUE), lines(1), ...above("name"), equal("trailing", "superview", "leading", 96)]),
      label("note", "Lantern", 17, [paint(GREEN), lines(1), equal("leading", "#name", "trailing", 8), equal("firstBaseline", "#name", "firstBaseline")]),
    ],
  ),
  "constraint-last-baseline": place(
    [180, 80],
    [
      label("name", "Harbour lights", 24, [paint(BLUE), lines(0), ...above("name"), equal("trailing", "superview", "leading", 96)]),
      label("note", "Lantern", 17, [paint(GREEN), lines(1), equal("leading", "#name", "trailing", 8), equal("lastBaseline", "#name", "lastBaseline")]),
    ],
  ),
};
