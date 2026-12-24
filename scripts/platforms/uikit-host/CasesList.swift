// A cell of a list, in a UICollectionView or a UITableView: its content configuration, its
// accessories and its states.
import UIKit

private func fitted(_ cell: UIView) -> UIView {
  cell.frame.size.height = cell.systemLayoutSizeFitting(
    CGSize(width: 320, height: 0), withHorizontalFittingPriority: .required,
    verticalFittingPriority: .fittingSizeLevel
  ).height
  return cell
}

/// A cell as tall as its content asks for in a list of this width.
private func cell(_ configuration: UIListContentConfiguration, _ change: (UICollectionViewListCell) -> Void = { _ in }) -> UIView {
  let cell = UICollectionViewListCell(frame: CGRect(x: 0, y: 0, width: 320, height: 60))
  var configuration = configuration
  configuration.text = "Title"
  cell.contentConfiguration = configuration
  change(cell)
  return fitted(cell)
}

/// A table of one row: a cell draws its states only inside its table.
final class OneRowTable: UITableView, UITableViewDataSource {
  init() {
    super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 60), style: .plain)
    dataSource = self
    separatorStyle = .none
    layoutIfNeeded()
    frame.size.height = rectForRow(at: IndexPath(row: 0, section: 0)).height
  }
  required init?(coder: NSCoder) { nil }
  func tableView(_: UITableView, numberOfRowsInSection _: Int) -> Int { 1 }
  func tableView(_: UITableView, cellForRowAt _: IndexPath) -> UITableViewCell {
    let cell = UITableViewCell(style: .default, reuseIdentifier: nil)
    var configuration = UIListContentConfiguration.cell()
    configuration.text = "Title"
    cell.contentConfiguration = configuration
    return cell
  }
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
  row("table", "UITableViewCell", states: [[], ["selected"], ["pressed"]]) { OneRowTable() },
  row("subtitle", "UIListContentConfiguration.subtitleCell()", ["supporting-text": ["Detail"]]) {
    cell(detailed(.subtitleCell()))
  },
  row("value", "UIListContentConfiguration.valueCell()", ["value": ["Detail"]]) { cell(detailed(.valueCell())) },
  row("image", "UIListContentConfiguration.image", ["leading": [box(24, 20)]]) { cell(pictured()) },
  row("chevron", "UICellAccessory.disclosureIndicator()", ["leading": [box(24, 20)]], numbers: ["chevron": 1]) {
    cell(pictured()) { $0.accessories = [.disclosureIndicator()] }
  },
]
