// The facts of a case as the toolkit takes them. A fact is `[input, value, unit]`, written as
// the converter takes it: a length is a number of points or `{ value, unit }`.
import UIKit

typealias Setter = (NSObject, Any) throws -> Void

struct Given {
  let value: Any

  init(_ value: Any) { self.value = value }

  /// A value that an argument wraps, such as `{ "value": 4, "unit": "dp" }`.
  private var plain: Any { (value as? [String: Any])?["value"] ?? value }

  func number() throws -> CGFloat {
    guard let number = plain as? NSNumber else { throw HostError("not a number: \(value)") }
    return CGFloat(truncating: number)
  }

  func text() throws -> String {
    guard let text = plain as? String else { throw HostError("not a text: \(value)") }
    return text
  }

  func list() throws -> [Any] {
    guard let list = plain as? [Any] else { throw HostError("not a list: \(value)") }
    return list
  }

  /// The part of this name, or of the names between the dots one after another.
  func part(_ name: String) throws -> Given {
    if (value as? [String: Any])?[name] == nil, let dot = name.firstIndex(of: ".") {
      return try part(String(name[..<dot])).part(String(name[name.index(after: dot)...]))
    }
    guard let part = (value as? [String: Any])?[name] else { throw HostError("no \(name): \(value)") }
    return Given(part)
  }

  /// A part that a case may leave out.
  func maybe(_ name: String) -> Given? { try? part(name) }

  /// The values of an argument by their names.
  var members: [String: Any]? { plain as? [String: Any] }

  /// Four numbers from 0 to 255 in sRGB.
  func color() throws -> UIColor {
    let parts = try list().map { try Given($0).number() / 255 }
    guard parts.count == 4 else { throw HostError("not a color: \(value)") }
    return UIColor(red: parts[0], green: parts[1], blue: parts[2], alpha: parts[3])
  }

  func rect() throws -> CGRect {
    let sides = try ["x", "y", "width", "height"].map { try part($0).number() }
    return CGRect(x: sides[0], y: sides[1], width: sides[2], height: sides[3])
  }

  func size() throws -> CGSize { CGSize(width: try part("width").number(), height: try part("height").number()) }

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

/// What a name of a case stands for in the toolkit.
func named<Name>(_ names: [String: Name], _ given: Given) throws -> Name {
  let text = given.value is NSNull ? "null" : try given.text()
  guard let name = names[text] else { throw HostError("the host has no \(text)") }
  return name
}
