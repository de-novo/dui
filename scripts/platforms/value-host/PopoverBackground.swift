import UIKit

/// The background view of the application: it fills its box and a plain triangle for the
/// arrow. UIKit says where the arrow is and asks the class for its size.
final class PopoverBackground: UIPopoverBackgroundView {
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
