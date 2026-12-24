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
  "layoutPriority(_:)": { AnyView($0.layoutPriority(Double(try $1.number()))) },
  "lineLimit(_:)": { AnyView($0.lineLimit(Int(try $1.number()))) },
  "frame(width:height:alignment:)": {
    AnyView($0.frame(width: try $1.maybe("width")?.number(), height: try $1.maybe("height")?.number()))
  },
  "background(_:ignoresSafeAreaEdges:)": { AnyView($0.background(try color(try $1.part("style.color")), ignoresSafeAreaEdges: [])) },
  "privacySensitive(_:)": { AnyView($0.privacySensitive(try $1.number() != 0)) },
  "redacted(reason:)": { AnyView($0.redacted(reason: try named(["placeholder": .placeholder, "privacy": .privacy], $1))) },
  "controlSize(_:)": {
    AnyView($0.controlSize(try named(["mini": .mini, "small": .small, "regular": .regular, "large": .large, "extraLarge": .extraLarge], $1)))
  },
  "symbolVariableValueMode(_:)": { AnyView($0.symbolVariableValueMode(try named(["color": .color, "draw": .draw], $1))) },
]
/// A control in the style of its variant, with this label.
private func controlView(_ control: Control, _ label: String) throws -> AnyView {
  switch (control.kind, control.variant) {
  case ("button", "bordered-accent"): return AnyView(SwiftUI.Button(label) {}.buttonStyle(.bordered))
  case ("button", "prominent"): return AnyView(SwiftUI.Button(label) {}.buttonStyle(.borderedProminent))
  default: throw HostError("no control \(control.kind) \(control.variant ?? "")")
  }
}

private let prefix = "SwiftUICore.View."

private func content(_ node: Node) throws -> AnyView {
  let view: AnyView
  let first = node.facts.first
  if let stack = try first.flatMap({ try stackView(node, $0) }) {
    return try modified(stack, node.facts.dropFirst())
  }
  if let control = node.control {
    view = try controlView(control, node.text ?? "")
  } else if let symbol = node.symbol {
    view = AnyView(SwiftUI.Image(systemName: symbol.name, variableValue: symbol.value))
  } else {
    guard let text = node.text else { throw HostError("no SwiftUI view \(node.view)") }
    view = AnyView(SwiftUI.Text(verbatim: text))
  }
  return try modified(view, node.facts[...])
}

private func modified(_ view: AnyView, _ facts: ArraySlice<Fact>) throws -> AnyView {
  try facts.reduce(view) { view, fact in
    guard fact.input.hasPrefix(prefix), let modifier = modifiers[String(fact.input.dropFirst(prefix.count))] else {
      throw HostError("the host has no input \(fact.input)")
    }
    return try modifier(view, Given(fact.value))
  }
}

/// The stack that the fact makes of the children, nothing for a fact of another kind.
private func stackView(_ node: Node, _ fact: Fact) throws -> AnyView? {
  guard fact.input.contains("Stack.init(") else { return nil }
  let given = Given(fact.value)
  let spacing = try given.maybe("spacing")?.number()
  let children = try (node.children ?? []).map(content)
  let all = ForEach(children.indices, id: \.self) { children[$0] }
  return switch node.view {
  case "HStack": AnyView(HStack(spacing: spacing) { all })
  case "VStack": AnyView(VStack(spacing: spacing) { all })
  case "ZStack": AnyView(ZStack { all })
  default: throw HostError("no stack \(node.view)")
  }
}

func swiftView(_ node: Node) throws -> UIView {
  guard let child = node.children?.first else { throw HostError("a SwiftUI node without its view") }
  let controller = UIHostingController(rootView: try content(child))
  controller.safeAreaRegions = []
  controller.view.backgroundColor = .clear
  try set(node.facts, on: controller.view)
  kept.append(controller)
  return controller.view
}

/// The controllers of the case that is drawn now: a view does not keep its own.
var kept: [UIViewController] = []
