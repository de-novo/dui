// The facts of a case as the toolkit takes them. A fact is `[input, value, unit]`, written as
// the converter takes it: a length is a number of points or `{ value, unit }`.
#if canImport(UIKit)
  import UIKit
  typealias NativeColor = UIColor
#else
  import AppKit
  typealias NativeColor = NSColor
#endif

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
  func color() throws -> NativeColor {
    let parts = try list().map { try Given($0).number() / 255 }
    guard parts.count == 4 else { throw HostError("not a color: \(value)") }
    #if canImport(UIKit)
      return UIColor(red: parts[0], green: parts[1], blue: parts[2], alpha: parts[3])
    #else
      return NSColor(srgbRed: parts[0], green: parts[1], blue: parts[2], alpha: parts[3])
    #endif
  }

  func rect() throws -> CGRect {
    let sides = try ["x", "y", "width", "height"].map { try part($0).number() }
    return CGRect(x: sides[0], y: sides[1], width: sides[2], height: sides[3])
  }

  func size() throws -> CGSize { CGSize(width: try part("width").number(), height: try part("height").number()) }
}

/// What a name of a case stands for in the toolkit.
func named<Name>(_ names: [String: Name], _ given: Given) throws -> Name {
  let text = given.value is NSNull ? "null" : try given.text()
  guard let name = names[text] else { throw HostError("the host has no \(text)") }
  return name
}
