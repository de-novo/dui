// What a row of a list says about itself: the lines above and below it, which it hides, colors
// or moves, and the view it lies on. SwiftUI gives each row its lines (`listRowSeparator`),
// a list layout of UIKit all of them (`UIListSeparatorConfiguration`).
import SwiftUI

private let red = Color(red: 1, green: 0, blue: 0)
private let blue = Color(red: 0, green: 0, blue: 1)
private let yellow = Color(red: 1, green: 0.8, blue: 0)

private func row(_ title: String, _ numbers: [String: Double] = [:], under: [Any] = [], line: String? = nil) -> Facts {
  let facts: Facts = line.map { ["numbers": numbers, "given": ["rowDividerColor": $0]] } ?? ["numbers": numbers]
  return inner("list-row", under.isEmpty ? ["content": [title]] : ["content": [title], "background": under]).merging(facts) { $1 }
}

private func labelRow(_ title: String, _ numbers: [String: Double] = [:]) -> Facts {
  inner("list-row", ["content": [inner("icon-label", ["label": [title], "icon": [box(20, 20)]])]]).merging(["numbers": numbers.merging(["labelled": 1]) { $1 }]) { $1 }
}

private func labelled(_ title: String) -> some View {
  Label { Text(title) } icon: { Image(uiImage: blockImage(20, 20)) }
}

/// The line at the end of each row, and the ground of the row at its start and in its middle.
private func lineProbes(_ rows: [CGRect]) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, row) in rows.enumerated() {
    probes["line.\(at)"] = .extent(CGPoint(x: row.midX, y: row.maxY - 0.75))
    probes["over.\(at)"] = .extent(CGPoint(x: row.midX, y: row.minY + 0.25))
    probes["row.\(at)"] = .extent(CGPoint(x: row.midX, y: row.minY + 8))
  }
  return probes
}

private func sectionProbes(_ view: UIView) -> [String: Probe] {
  guard let list = view as? HostedList else { return [:] }
  return listSectionProbes(list).merging(lineProbes(list.places["rows"] ?? [])) { $1 }
}

@ViewBuilder private func styled(_ list: some View, _ variant: String) -> some View {
  switch variant {
  case "grouped": list.listStyle(.grouped)
  case "plain": list.listStyle(.plain)
  case "inset": list.listStyle(.inset)
  default: list.listStyle(.insetGrouped)
  }
}

private func list(_ variant: String, _ example: String, _ source: String, _ rows: [Facts], _ make: @escaping () -> some View) -> Spec {
  let content = [inner("list-section", variant: variant, ["content": rows])]
  return Spec(
    kind: "list", variant: variant, example: example, source: source, ownProbes: sectionProbes,
    slots: ["content": content], numbers: ["sections": 1], make: { HostedList(styled(make(), variant), shows: content) })
}

