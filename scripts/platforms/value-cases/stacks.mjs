// Values that say how views share their space and follow the view around them.
import { BLUE, GREEN, dp, view } from "./given.mjs";

const VIEW = "SwiftUICore.View";
const fact = ([path, value]) => [`${VIEW}.${path}`, value];
const known = (value) => ({ value });
/// Mac Catalyst sets the system font wider than the Mac below 20 points: a title has 28.
const TITLE = ["font(_:)", { api: "SwiftUICore.Font.title" }];
const INK = ["foregroundStyle(_:)", { "style.color": known(BLUE) }];

/// A row of labels on one line each, in less room than they want together. Of two views with
/// the same priority SwiftUI serves the least flexible first; with priorities, the highest.
const row = (width, labels) => ({
  size: [width, 40],
  root: view("SwiftUI", [0, 0, width, 40], [], {
    children: [
      {
        view: "HStack",
        facts: [["SwiftUICore.HStack.init(alignment:spacing:content:)", { alignment: known("center"), spacing: dp(8) }]],
        children: labels.map(([text, priority]) => ({ view: "Text", text, facts: [TITLE, INK, ["lineLimit(_:)", 1], ...(priority ? [["layoutPriority(_:)", priority]] : [])].map(fact) })),
      },
    ],
  }),
});

const uikit = (call, args) => ({ configuration: { value: { api: "UIKit.UICornerConfiguration.corners(radius:)", args: { radius: { value: { api: `UIKit.UICornerRadius.${call}`, args } } } } } });
const corners = (call, args) => ["UIKit.UIView.cornerConfiguration", uikit(call, args)];
const paint = (color) => ["UIKit.UIView.backgroundColor", color];

/// A view with corners of its own around one whose corners follow them.
const nested = (frame, minimum) => ({
  size: [96, 80],
  root: view("UIView", [4, 4, 88, 72], [paint(BLUE), corners("fixed(_:)", { radius: dp(24) })], {
    children: [view("UIView", frame, [paint(GREEN), corners("containerConcentric(minimum:)", { minimum: dp(minimum) })])],
  }),
});

export const stacks = {
  "space-first": row(280, [["Harbour lights", 1], ["Another label"]]),
  "space-second": row(280, [["Harbour lights"], ["Another label", 1]]),
  "space-ranks": row(290, [["A first label"], ["Lantern", 2], ["Bridge", 1]]),
  "corners-even": nested([8, 8, 72, 56], 0),
  "corners-uneven": nested([16, 8, 64, 48], 0),
  "corners-least": nested([20, 20, 48, 32], 6),
};
