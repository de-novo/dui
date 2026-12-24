// Items that snap to a point (`UISnapBehavior`). The item is no view, so that UIKit does not round
// its place to pixels.
import UIKit

private final class Item: NSObject, UIDynamicItem {
  var center = CGPoint(x: 1000, y: 1000)
  var bounds: CGRect
  var transform = CGAffineTransform.identity
  let collisionBoundsType: UIDynamicItemCollisionBoundsType
  /// A triangle, whose middle is not that of the item.
  let collisionBoundingPath = UIBezierPath()

  init(_ size: CGSize, _ kind: UIDynamicItemCollisionBoundsType) {
    (bounds, collisionBoundsType) = (CGRect(origin: .zero, size: size), kind)
    collisionBoundingPath.move(to: CGPoint(x: -size.width / 2, y: -size.height / 2))
    collisionBoundingPath.addLine(to: CGPoint(x: size.width / 2, y: size.height / 2))
    collisionBoundingPath.addLine(to: CGPoint(x: -size.width / 2, y: size.height / 2))
    collisionBoundingPath.close()
  }
}

private struct Case {
  var size = CGSize(width: 100, height: 100)
  var move = CGPoint(x: 200, y: 0)
  var damping: CGFloat?
  var turns = true
  var density: CGFloat = 1
  var kind = UIDynamicItemCollisionBoundsType.rectangle
}

private let cases = [
  Case(), Case(damping: 0), Case(damping: 0.25), Case(damping: 1), Case(turns: false), Case(damping: 1, turns: false),
  Case(move: CGPoint(x: 10, y: 0)), Case(move: CGPoint(x: 50, y: 0), turns: false), Case(move: CGPoint(x: 800, y: 0)),
  Case(move: CGPoint(x: 0, y: -200)), Case(move: CGPoint(x: 200, y: 200)), Case(move: CGPoint(x: 200, y: 300)), Case(move: CGPoint(x: -200, y: 200)),
  Case(size: CGSize(width: 50, height: 50)), Case(size: CGSize(width: 200, height: 60)), Case(size: CGSize(width: 60, height: 200)),
  Case(density: 4), Case(kind: .ellipse), Case(size: CGSize(width: 200, height: 60), kind: .ellipse), Case(size: CGSize(width: 90, height: 60), kind: .path),
]

@MainActor func snaps() async {
  let view = UIView(frame: CGRect(x: 0, y: 0, width: 2000, height: 2000))
  var places = Array(repeating: [[Double]](), count: cases.count)
  let animators = cases.enumerated().map { index, given in
    let item = Item(given.size, given.kind)
    let animator = UIDynamicAnimator(referenceView: view)
    let snap = UISnapBehavior(item: item, snapTo: CGPoint(x: 1000 + given.move.x, y: 1000 + given.move.y))
    if let damping = given.damping { snap.damping = damping }
    let matter = UIDynamicItemBehavior(items: [item])
    (matter.allowsRotation, matter.density) = (given.turns, given.density)
    snap.action = { [unowned animator] in
      let turn = atan2(item.transform.b, item.transform.a) * 180 / .pi
      places[index].append([(Double(animator.elapsedTime) * 120).rounded()] + [item.center.x - 1000, item.center.y - 1000, turn].map(rounded))
    }
    [matter, snap].forEach(animator.addBehavior)
    return animator
  }
  await pause(3)
  withExtendedLifetime(animators) {}
  Record.shared.write("snaps", zip(cases, places).map { given, places -> Facts in
    ["size": [given.size.width, given.size.height], "move": [given.move.x, given.move.y], "damping": given.damping as Any? ?? NSNull(), "turns": given.turns, "density": given.density, "kind": given.kind.rawValue, "places": places]
  })
}
