// Sets the modifiers of SwiftUI views. A `SwiftUI` node is the view of a hosting controller,
// which centers its one child.
import SwiftUI
import UIKit

private typealias Modifier = (AnyView, Given) throws -> AnyView

private func named<Name>(_ names: [String: Name], _ given: Given) throws -> Name {
  let text = given.value is NSNull ? "null" : try given.text()
  guard let name = names[text] else { throw HostError("the host has no \(text)") }
  return name
}

private func color(_ given: Given) throws -> Color { Color(uiColor: try given.color()) }

private func variant(_ given: Given) throws -> SymbolVariants {
  try given.list().reduce(.none) { all, name in
    switch try Given(name).text() {
    case "fill": all.fill
    case "slash": all.slash
    case "circle": all.circle
    case "square": all.square
    case "rectangle": all.rectangle
    default: .none
    }
  }
}

private let weights: [String: Font.Weight] = ["regular": .regular, "semibold": .semibold, "bold": .bold, "light": .light]
private let styles: [String: Font] = ["body": .body, "footnote": .footnote, "title": .title, "largeTitle": .largeTitle]
private func font(_ given: Given) throws -> Font {
  if let call = try? given.part("api").text() {
    let arguments = given.maybe("args")
    if call == "SwiftUICore.Font.leading(_:)", let own = try arguments?.part("self.value"), let more = try arguments?.part("leading") {
      return try font(own).leading(try named(["tight": .tight, "loose": .loose, "standard": .standard], more))
    }
    guard let style = styles[String(call.dropFirst("SwiftUICore.Font.".count))] else { throw HostError("no font \(call)") }
    return style
  }
  return Font.system(size: try given.part("size").number(), weight: try given.maybe("weight").map { try named(weights, $0) } ?? .regular)
}

private let modifiers: [String: Modifier] = [
  "font(_:)": { AnyView($0.font(try font($1))) },
  "foregroundStyle(_:)": { AnyView($0.foregroundStyle(try color(try $1.part("style.color")))) },
  "foregroundStyle(_:_:)": {
    AnyView($0.foregroundStyle(try color(try $1.part("primary.color")), try color(try $1.part("secondary.color"))))
  },
  "foregroundStyle(_:_:_:)": {
    AnyView($0.foregroundStyle(
      try color(try $1.part("primary.color")), try color(try $1.part("secondary.color")), try color(try $1.part("tertiary.color"))))
  },
  "textScale(_:isEnabled:)": { AnyView($0.textScale(try $1.part("scale").text() == "secondary" ? .secondary : .default)) },
  "imageScale(_:)": { AnyView($0.imageScale(try named(["small": .small, "medium": .medium, "large": .large], $1))) },
  "symbolVariant(_:)": { AnyView($0.symbolVariant(try variant($1))) },
  "symbolRenderingMode(_:)": {
    AnyView($0.symbolRenderingMode(try named(["monochrome": .monochrome, "multicolor": .multicolor, "hierarchical": .hierarchical, "palette": .palette], $1)))
  },
  "symbolColorRenderingMode(_:)": { AnyView($0.symbolColorRenderingMode(try named(["flat": .flat, "gradient": .gradient], $1))) },
  "symbolVariableValueMode(_:)": { AnyView($0.symbolVariableValueMode(try named(["color": .color, "draw": .draw], $1))) },
]
private let prefix = "SwiftUICore.View."

private func content(_ node: Node) throws -> AnyView {
  let view: AnyView
  if let symbol = node.symbol {
    view = AnyView(SwiftUI.Image(systemName: symbol.name, variableValue: symbol.value))
  } else {
    guard let text = node.text else { throw HostError("no SwiftUI view \(node.view)") }
    view = AnyView(SwiftUI.Text(verbatim: text))
  }
  return try node.facts.reduce(view) { view, fact in
    guard fact.input.hasPrefix(prefix), let modifier = modifiers[String(fact.input.dropFirst(prefix.count))] else {
      throw HostError("the host has no input \(fact.input)")
    }
    return try modifier(view, Given(fact.value))
  }
}

func swiftView(_ node: Node) throws -> UIView {
  guard let child = node.children?.first else { throw HostError("a SwiftUI node without its view") }
  let controller = UIHostingController(rootView: try content(child).fixedSize())
  controller.safeAreaRegions = []
  controller.view.backgroundColor = .clear
  try set(node.facts, on: controller.view)
  kept.append(controller)
  return controller.view
}

/// The controllers of the case that is drawn now: a view does not keep its own.
var kept: [UIViewController] = []
