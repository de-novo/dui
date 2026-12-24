// What an app says of single rows in a list of SwiftUI: badges, the colors of icons, a view behind a
// row, and the lines between rows; and lists with bands behind every second row.
import AppKit
import SwiftUI

private struct RowsCase {
  let name: String
  var variant: String? = nil
  var counts: Facts = [:]
  let rows: [Facts]
  /// The table under the list has the keyboard, for a list with a chosen row.
  var focused = false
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

/// The icon at the start of each row, and its text, which stand further apart in a sidebar.
private func starts(_ variant: String?) -> ([NSRect], NSView) -> [String: Probe] {
  let split: CGFloat = variant == "sidebar" ? 43 : 37
  return { rects, _ in starts(rects, split) }
}

private func starts(_ rects: [NSRect], _ split: CGFloat) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, area) in rects.enumerated() {
    probes["icon\(at)"] = .fill(NSRect(x: 4, y: area.minY + 1, width: split - 4, height: area.height - 2), background: (120, area.midY))
    probes["words\(at)"] = .text(NSRect(x: split, y: area.minY + 3, width: 60, height: area.height - 6), four[at])
  }
  return probes
}

/// What stands behind the rows, and the lines under them.
private func grounds(_ rects: [NSRect], _ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = ["rest": .extent(150, (rects.last?.maxY ?? 0) + 6)]
  for (at, area) in rects.enumerated() {
    probes["ground\(at)"] = .extent(150, area.midY)
    probes["line\(at)"] = .extent(150, area.maxY - 0.5)
    probes["words\(at)"] = .mark(NSRect(x: 6, y: area.minY + 3, width: 80, height: area.height - 6), background: (150, area.midY))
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

private func icon(_ title: String, side: CGFloat = 14) -> some View {
  Label { Text(title) } icon: { Image(nsImage: templateImage(side)).renderingMode(.template) }
}
private func templateImage(_ side: CGFloat) -> NSImage {
  let image = blockImage(side)
  image.isTemplate = true
  return image
}
private func iconRow(_ title: String, side: CGFloat = 14, tinted: Bool = false, numbers: Facts = [:]) -> Facts {
  let picture: Facts = ["block": ["width": number(side), "height": number(side), "color": tinted ? "#008080" : "ink"]]
  return row(["kind": "icon-label", "slots": ["icon": [picture], "label": [title]]] as Facts, numbers: numbers.merging(["labelled": 1]) { $1 })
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
    name: "icons", variant: variant, rows: [iconRow("Alpha"), iconRow("Beta", numbers: ["monochrome": 1]), iconRow("Gamma", tinted: true), iconRow("Delta")], probes: starts(variant),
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

/// A row with a view behind it beside plain ones, and a line that ends early.
private let lined = RowsCase(
  name: "lined",
  rows: [row("Alpha"), row("Beta", ["background": [["block": ["color": "#008080"]] as Facts]]), row("Gamma", numbers: ["line-end": 60]), row("Delta")], probes: grounds,
  view: AnyView(styled(nil, List {
    Text("Alpha")
    Text("Beta").listRowBackground(green)
    Text("Gamma").alignmentGuide(.listRowSeparatorTrailing) { _ in 60 }
    Text("Delta")
  })))

/// Lines in a color of the application: on both sides of a row, only under it and only over it.
private func colored(_ variant: String?) -> RowsCase {
  RowsCase(
    name: "lines-colored", variant: variant, rows: plainRows, probes: grounds,
    view: AnyView(styled(variant, List {
      Text("Alpha")
      Text("Beta").listRowSeparatorTint(green, edges: .bottom)
      Text("Gamma")
      Text("Delta").listRowSeparatorTint(green, edges: .top)
    })))
}

/// Icons of several widths, which stand in the middle of one column.
private func widths(_ variant: String?) -> RowsCase {
  let sides: [CGFloat] = [8, 14, 18, 24]
  return RowsCase(
    name: "icon-widths", variant: variant, rows: zip(four, sides).map { iconRow($0, side: $1) }, probes: starts(variant),
    view: AnyView(styled(variant, List { ForEach(Array(zip(four, sides)), id: \.0) { icon($0.0, side: $0.1) } })))
}

/// The rows of a sidebar in the size that the user chose for it in the settings of the system.
private func sized(_ name: String, _ size: SidebarRowSize) -> RowsCase {
  let rows = [iconRow("Alpha"), row("Beta"), row("Gamma", ["badge": ["5"]]), iconRow("Delta")].map { $0.merging(["size": name]) { $1 } }
  return RowsCase(
    name: "\(name)-rows", variant: "sidebar", rows: rows,
    probes: { rects, view in
      var probes = starts("sidebar")(rects, view).merging(ends(rects, view)) { $1 }
      for at in [1, 2] { probes["words\(at)"] = .text(NSRect(x: 8, y: rects[at].minY + 3, width: 80, height: rects[at].height - 6), four[at]) }
      return probes.filter { !["icon1", "icon2", "badge0", "shape0", "badge1", "shape1", "badge3", "shape3"].contains($0.key) }
    },
    view: AnyView(styled("sidebar", List {
      icon("Alpha")
      Text("Beta")
      Text("Gamma").badge(5)
      icon("Delta")
    }).environment(\.sidebarRowSize, size)))
}

/// The first row is the chosen one: the colors of its icon and of its badge.
private func chosen(_ variant: String?, focused: Bool) -> RowsCase {
  func picked(_ row: Facts) -> Facts { row.merging(["state": ["selected"]]) { $1 } }
  let badged = row("Beta", ["badge": ["4"]])
  return RowsCase(
    name: focused ? "dressed-chosen-focused" : "dressed-chosen", variant: variant, rows: [picked(iconRow("Alpha")), picked(badged), row("Gamma"), row("Delta")], focused: focused,
    probes: { ends(Array($0), $1).merging(starts(variant)($0, $1)) { $1 } },
    view: AnyView(styled(variant, List(selection: .constant(Set(["Alpha", "Beta"]))) {
      icon("Alpha").tag("Alpha")
      Text("Beta").badge(4).tag("Beta")
      Text("Gamma").tag("Gamma")
      Text("Delta").tag("Delta")
    })))
}

private func striped(_ variant: String?, _ list: some View) -> RowsCase {
  RowsCase(name: "striped", variant: variant, counts: ["striped": 1], rows: plainRows, probes: grounds, view: AnyView(list))
}

private let rowCases: [RowsCase] = [
  badges(nil), badges("sidebar"), badges("bordered"), icons(nil), icons("sidebar"), dressed(nil), dressed("sidebar"), dressed("plain"), lined, colored(nil), colored("plain"), widths(nil), widths("sidebar"), sized("small", .small), sized("large", .large),
  chosen(nil, focused: false), chosen(nil, focused: true), chosen("sidebar", focused: false), chosen("sidebar", focused: true),
  striped(nil, List { ForEach(four, id: \.self) { Text($0) } }.listStyle(.inset(alternatesRowBackgrounds: true))),
  striped("bordered", List { ForEach(four, id: \.self) { Text($0) } }.listStyle(.bordered(alternatesRowBackgrounds: true))),
]

let listRowSpecs: [Spec] = rowCases.map { one in
  Spec(
    kind: "list", variant: one.variant, source: "SwiftUI.List", states: [one.focused ? ["focused"] : []], part: one.name, probes: { one.probes(rowRects($0), $0) }, given: ["content": one.rows], counts: one.counts,
    // The words stand behind the icons, if any.
    words: { rowRects($0).map { NSRect(x: one.name.contains("icon") ? 40 : 6, y: $0.minY + 4, width: 80, height: $0.height - 6) } },
    reads: four,
    stage: { scene in
      let view = NSHostingView(rootView: one.view.frame(width: size.width, height: size.height))
      view.frame = NSRect(origin: .zero, size: size)
      return focusedTable(stagedLayers(view, in: scene), view, one.focused)
    }, make: { NSView() })
}
