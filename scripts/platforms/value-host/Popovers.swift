// Presents a popover from a view of a case, as an application does with a background view of
// its own. Only an iPhone draws one in the window of the case: Mac Catalyst opens another.
import UIKit

/// The background view of the application: it fills its box and a plain triangle for the
/// arrow. UIKit says where the arrow is and asks the class for its size.
private final class Background: UIPopoverBackgroundView {
  static var fill = UIColor.clear
  static var base: CGFloat = 0
  static var height: CGFloat = 0
  static var insets = UIEdgeInsets.zero
  private var offset: CGFloat = 0
  private var direction = UIPopoverArrowDirection.up

  override var arrowOffset: CGFloat { get { offset } set { offset = newValue; setNeedsDisplay() } }
  override var arrowDirection: UIPopoverArrowDirection { get { direction } set { direction = newValue; setNeedsDisplay() } }
  override class func arrowBase() -> CGFloat { base }
  override class func arrowHeight() -> CGFloat { height }
  override class func contentViewInsets() -> UIEdgeInsets { insets }

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
    contentMode = .redraw
  }

  required init?(coder: NSCoder) { nil }

  /// UIKit gives the view a shadow that no input states, so the application takes it off.
  override func layoutSubviews() {
    super.layoutSubviews()
    layer.shadowOpacity = 0
  }

  override func draw(_ rect: CGRect) {
    let (box, side) = bounds.divided(direction, by: Self.height)
    Self.fill.setFill()
    UIRectFill(box)
    let along = direction == .up || direction == .down
    let middle = CGPoint(x: side.midX + (along ? offset : 0), y: side.midY + (along ? 0 : offset))
    let half = Self.base / 2
    // The base lies on the box and the tip on the edge of the view.
    let base = direction == .up ? side.maxY : direction == .down ? side.minY : direction == .left ? side.maxX : side.minX
    let tip = direction == .up ? side.minY : direction == .down ? side.maxY : direction == .left ? side.minX : side.maxX
    let arrow = UIBezierPath()
    let points = along
      ? [CGPoint(x: middle.x - half, y: base), CGPoint(x: middle.x + half, y: base), CGPoint(x: middle.x, y: tip)]
      : [CGPoint(x: base, y: middle.y - half), CGPoint(x: base, y: middle.y + half), CGPoint(x: tip, y: middle.y)]
    arrow.move(to: points[0])
    for point in points.dropFirst() { arrow.addLine(to: point) }
    arrow.close()
    arrow.fill()
  }
}

extension CGRect {
  /// The box of a popover and the strip of its arrow.
  fileprivate func divided(_ direction: UIPopoverArrowDirection, by height: CGFloat) -> (box: CGRect, side: CGRect) {
    let edge: CGRectEdge = direction == .up ? .minYEdge : direction == .down ? .maxYEdge : direction == .left ? .minXEdge : .maxXEdge
    let (side, box) = divided(atDistance: height, from: edge)
    return (box, side)
  }
}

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
    case "UIKit.UIPopoverBackgroundViewMethods.arrowBase()": Background.base = try given.number()
    case "UIKit.UIPopoverBackgroundViewMethods.arrowHeight()": Background.height = try given.number()
    case "UIKit.UIPopoverBackgroundViewMethods.contentViewInsets()": Background.insets = try insets(given)
    case "UIKit.UIView.backgroundColor": Background.fill = try given.color()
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
  shown.popoverBackgroundViewClass = Background.self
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
