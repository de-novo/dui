// Popovers of UIKit with the background view of an application, which says how large the arrow
// is and draws it. UIKit places the popover beside the first view, inside the margins.
import { BLUE, dp, view } from "./given.mjs";

const POPOVER = "UIKit.UIPopoverPresentationController.";
const BACKGROUND = "UIKit.UIPopoverBackgroundViewMethods.";
const paint = (color) => ["UIKit.UIView.backgroundColor", color];
const sides = (top, left, bottom, right) => ({ top: dp(top), left: dp(left), bottom: dp(bottom), right: dp(right) });
const EVEN = sides(10, 10, 10, 10);

/// A popover that points at a view from one side. The view has no color: UIKit darkens the
/// colored content beside a popover, which no input states.
const pointing = (direction, source, { margins = EVEN, arrow = [30, 18], content = [120, 60] } = {}) => ({
  size: [300, 240],
  root: view("UIView", [0, 0, 300, 240], [], {
    children: [view("UIView", source)],
    popover: [
      {
        view: "UIView",
        facts: [
          paint(BLUE),
          ["UIKit.UIViewController.preferredContentSize", { width: dp(content[0]), height: dp(content[1]) }],
          [`${POPOVER}permittedArrowDirections`, direction],
          [`${POPOVER}popoverLayoutMargins`, margins],
          [`${POPOVER}canOverlapSourceViewRect`, true],
          [`${BACKGROUND}arrowBase()`, arrow[0], "dp"],
          [`${BACKGROUND}arrowHeight()`, arrow[1], "dp"],
          [`${BACKGROUND}contentViewInsets()`, sides(6, 6, 6, 6)],
        ],
      },
    ],
  }),
});

export const popovers = {
  "popover-up": pointing("up", [130, 40, 40, 20]),
  "popover-down": pointing("down", [130, 160, 40, 20]),
  "popover-left": pointing("left", [40, 100, 40, 20]),
  "popover-right": pointing("right", [220, 100, 40, 20]),
  "popover-arrow-small": pointing("up", [130, 40, 40, 20], { arrow: [20, 8] }),
  "popover-margin-left": pointing("up", [50, 40, 40, 20], { margins: sides(10, 40, 10, 10) }),
  "popover-margin-right": pointing("up", [210, 40, 40, 20], { margins: sides(10, 10, 10, 40) }),
  "popover-margin-top": pointing("left", [40, 50, 40, 20], { margins: sides(40, 10, 10, 10) }),
  "popover-margin-bottom": pointing("left", [40, 170, 40, 20], { margins: sides(10, 10, 40, 10) }),
};
