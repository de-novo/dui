// The outlines of composed SwiftUI shapes, as their `path(in:)` gives them. Run by tools/check/examples/motion/recorders.rs.
import SwiftUI

let box = CGRect(x: 0, y: 0, width: 100, height: 60)
let round = RoundedRectangle(cornerRadius: 10, style: .circular)
let soft = RoundedRectangle(cornerRadius: 10)
let uneven = UnevenRoundedRectangle(topLeadingRadius: 10, bottomLeadingRadius: 0, bottomTrailingRadius: 20, topTrailingRadius: 5, style: .circular)
let slanted = CGAffineTransform(a: 1, b: 0.5, c: 0, d: 1, tx: 2, ty: 3)

/// The names are those of the cases in crates/dui-native-map/examples/platforms/apple_outlines.rs.
let shapes: [(String, any Shape)] = [
  ("rectangle", Rectangle()), ("circle", Circle()), ("ellipse", Ellipse()), ("capsule", Capsule()),
  ("round capsule", Capsule(style: .circular)), ("round corners", round), ("soft corners", soft),
  ("softer corners", RoundedRectangle(cornerRadius: 25)), ("corners without room", RoundedRectangle(cornerRadius: 40)),
  ("uneven corners", uneven), ("glass", DefaultGlassEffectShape()),
  ("rectangle inset", Rectangle().inset(by: 5)), ("circle inset", Circle().inset(by: 5)),
  ("ellipse inset", Ellipse().inset(by: 5)), ("capsule inset", Capsule().inset(by: 5)),
  ("round corners inset", round.inset(by: 4)), ("round corners inset past the radius", round.inset(by: 12)),
  ("round corners outset", round.inset(by: -4)), ("soft corners inset", soft.inset(by: 4)),
  ("uneven corners inset", uneven.inset(by: 6)), ("uneven corners outset", uneven.inset(by: -6)),
  ("inset twice", soft.inset(by: 2).inset(by: 3)),
  ("offset", round.offset(x: 3, y: 4)), ("offset by a size", round.offset(CGSize(width: 3, height: 4))),
  ("offset inset", Rectangle().offset(x: 3, y: 4).inset(by: 5)),
  ("rotation", Rectangle().rotation(.degrees(30))), ("rotation about a corner", Rectangle().rotation(.degrees(30), anchor: .topLeading)),
  ("rotation inset", Rectangle().rotation(.degrees(90)).inset(by: 5)),
  ("scale", soft.scale(0.5)), ("scale about a corner", Rectangle().scale(x: 0.5, y: 2, anchor: .topLeading)),
  ("transform", Rectangle().transform(slanted)),
  ("size", Circle().size(CGSize(width: 40, height: 20))), ("size in the middle", Rectangle().size(width: 40, height: 20, anchor: .center)),
  ("size at a corner", Rectangle().size(CGSize(width: 40, height: 20), anchor: .bottomTrailing)),
  ("scale of a size", Capsule().size(width: 40, height: 20).scale(2, anchor: .topLeading)),
]

func segments(_ path: Path) -> [[Any]] {
  let numbers = { (points: [CGPoint]) in points.flatMap { [$0.x, $0.y] }.map { (Double($0) * 1000).rounded() / 1000 } }
  var found = [[Any]]()
  path.forEach { element in
    switch element {
    case .move(let to): found.append(["move"] + numbers([to]))
    case .line(let to): found.append(["line"] + numbers([to]))
    case .quadCurve(let to, let handle): found.append(["quadratic"] + numbers([handle, to]))
    case .curve(let to, let first, let second): found.append(["cubic"] + numbers([first, second, to]))
    case .closeSubpath: found.append(["close"])
    }
  }
  return found
}

let cases = shapes.map { ["name": $0.0, "size": [100, 60], "path": segments($0.1.path(in: box))] as [String: Any] }
FileHandle.standardOutput.write(try! JSONSerialization.data(withJSONObject: ["cases": cases], options: [.sortedKeys]))
