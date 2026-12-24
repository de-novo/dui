// A case of value-cases/ as both hosts read it.
import Foundation

/// The trees of a run: `size` in points, and the scenes to draw.
struct Case: Decodable {
  let size: [CGFloat]
  let scenes: [String]?
  let root: Node
}

struct Node: Decodable {
  /// The name that constraints of the views beside it use.
  let id: String?
  let view: String
  let facts: [Fact]
  let text: String?
  let picture: String?
  let symbol: Symbol?
  let control: Control?
  let children: [Node]?
  /// The popover that the first view in this one opens.
  var popover: [Node]?
  /// Members of the view that are no style, such as the value of a slider.
  let values: [String: Value]?
  /// The size that the view has while its children are added, before it gets its own.
  let designed: [Double]?

  /// The values, each twice: a view cuts a value to the range that it has by then.
  var members: [(String, Any)] {
    let all = (values ?? [:]).map { ($0, $1.any) }
    return all + all
  }
}

/// A picture of SF Symbols, as filled as its value says.
struct Symbol: Decodable {
  let name: String
  let value: Double?
}

/// A control in one of the styles that SwiftUI has for its kind.
struct Control: Decodable {
  let kind: String
  let variant: String?
}

/// `[input, value, unit, { id, of }]`, the last two only as far as they are given.
struct Fact: Decodable {
  let input: String
  let value: Any
  /// The name of a constraint, or of the one that the fact sets a member of.
  let id: String?
  let of: String?

  init(input: String, value: Any, id: String?, of: String?) {
    (self.input, self.value, self.id, self.of) = (input, value, id, of)
  }

  init(from decoder: Decoder) throws {
    var list = try decoder.unkeyedContainer()
    input = try list.decode(String.self)
    value = try list.decode(Value.self).any
    _ = try? list.decodeNil()
    let more = list.isAtEnd ? nil : (try? list.decode(Value.self))?.any as? [String: Any]
    id = more?["id"] as? String
    of = more?["of"] as? String
  }
}

/// Any value of JSON.
struct Value: Decodable {
  let any: Any

  init(from decoder: Decoder) throws {
    let one = try decoder.singleValueContainer()
    if one.decodeNil() { any = NSNull() }
    else if let flag = try? one.decode(Bool.self) { any = NSNumber(value: flag) }
    else if let number = try? one.decode(Double.self) { any = NSNumber(value: number) }
    else if let text = try? one.decode(String.self) { any = text }
    else if let list = try? one.decode([Value].self) { any = list.map(\.any) }
    else { any = try one.decode([String: Value].self).mapValues(\.any) }
  }
}
