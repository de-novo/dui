// Sets the configuration of a symbol in an image view.
import UIKit

/// The parts of `preferredSymbolConfiguration`; a mode needs its colors at once.
private func configuration(_ given: Given) throws -> UIImage.SymbolConfiguration {
  var all = UIImage.SymbolConfiguration(pointSize: try given.part("pointSize").number(), weight: .regular)
  let colors = try ["primary", "secondary", "tertiary"].compactMap { try given.maybe($0)?.color() }
  switch try given.maybe("mode")?.text() {
  case "hierarchical": all = all.applying(UIImage.SymbolConfiguration(hierarchicalColor: colors[0]))
  case "palette": all = all.applying(UIImage.SymbolConfiguration(paletteColors: colors))
  case "multicolor": all = all.applying(UIImage.SymbolConfiguration.preferringMulticolor())
  case "monochrome": all = all.applying(UIImage.SymbolConfiguration.preferringMonochrome())
  default: break
  }
  return all
}

private func part(_ make: @escaping (Given) throws -> UIImage.SymbolConfiguration) -> Setter {
  { object, value in
    guard let view = object as? UIImageView else { throw HostError("\(object) is no image view") }
    let more = try make(Given(value))
    view.preferredSymbolConfiguration = view.preferredSymbolConfiguration?.applying(more) ?? more
  }
}

let symbolSetters: [String: Setter] = [
  "UIKit.UIImageView.preferredSymbolConfiguration": part(configuration),
  "UIKit.UIImage.SymbolConfiguration.init(colorRenderingMode:)": part {
    UIImage.SymbolConfiguration(colorRenderingMode: try $0.text() == "gradient" ? .gradient : .flat)
  },
  "UIKit.UIImage.SymbolConfiguration.init(variableValueMode:)": part {
    UIImage.SymbolConfiguration(variableValueMode: try $0.text() == "draw" ? .draw : .color)
  },
]

func symbolView(_ node: Node, _ symbol: Symbol) throws -> UIView {
  let view = UIImageView()
  view.contentMode = .center
  view.image = symbol.value.map { UIImage(systemName: symbol.name, variableValue: $0) } ?? UIImage(systemName: symbol.name)
  try set(node.facts, on: view)
  return view
}