private func rowCases(_ variant: String) -> [Spec] {
  let hidden = [
    row("Alpha"), row("Beta", ["no-line-above": 1, "no-line-below": 1]), row("Gamma"), row("Delta", ["no-line-below": 1]), row("Epsilon"), row("Zeta", ["no-line-above": 1]),
    row("Eta"), row("Last", ["no-line-above": 1, "no-line-below": 1]),
  ]
  // The line under a row has the color that the row gives it, or else that of the next one.
  let coloredBelow = { (rows: KeyValuePairs<String, String?>) in rows.map { row($0.key, line: $0.value) } }
  let colored = coloredBelow(["Alpha": "#ff0000", "Beta": "#ff0000", "Gamma": nil, "Delta": "#ff0000", "Epsilon": "#ff0000", "Zeta": nil, "Last": nil])
  let coloredTwice = coloredBelow(["Alpha": "#ff0000", "Beta": "#0000ff", "Gamma": "#ff0000", "Delta": nil, "Last": nil])
  let moved = [row("Alpha"), row("Beta", ["line-start": 0]), row("Gamma", ["line-start": 30]), row("Delta", ["line-end": 40]), row("Last")]
  let movedLabels = [labelRow("Alpha"), labelRow("Beta", ["line-start": 0]), labelRow("Gamma", ["line-end": 200]), labelRow("Last")]
  let grounds = [row("Alpha"), row("Beta", under: [["cover": "#ffcc00"]]), row("Gamma"), row("Last", under: [["cover": "#ffcc00"]])]
  return [
    list(variant, "lines-hidden", "SwiftUI.View.listRowSeparator(_:edges:)", hidden) {
      List {
        Text("Alpha")
        Text("Beta").listRowSeparator(.hidden)
        Text("Gamma")
        Text("Delta").listRowSeparator(.hidden, edges: .bottom)
        Text("Epsilon")
        Text("Zeta").listRowSeparator(.hidden, edges: .top)
        Text("Eta")
        Text("Last").listRowSeparator(.hidden)
      }
    },
    list(variant, "lines-colored", "SwiftUI.View.listRowSeparatorTint(_:edges:)", colored) {
      List {
        Text("Alpha")
        Text("Beta").listRowSeparatorTint(red)
        Text("Gamma")
        Text("Delta").listRowSeparatorTint(red, edges: .bottom)
        Text("Epsilon")
        Text("Zeta").listRowSeparatorTint(red, edges: .top)
        Text("Last")
      }
    },
    // Two rows that both color the line between them.
    list(variant, "lines-colored-twice", "SwiftUI.View.listRowSeparatorTint(_:edges:)", coloredTwice) {
      List {
        Text("Alpha").listRowSeparatorTint(red)
        Text("Beta").listRowSeparatorTint(blue)
        Text("Gamma").listRowSeparatorTint(red, edges: .bottom)
        Text("Delta").listRowSeparatorTint(blue, edges: .top)
        Text("Last")
      }
    },
    list(variant, "lines-moved-labels", "SwiftUICore.HorizontalAlignment.listRowSeparatorLeading", movedLabels) {
      List {
        labelled("Alpha")
        labelled("Beta").alignmentGuide(.listRowSeparatorLeading) { _ in 0 }
        labelled("Gamma").alignmentGuide(.listRowSeparatorTrailing) { _ in 200 }
        labelled("Last")
      }
    },
    list(variant, "lines-moved", "SwiftUICore.HorizontalAlignment.listRowSeparatorLeading", moved) {
      List {
        Text("Alpha")
        Text("Beta").alignmentGuide(.listRowSeparatorLeading) { _ in 0 }
        Text("Gamma").alignmentGuide(.listRowSeparatorLeading) { _ in 30 }
        Text("Delta").alignmentGuide(.listRowSeparatorTrailing) { _ in 40 }
        Text("Last")
      }
    },
    list(variant, "row-grounds", "SwiftUI.View.listRowBackground(_:)", grounds) {
      List {
        Text("Alpha")
        Text("Beta").listRowBackground(yellow)
        Text("Gamma")
        Text("Last").listRowBackground(yellow)
      }
    },
  ]
}

/// A list of UIKit with one section of cells, whose layout says how its lines look.
private final class LinedList: UICollectionView, UICollectionViewDataSource {
  init(_ appearance: UICollectionLayoutListConfiguration.Appearance, _ change: (inout UIListSeparatorConfiguration) -> Void) {
    var configuration = UICollectionLayoutListConfiguration(appearance: appearance)
    change(&configuration.separatorConfiguration)
    super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 1000), collectionViewLayout: UICollectionViewCompositionalLayout.list(using: configuration))
    register(UICollectionViewListCell.self, forCellWithReuseIdentifier: "cell")
    dataSource = self
    layoutIfNeeded()
    frame.size.height = contentSize.height
    layoutIfNeeded()
  }
  required init?(coder: NSCoder) { nil }

  func collectionView(_: UICollectionView, numberOfItemsInSection _: Int) -> Int { 3 }
  func collectionView(_ view: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
    let cell = view.dequeueReusableCell(withReuseIdentifier: "cell", for: path)
    var content = UIListContentConfiguration.cell()
    content.text = ["Title", "Second", "Last"][path.item]
    (cell as? UICollectionViewListCell)?.contentConfiguration = content
    return cell
  }

  var rows: [CGRect] {
    (collectionViewLayout.layoutAttributesForElements(in: CGRect(origin: .zero, size: contentSize)) ?? [])
      .filter { $0.representedElementCategory == .cell }.map(\.frame).sorted { $0.minY < $1.minY }
  }
}

