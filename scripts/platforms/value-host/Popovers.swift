// Presents a popover from a view of a case, as an application does with a background view of
// its own. Only an iPhone draws one in the window of the case: Mac Catalyst opens another.
import UIKit

/// Keeps a popover a popover on an iPhone.
private final class Always: NSObject, UIPopoverPresentationControllerDelegate {
  func adaptivePresentationStyle(for controller: UIPresentationController, traitCollection: UITraitCollection) -> UIModalPresentationStyle { .none }
}
private let always = Always()

private let directions: [String: UIPopoverArrowDirection] = ["up": .up, "down": .down, "left": .left, "right": .right]

private func insets(_ given: Given) throws -> UIEdgeInsets {
  let sides = try ["top", "left", "bottom", "right"].map { try given.part($0).number() }
  return UIEdgeInsets(top: sides[0], left: sides[1], bottom: sides[2], right: sides[3])
}

private func set(_ facts: [Fact], on content: UIViewController, _ popover: UIPopoverPresentationController) throws {
  for fact in facts {
    let given = Given(fact.value)
    switch fact.input {
    case "UIKit.UIViewController.preferredContentSize": content.preferredContentSize = try given.size()
    case "UIKit.UIPopoverPresentationController.permittedArrowDirections": popover.permittedArrowDirections = directions[try given.text()] ?? .any
    case "UIKit.UIPopoverPresentationController.popoverLayoutMargins": popover.popoverLayoutMargins = try insets(given)
    case "UIKit.UIPopoverPresentationController.canOverlapSourceViewRect": popover.canOverlapSourceViewRect = try given.number() != 0
    case "UIKit.UIPopoverBackgroundViewMethods.arrowBase()": PopoverBackground.base = try given.number()
    case "UIKit.UIPopoverBackgroundViewMethods.arrowHeight()": PopoverBackground.height = try given.number()
    case "UIKit.UIPopoverBackgroundViewMethods.contentViewInsets()": PopoverBackground.insets = try insets(given)
    case "UIKit.UIView.backgroundColor": PopoverBackground.fill = try given.color()
    default: throw HostError("a popover has no input \(fact.input)")
    }
  }
}

/// The window of a case with a popover: as large as the case, with the popover open.
func popoverWindow(_ one: Case, _ popover: Node, in scene: Scene) throws -> UIWindow {
  let window = UIWindow(frame: CGRect(x: 0, y: 0, width: one.size[0], height: one.size[1]))
  window.take(scene)
  let root = UIViewController()
  let ground = try viewOf(one.root)
  root.view.addSubview(ground)
  window.rootViewController = root
  window.isHidden = false
  window.layoutIfNeeded()
  let content = UIViewController()
  content.view = UIView()
  content.modalPresentationStyle = .popover
  guard let shown = content.popoverPresentationController else { throw HostError("no popover") }
  shown.delegate = always
  shown.sourceView = ground.subviews[0]
  shown.sourceRect = ground.subviews[0].bounds
  shown.popoverBackgroundViewClass = PopoverBackground.self
  try set(popover.facts, on: content, shown)
  root.present(content, animated: false)
  let end = Date().addingTimeInterval(5)
  while content.view.window == nil || content.isBeingPresented, Date() < end { RunLoop.current.run(until: Date().addingTimeInterval(0.02)) }
  guard content.view.window === window else { throw HostError("the popover is not in the window of the case") }
  window.layoutIfNeeded()
  return window
}

/// All that a window shows, with the margin of the other cases around it.
func pictureWithMargin(of window: UIWindow, scale: CGFloat) -> UIImage {
  let format = UIGraphicsImageRendererFormat()
  format.scale = scale
  format.preferredRange = .standard
  let around = CGRect(origin: .zero, size: window.bounds.insetBy(dx: -margin, dy: -margin).size)
  return UIGraphicsImageRenderer(bounds: around, format: format).image { _ in
    UIColor.systemBackground.resolvedColor(with: window.traitCollection).setFill()
    UIRectFill(around)
    _ = window.drawHierarchy(in: window.bounds.offsetBy(dx: margin, dy: margin), afterScreenUpdates: true)
  }
}
