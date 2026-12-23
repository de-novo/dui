// A cell of a UICollectionView list: its content configuration, its accessories and its states.
import UIKit

/// A cell as tall as its content asks for in a list of this width.
private func cell(_ configuration: UIListContentConfiguration, _ change: (UICollectionViewListCell) -> Void = { _ in }) -> UIView {
  let cell = UICollectionViewListCell(frame: CGRect(x: 0, y: 0, width: 320, height: 60))
  var configuration = configuration
  configuration.text = "Title"
  cell.contentConfiguration = configuration
  change(cell)
  cell.frame.size.height = cell.systemLayoutSizeFitting(
    CGSize(width: 320, height: 0), withHorizontalFittingPriority: .required,
    verticalFittingPriority: .fittingSizeLevel
  ).height
  return cell
}

private func detailed(_ configuration: UIListContentConfiguration, image: Bool = false) -> UIListContentConfiguration {
  var configuration = configuration
  configuration.secondaryText = "Detail"
  if image { configuration.image = blockImage(24, 20) }
  return configuration
}

private func pictured() -> UIListContentConfiguration {
  var configuration = UIListContentConfiguration.cell()
  configuration.image = blockImage(24, 20)
  return configuration
}

private func row(_ example: String?, _ source: String, _ slots: [String: [Any]] = [:], numbers: Facts = [:], states: [[String]] = [[]], _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "list-row", variant: nil, example: example, source: source, states: states,
       slots: ["title": ["Title"]].merging(slots) { $1 }, numbers: numbers, make: make)
}

let listSpecs: [Spec] = [
  row(nil, "UIListContentConfiguration.cell()", states: [[], ["selected"], ["pressed"]]) { cell(.cell()) },
  row("subtitle", "UIListContentConfiguration.subtitleCell()", ["supporting-text": ["Detail"]]) {
    cell(detailed(.subtitleCell()))
  },
  row("value", "UIListContentConfiguration.valueCell()", ["value": ["Detail"]]) { cell(detailed(.valueCell())) },
  row("image", "UIListContentConfiguration.image", ["leading": [box(24, 20)]]) { cell(pictured()) },
  row("chevron", "UICellAccessory.disclosureIndicator()", ["leading": [box(24, 20)]], numbers: ["chevron": 1]) {
    cell(pictured()) { $0.accessories = [.disclosureIndicator()] }
  },
]