/// The rows of such a list, each with the lines that the layout leaves it.
private func cells(_ variant: String, _ extra: Facts, lined: Bool, given: Facts) -> [Facts] {
  ["Title", "Second", "Last"].enumerated().map { at, title in
    var numbers: Facts = extra.merging(["cell": 1]) { $1 }
    if lined && (variant == "plain" || at < 2) { numbers["line"] = 1 }
    if variant != "plain" && at == 0 { numbers.merge(["first": 1, "untitled": 1]) { $1 } }
    if variant != "plain" && at == 2 { numbers["last"] = 1 }
    return inner("list-row", variant: variant, ["title": [title]]).merging(["numbers": numbers, "given": given]) { $1 }
  }
}

private func layoutCases(_ variant: String, _ appearance: UICollectionLayoutListConfiguration.Appearance) -> [Spec] {
  let source = "UIListSeparatorConfiguration"
  let made = { (example: String, name: String, extra: Facts, given: Facts, change: @escaping (inout UIListSeparatorConfiguration) -> Void) in
    Spec(
      kind: "list", variant: variant, example: example, source: "\(source).\(name)", ownProbes: { ($0 as? LinedList).map { lineProbes($0.rows) } ?? [:] },
      slots: ["content": cells(variant, extra, lined: extra["no-line-below"] == nil, given: given)], make: { LinedList(appearance, change) })
  }
  let above: Facts = ["line-above": 1]
  return [
    made("cells", "init(listAppearance:)", [:], [:]) { _ in },
    made("cells-lineless-below", "bottomSeparatorVisibility", ["no-line-below": 1], [:]) { $0.bottomSeparatorVisibility = .hidden },
    made("cells-lined-above", "topSeparatorVisibility", above, [:]) { $0.topSeparatorVisibility = .visible },
    made("cells-lined-both", "topSeparatorVisibility", above.merging(["line-last": 1]) { $1 }, [:]) { ($0.topSeparatorVisibility, $0.bottomSeparatorVisibility) = (.visible, .visible) },
    made("cells-lines-moved", "bottomSeparatorInsets", [:], ["rowDividerInsetCapStart": 40, "rowDividerInsetCapEnd": 30]) {
      $0.bottomSeparatorInsets = NSDirectionalEdgeInsets(top: 0, leading: 40, bottom: 0, trailing: 30)
    },
    made("cells-lines-automatic", "automaticInsets", [:], [:]) { $0.bottomSeparatorInsets = UIListSeparatorConfiguration.automaticInsets },
    made("cells-lines-colored", "color", [:], ["rowDividerColor": "#ff0000"]) { $0.color = UIColor(red: 1, green: 0, blue: 0, alpha: 1) },
  ]
}

/// What an application says of the lines of a UITableView.
private func tableCases(_ variant: String, _ style: UITableView.Style) -> [Spec] {
  let made = { (example: String, name: String, extra: Facts, given: Facts, change: @escaping (UITableView) -> Void) in
    let rows = ["Title", "Second"].enumerated().map { at, title in
      let ends: Facts = variant == "plain" ? ["line": 1] : at == 0 ? ["line": 1, "first": 1, "untitled": 1] : ["last": 1]
      return inner("list-row", variant: variant, ["title": [title]]).merging(["numbers": ends.merging(extra) { $1 }, "given": given]) { $1 }
    }
    return Spec(
      kind: "list", variant: variant, example: example, source: "UITableView.\(name)", slots: ["content": rows],
      make: {
        let table = RowsTable(style)
        change(table)
        table.sized()
        return table
      })
  }
  let inset = UIEdgeInsets(top: 0, left: 40, bottom: 0, right: 30)
  let insets: Facts = ["rowDividerInsetCapStart": 40, "rowDividerInsetCapEnd": 30]
  return [
    made("table-lines-colored", "separatorColor", [:], ["rowDividerColor": "#ff0000"]) { $0.separatorColor = .init(red: 1, green: 0, blue: 0, alpha: 1) },
    made("table-lines-moved", "separatorInset", [:], insets) { $0.separatorInset = inset },
    made("table-lines-moved-further", "separatorInsetReference", ["line-automatic": 1], insets) {
      $0.separatorInsetReference = .fromAutomaticInsets
      $0.separatorInset = inset
    },
  ]
}

let listLineSpecs: [Spec] =
  ["inset-grouped", "grouped", "plain", "inset"].flatMap(rowCases) + layoutCases("inset-grouped", .insetGrouped) + layoutCases("grouped", .grouped) + layoutCases("plain", .plain)
  + tableCases("plain", .plain) + tableCases("grouped", .grouped) + tableCases("inset-grouped", .insetGrouped)
