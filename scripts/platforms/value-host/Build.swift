// Builds the tree of a case from the toolkit's own objects.
import UIKit

private let setters = [layerSetters, viewSetters, textSetters, symbolSetters, materialSetters].reduce(into: [String: Setter]()) { $0.merge($1) { _, new in new } }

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
  for (name, value) in node.members { view.setValue(value, forKey: name == "isOn" ? "on" : name) }
  try set(node.unconstrained.facts, on: view)
  let frame = view.frame
  if let size = node.designed { view.frame.size = CGSize(width: size[0], height: size[1]) }
  try addChildren(of: node, to: view)
  if node.designed != nil { view.frame = frame }
  return view
}

/// The pictures of the cases, from the folder that `gpui-pictures values` writes.
func pictureNamed(_ name: String) throws -> UIImage {
  let file = output.appendingPathComponent("given/\(name).png").path
  guard let image = UIImage(contentsOfFile: file) else { throw HostError("no picture \(file)") }
  return image
}
