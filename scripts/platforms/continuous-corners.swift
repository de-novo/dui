// The continuous corners of SwiftUI, as `Path` gives them. Run by tools/check/examples/motion/recorders.rs.
import QuartzCore
import SwiftUI

typealias Radii = [CGSize]

/// The corners from the top left one on, clockwise.
struct Case { let size: CGSize; let radii: Radii; let path: Path }

func even(_ width: CGFloat, _ height: CGFloat, _ across: CGFloat, _ down: CGFloat) -> Case {
  let (size, radius) = (CGSize(width: width, height: height), CGSize(width: across, height: down))
  let shape = RoundedRectangle(cornerSize: radius, style: .continuous)
  return Case(size: size, radii: Array(repeating: radius, count: 4), path: shape.path(in: CGRect(origin: .zero, size: size)))
}

func uneven(_ width: CGFloat, _ height: CGFloat, _ radii: [CGFloat]) -> Case {
  let size = CGSize(width: width, height: height)
  let shape = UnevenRoundedRectangle(topLeadingRadius: radii[0], bottomLeadingRadius: radii[3], bottomTrailingRadius: radii[2], topTrailingRadius: radii[1], style: .continuous)
  return Case(size: size, radii: radii.map { CGSize(width: $0, height: $0) }, path: shape.path(in: CGRect(origin: .zero, size: size)))
}

/// The cubic curves of a path, each as its start, its two handles and its end.
func curves(_ path: Path) -> [[CGPoint]] {
  var (found, at) = ([[CGPoint]](), CGPoint.zero)
  path.forEach { element in
    switch element {
    case .move(let to), .line(let to), .quadCurve(let to, _): at = to
    case .curve(let to, let first, let second):
      found.append([at, first, second, to])
      at = to
    case .closeSubpath: break
    }
  }
  return found
}

let cases = [even(1000, 1000, 100, 100), even(400, 300, 100, 100), even(280, 280, 100, 100), even(200, 200, 100, 100),
  even(180, 180, 100, 100), even(1000, 250, 100, 100), even(1000, 150, 100, 100), even(400, 400, 100, 50),
  uneven(1000, 1000, [100, 50, 0, 0]), uneven(200, 200, [100, 50, 20, 0]), uneven(200, 200, [150, 150, 0, 0]),
  uneven(120, 120, [100, 0, 0, 0])]

let rounded = { (value: CGFloat) in (Double(value) * 1000).rounded() / 1000 }
let found = cases.map { one -> [String: Any] in
  // SwiftUI goes from the bottom right corner on, clockwise.
  let all = curves(one.path)
  let flat = { (curve: [CGPoint]) in curve.flatMap { [rounded($0.x), rounded($0.y)] } }
  let isRound = { (corner: Int) in one.radii[corner].width > 0 }
  return ["size": [one.size.width, one.size.height].map(Double.init), "radii": one.radii.flatMap { [Double($0.width), Double($0.height)] },
    "topLeft": isRound(0) ? all[6..<9].map(flat) : [],
    // From the vertical side on, as the other one.
    "topRight": isRound(1) ? all[9..<12].reversed().map { flat($0.reversed()) } : []]
}
let facts: [String: Any] = ["cases": found, "expansion": Double(CALayer.cornerCurveExpansionFactor(.continuous))]
FileHandle.standardOutput.write(try! JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys]))
