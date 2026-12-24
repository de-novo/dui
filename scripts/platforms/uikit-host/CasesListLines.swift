// What a row of a list says about itself: the lines above and below it, which it hides, colors
// or moves, and the view it lies on. SwiftUI gives each row its lines (`listRowSeparator`),
// a list layout of UIKit all of them (`UIListSeparatorConfiguration`).
import SwiftUI

private let red = Color(red: 1, green: 0, blue: 0)
private let yellow = Color(red: 1, green: 0.8, blue: 0)

private func row(_ title: String, _ numbers: [String: Double] = [:], under: [Any] = []) -> Facts {
  inner("list-row", under.isEmpty ? ["content": [title]] : ["content": [title], "background": under]).merging(["numbers": numbers]) { $1 }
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
  Spec(
    kind: "list", variant: variant, example: example, source: source, ownProbes: sectionProbes,
    slots: ["content": [inner("list-section", variant: variant, ["content": rows])]], numbers: ["sections": 1], make: { HostedList(styled(make(), variant)) })
}

private func rowCases(_ variant: String) -> [Spec] {
  let hidden = [
    row("Alpha"), row("Beta", ["lineless-above": 1, "lineless-below": 1]), row("Gamma"), row("Delta", ["lineless-below": 1]), row("Epsilon"), row("Zeta", ["lineless-above": 1]),
    row("Eta"), row("Last", ["lineless-above": 1, "lineless-below": 1]),
  ]
  let moved = [row("Alpha"), row("Beta", ["line-start": 0]), row("Gamma", ["line-start": 30]), row("Delta", ["line-end": 40]), row("Last")]
  let grounds = [row("Alpha"), row("Beta", under: ["#ffcc00"]), row("Gamma"), row("Last", under: ["#ffcc00"])]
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
    list(variant, "lines-colored", "SwiftUI.View.listRowSeparatorTint(_:edges:)", ["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Last"].map { row($0) }) {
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

private func layoutCases(_ variant: String, _ appearance: UICollectionLayoutListConfiguration.Appearance) -> [Spec] {
  let source = "UIListSeparatorConfiguration"
  let made = { (example: String, name: String, change: @escaping (inout UIListSeparatorConfiguration) -> Void) in
    Spec(
      kind: "list", variant: variant, example: example, source: "\(source).\(name)", ownProbes: { ($0 as? LinedList).map { lineProbes($0.rows) } ?? [:] },
      make: { LinedList(appearance, change) })
  }
  return [
    made("cells", "init(listAppearance:)") { _ in },
    made("cells-lineless-below", "bottomSeparatorVisibility") { $0.bottomSeparatorVisibility = .hidden },
    made("cells-lined-above", "topSeparatorVisibility") { $0.topSeparatorVisibility = .visible },
    made("cells-lined-both", "topSeparatorVisibility") { ($0.topSeparatorVisibility, $0.bottomSeparatorVisibility) = (.visible, .visible) },
    made("cells-lines-moved", "bottomSeparatorInsets") { $0.bottomSeparatorInsets = NSDirectionalEdgeInsets(top: 0, leading: 40, bottom: 0, trailing: 30) },
    made("cells-lines-automatic", "automaticInsets") { $0.bottomSeparatorInsets = UIListSeparatorConfiguration.automaticInsets },
    made("cells-lines-colored", "color") { $0.color = UIColor(red: 1, green: 0, blue: 0, alpha: 1) },
  ]
}

let listLineSpecs: [Spec] =
  ["inset-grouped", "grouped", "plain", "inset"].flatMap(rowCases) + layoutCases("inset-grouped", .insetGrouped) + layoutCases("grouped", .grouped) + layoutCases("plain", .plain)
