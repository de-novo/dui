// Builds the tree of a case from the toolkit's own objects.
import UIKit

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
  /// The size that the view has while its children are added, before it gets its own.
  let designed: [Double]?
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

private let setters = [layerSetters, viewSetters, textSetters, symbolSetters].reduce(into: [String: Setter]()) { $0.merge($1) { _, new in new } }

func set(_ facts: [Fact], on object: NSObject) throws {
  for fact in facts {
    guard let setter = setters[fact.input] else { throw HostError("the host has no input \(fact.input)") }
    try setter(object, fact.value)
  }
}

func layerOf(_ node: Node) throws -> CALayer {
  guard let type = NSClassFromString(node.view) as? CALayer.Type else { throw HostError("no layer \(node.view)") }
  let layer = type.init()
  // A layer of its own animates nothing here: its values are read at once.
  layer.actions = ["contents": NSNull()]
  if let picture = node.picture { layer.contents = try pictureNamed(picture).cgImage }
  try set(node.facts, on: layer)
  for child in node.children ?? [] { layer.addSublayer(try layerOf(child)) }
  return layer
}

func viewOf(_ node: Node) throws -> UIView {
  if node.view.hasPrefix("CA") {
    let view = UIView()
    view.layer.addSublayer(try layerOf(node))
    return view
  }
  if node.view == "SwiftUI" { return try swiftView(node) }
  if let symbol = node.symbol { return try symbolView(node, symbol) }
  if let text = node.text { return try textView(node.unconstrained, text) }
  if node.view == "UIImageView", let picture = node.picture { return try imageView(node.unconstrained, picture) }
  guard let type = NSClassFromString(node.view) as? UIView.Type else { throw HostError("no view \(node.view)") }
  let view = type.init()
  try set(node.unconstrained.facts, on: view)
  let frame = view.frame
  if let size = node.designed { view.frame.size = CGSize(width: size[0], height: size[1]) }
  try addChildren(of: node, to: view)
  if node.designed != nil { view.frame = frame }
  return view
}

/// The pictures of the cases, from the folder that value-cases.mjs writes.
func pictureNamed(_ name: String) throws -> UIImage {
  let file = output.appendingPathComponent("given/\(name).png").path
  guard let image = UIImage(contentsOfFile: file) else { throw HostError("no picture \(file)") }
  return image
}
