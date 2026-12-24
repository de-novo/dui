// Values of pictures in image views: the size of one of their pixels, the color of a template,
// and which of two pictures keeps its height.
import { BLUE, GREY, RED, dp, view } from "./given.mjs";

const paint = (color) => ["UIKit.UIView.backgroundColor", color];
const known = (value) => ({ value });
const tied = (own, item, attribute, c = 0) => [
  "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)",
  { self: known(`${own}Anchor`), anchor: known({ item, attribute: `${attribute}Anchor` }), c: dp(c) },
];
const image = (id, picture, facts) => ({ id, view: "UIImageView", picture, facts });
const place = (size, children) => ({ size, root: view("UIView", [0, 0, ...size], [paint(GREY)], { children }), exact: true });
const scale = (value) => ["UIKit.UIImage.scale", value];
const MODE = "UIKit.UIImage.renderingMode";

/// A picture as large as it is, at the start of the view around it.
const alone = (picture, facts, size = [112, 112]) => place(size, [image("picture", picture, [tied("leading", "superview", "leading", 8), tied("top", "superview", "top", 8), ...facts])]);

/// Two pictures of 30 points one under the other, in more height than they want, or less.
const keeps = (call, priority) => [`UIKit.UIView.set${call}Priority(_:for:)`, { priority: known(priority), axis: known("vertical") }];
const column = (height, first, second) =>
  place(
    [60, height],
    [
      image("upper", "blue", [scale(2), tied("leading", "superview", "leading", 8), tied("top", "superview", "top", 8), ...first]),
      image("lower", "red", [scale(2), tied("leading", "superview", "leading", 8), tied("top", "#upper", "bottom", 8), tied("bottom", "superview", "bottom", -8), ...second]),
    ],
  );

/// A picture whose edges are not what it is aligned by, with others placed by it.
const aligned = (insets, ...more) =>
  place(
    [100, 100],
    [
      image("outer", "mark", [scale(2), ["UIKit.UIImage.withAlignmentRectInsets(_:)", Object.fromEntries(Object.entries(insets).map(([side, by]) => [side, dp(by)]))], ...more, tied("leading", "superview", "leading", 16), tied("top", "superview", "top", 16)]),
      image("beside", "blue", [scale(2), tied("leading", "#outer", "trailing"), tied("top", "#outer", "top")]),
      image("below", "red", [scale(2), tied("leading", "#outer", "leading"), tied("top", "#outer", "bottom")]),
    ],
  );

export const images = {
  "image-aligned": aligned({ top: 4, left: 6, bottom: 2, right: 8 }),
  "image-aligned-sized": aligned({ top: 4, left: 6, bottom: 2, right: 8 }, ["UIKit.NSLayoutDimension.constraint(equalToConstant:)", { self: known("heightAnchor"), c: dp(24) }]),
  "image-scale": alone("stripes", [scale(2)]),
  "image-template": alone("mark", [scale(2), [MODE, "alwaysTemplate"], ["UIKit.UIImageView.tintColor", RED]], [56, 56]),
  "image-tinted": alone("mark", [scale(2), ["UIKit.UIImage.withTintColor(_:)", BLUE]], [56, 56]),
  "image-original": alone("mark", [scale(2), [MODE, "alwaysOriginal"]], [56, 56]),
  "constraint-hugs-height": column(120, [keeps("ContentHugging", 251)], []),
  "constraint-hugs-height-second": column(120, [], [keeps("ContentHugging", 251)]),
  "constraint-shrinks-height": column(72, [keeps("ContentCompressionResistance", 740)], []),
  "constraint-shrinks-height-second": column(72, [], [keeps("ContentCompressionResistance", 740)]),
};
