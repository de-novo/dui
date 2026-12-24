// The shapes that only the views and layers of UIKit take of a fact.
import UIKit

extension Given {
  func insets() throws -> UIEdgeInsets {
    let sides = try ["top", "left", "bottom", "right"].map { try maybe($0)?.number() ?? 0 }
    return UIEdgeInsets(top: sides[0], left: sides[1], bottom: sides[2], right: sides[3])
  }

  func transform() throws -> CATransform3D {
    let parts = try list().map { try Given($0).number() }
    guard parts.count == 16 else { throw HostError("not a matrix: \(value)") }
    return CATransform3D(
      m11: parts[0], m12: parts[1], m13: parts[2], m14: parts[3], m21: parts[4], m22: parts[5],
      m23: parts[6], m24: parts[7], m31: parts[8], m32: parts[9], m33: parts[10], m34: parts[11],
      m41: parts[12], m42: parts[13], m43: parts[14], m44: parts[15])
  }

  /// The commands M, L, H, V and Z of path data: the paths of the cases have no others.
  func path() throws -> UIBezierPath {
    let data = try part("data").text()
    let path = UIBezierPath()
    path.usesEvenOddFillRule = (try? part("fillType").text()) == "evenOdd"
    let scanner = Scanner(string: data)
    while !scanner.isAtEnd {
      guard let command = scanner.scanCharacter() else { break }
      let at = path.isEmpty ? .zero : path.currentPoint
      switch command {
      case "M": path.move(to: CGPoint(x: try next(scanner), y: try next(scanner)))
      case "L": path.addLine(to: CGPoint(x: try next(scanner), y: try next(scanner)))
      case "H": path.addLine(to: CGPoint(x: try next(scanner), y: at.y))
      case "V": path.addLine(to: CGPoint(x: at.x, y: try next(scanner)))
      case "Z": path.close()
      default: throw HostError("not a path command of the cases: \(command)")
      }
    }
    return path
  }

  private func next(_ scanner: Scanner) throws -> CGFloat {
    guard let number = scanner.scanDouble() else { throw HostError("a path command without its number: \(value)") }
    return CGFloat(number)
  }
}
