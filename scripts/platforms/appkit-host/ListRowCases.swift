// What an app says of single rows in a list of SwiftUI: badges, the colors of icons, a view behind a
// row, and the lines between rows; and lists with bands behind every second row.
import AppKit
import SwiftUI

private struct RowsCase {
  let name: String
  var variant: String? = nil
  var counts: Facts = [:]
  let rows: [Facts]
  var probes: ([NSRect], NSView) -> [String: Probe] = { _, _ in [:] }
  let view: AnyView
}

private let size = NSSize(width: 220, height: 160)
private let green = Color(.sRGB, red: 0, green: 128 / 255.0, blue: 128 / 255.0)

private func row(_ content: Any, _ slots: Facts = [:], numbers: Facts = [:]) -> Facts {
  var row: Facts = ["kind": "list-row", "slots": slots.merging(["content": [content]]) { $1 }]
  if !numbers.isEmpty { row["numbers"] = numbers }
  return row
}

/// The end of each row, where a badge stands.
private func ends(_ rects: [NSRect], _ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, area) in rects.enumerated() {
    let end = NSRect(x: view.bounds.width - 60, y: area.minY + 1, width: 56, height: area.height - 2)
    probes["badge\(at)"] = .text(end.insetBy(dx: 0, dy: 2), ["3", "4", "5", "New"][at])
    probes["shape\(at)"] = .fill(end, background: (view.bounds.width - 66, area.midY))
  }
  return probes
}

/// The icon at the start of each row, and its text.
private func starts(_ rects: [NSRect], _ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, area) in rects.enumerated() {
    probes["icon\(at)"] = .fill(NSRect(x: 4, y: area.minY + 1, width: 36, height: area.height - 2), background: (120, area.midY))
    probes["words\(at)"] = .mark(NSRect(x: 40, y: area.minY + 3, width: 60, height: area.height - 6), background: (120, area.midY))
  }
  return probes
}

/// What stands behind the rows, and the lines under them.
private func grounds(_ rects: [NSRect], _ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = ["rest": .extent(150, (rects.last?.maxY ?? 0) + 6)]
  for (at, area) in rects.enumerated() {
    probes["ground\(at)"] = .extent(150, area.midY)
    probes["line\(at)"] = .extent(150, area.maxY - 0.5)
  }
  return probes
}

@ViewBuilder private func styled(_ variant: String?, _ list: some View) -> some View {
  switch variant {
  case "sidebar": list.listStyle(.sidebar)
  case "bordered": list.listStyle(.bordered)
  case "plain": list.listStyle(.plain)
  default: list.listStyle(.inset)
  }
}

private func icon(_ title: String) -> some View {
  Label { Text(title) } icon: { Image(nsImage: templateImage).renderingMode(.template) }
}
private let templateImage: NSImage = {
  let image = blockImage(14)
  image.isTemplate = true
  return image
}()
private func iconRow(_ title: String, tinted: Bool = false, numbers: Facts = [:]) -> Facts {
  let picture: Facts = ["block": ["width": 14, "height": 14, "color": tinted ? "#008080" : "ink"]]
  return row(["kind": "icon-label", "slots": ["icon": [picture], "label": [title]]] as Facts, numbers: numbers)
}

private let four = ["Alpha", "Beta", "Gamma", "Delta"]
private let plainRows = four.map { row($0) }

private func badges(_ variant: String?) -> RowsCase {
  RowsCase(
    name: "badges", variant: variant,
    rows: [
      row("Alpha", ["badge": ["3"]]), row("Beta", ["badge": ["4"]], numbers: ["prominentBadge": 1]), row("Gamma", ["badge": ["5"]], numbers: ["paleBadge": 1]), row("Delta", ["badge": ["New"]]),
    ], probes: ends,
    view: AnyView(styled(variant, List {
      Text("Alpha").badge(3)
      Text("Beta").badge(4).badgeProminence(.increased)
      Text("Gamma").badge(5).badgeProminence(.decreased)
      Text("Delta").badge("New")
    })))
}

private func icons(_ variant: String?) -> RowsCase {
  RowsCase(
    name: "icons", variant: variant, rows: [iconRow("Alpha"), iconRow("Beta", numbers: ["monochrome": 1]), iconRow("Gamma", tinted: true), iconRow("Delta")], probes: starts,
    view: AnyView(styled(variant, List {
      icon("Alpha")
      icon("Beta").listItemTint(.monochrome)
      icon("Gamma").listItemTint(green)
      icon("Delta")
    })))
}

private func dressed(_ variant: String?) -> RowsCase {
  let ground: Facts = ["block": ["color": "#008080"]]
  return RowsCase(
    name: "dressed", variant: variant,
    rows: [
      row("Alpha", ["background": [ground]]), row("Beta", numbers: ["no-line-above": 1, "no-line-below": 1]), row("Gamma", numbers: ["line-start": 40]), row("Delta", numbers: ["line-end": 60]),
    ], probes: grounds,
    view: AnyView(styled(variant, List {
      Text("Alpha").listRowBackground(green)
      Text("Beta").listRowSeparator(.hidden)
      Text("Gamma").alignmentGuide(.listRowSeparatorLeading) { _ in 40 }
      Text("Delta").alignmentGuide(.listRowSeparatorTrailing) { _ in 60 }
    })))
}

private func striped(_ variant: String?, _ list: some View) -> RowsCase {
  RowsCase(name: "striped", variant: variant, counts: ["striped": 1], rows: plainRows, probes: grounds, view: AnyView(list))
}

private let rowCases: [RowsCase] = [
  badges(nil), badges("sidebar"), badges("bordered"), icons(nil), icons("sidebar"), dressed(nil), dressed("sidebar"), dressed("plain"),
  striped(nil, List { ForEach(four, id: \.self) { Text($0) } }.listStyle(.inset(alternatesRowBackgrounds: true))),
  striped("bordered", List { ForEach(four, id: \.self) { Text($0) } }.listStyle(.bordered(alternatesRowBackgrounds: true))),
]

let listRowSpecs: [Spec] = rowCases.map { one in
  Spec(
    kind: "list", variant: one.variant, source: "SwiftUI.List", part: one.name, probes: { one.probes(rowRects($0), $0) }, given: ["content": one.rows], counts: one.counts,
    words: { rowRects($0).map { NSRect(x: 40, y: $0.minY + 4, width: 60, height: $0.height - 6) } },
    reads: four,
    stage: { scene in
      let view = NSHostingView(rootView: one.view.frame(width: size.width, height: size.height))
      view.frame = NSRect(origin: .zero, size: size)
      return stagedLayers(view, in: scene)
    }, make: { NSView() })
}
