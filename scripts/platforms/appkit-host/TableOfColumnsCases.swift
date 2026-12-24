// The tables of SwiftUI the host draws. SwiftUI makes each one from a table view of AppKit, which
// tells where its rows and columns stand; the texts are SwiftUI's own.
import AppKit
import SwiftUI

private struct Entry: Identifiable {
  let name: String
  let size: String
  var kids: [Entry]? = nil
  var id: String { name }
}

private struct Order: SortComparator {
  var order: SortOrder = .forward
  func compare(_ one: String, _ other: String) -> ComparisonResult { one < other ? .orderedAscending : .orderedDescending }
}

private struct TableCase {
  var name: String? = nil
  var style = "inset"
  var striped: Bool? = nil
  var selected: Set<String> = []
  var order: SortOrder? = nil
  /// The rows under the second one show.
  var open: Bool? = nil
  /// The side at which the second column has its texts.
  var side: TableColumnAlignment? = nil
  /// The width the application gives the second column.
  var width: CGFloat? = nil
}

private let entries = [Entry(name: "Alpha", size: "1 KB"), Entry(name: "Beta", size: "2 KB"), Entry(name: "Gamma", size: "3 KB")]
private let outline = [Entry(name: "Alpha", size: "1 KB"), Entry(name: "Beta", size: "2 KB", kids: [Entry(name: "Gamma", size: "3 KB")])]
private let frame = NSSize(width: 300, height: 140)

private struct Page: View {
  let one: TableCase
  @State var selected: Set<String>
  @State var order: [KeyPathComparator<Entry>]
  @State var isOpen = true
  @TableColumnBuilder<Entry, KeyPathComparator<Entry>> private var columns: some TableColumnContent<Entry, KeyPathComparator<Entry>> {
    TableColumn("Name", value: \.name)
    if let width = one.width { TableColumn("Size", value: \.size).width(width) } else { TableColumn("Size", value: \.size).alignment(one.side ?? .automatic) }
  }
  @ViewBuilder private var table: some View {
    if one.open == true {
      Table(of: Entry.self, selection: $selected, sortOrder: $order) { columns } rows: {
        TableRow(outline[0])
        DisclosureTableRow(outline[1], isExpanded: $isOpen) { TableRow(outline[1].kids![0]) }
      }
    } else if one.open == false {
      Table(outline, children: \.kids, selection: $selected, sortOrder: $order) { columns }
    } else {
      Table(entries, selection: $selected, sortOrder: $order) { columns }
    }
  }
  var body: some View {
    switch (one.style, one.striped) {
    case ("bordered", let striped?): table.tableStyle(.bordered(alternatesRowBackgrounds: striped))
    case ("bordered", nil): table.tableStyle(.bordered)
    case (_, let striped?): table.tableStyle(.inset(alternatesRowBackgrounds: striped))
    default: table
    }
  }
}

private func scrollView(in view: NSView) -> NSScrollView? {
  if let scroll = view as? NSScrollView, scroll.documentView is NSTableView { return scroll }
  return view.subviews.lazy.compactMap(scrollView).first
}

private func stage(_ one: TableCase, _ scene: Scene) -> Staged {
  let page = Page(one: one, selected: one.selected, order: one.order.map { [KeyPathComparator(\Entry.name, order: $0)] } ?? [])
  let view = NSHostingView(rootView: page.frame(width: frame.width, height: frame.height))
  view.frame = NSRect(origin: .zero, size: frame)
  return stagedLayers(view, in: scene)
}

/// What the table view under the view tells of its rows and columns.
func tableOfColumnsParts(_ view: NSView) -> Facts {
  guard let scroll = scrollView(in: view) else { return [:] }
  guard let table = scroll.documentView as? NSTableView else { return [:] }
  let cells = (0..<table.numberOfRows).map { rect(table.convert(table.frameOfCell(atColumn: 0, row: $0), to: view)) }
  return tableParts(scroll).merging(["firstCells": cells]) { $1 }
}

private func probes(_ one: TableCase) -> (NSView) -> [String: Probe] {
  { view in
    var probes: [String: Probe] = ["view": .color(view.bounds.width - 20, view.bounds.height - 6), "edge": .extent(view.bounds.width - 60, view.bounds.height - 0.5)]
    guard let scroll = scrollView(in: view), let table = scroll.documentView as? NSTableView else { return probes }
    let row = { (at: Int) in table.convert(table.rect(ofRow: at), to: view) }
    let clear = table.convert(table.rect(ofColumn: 0), to: view).maxX - 20
    if let header = table.headerView { probes["headerLine"] = .extent(clear, header.convert(header.bounds, to: view).maxY - 0.5) }
    probes["rowLine"] = .extent(clear, row(0).maxY - 0.5)
    if one.open != nil { probes["arrow"] = .mark(NSRect(x: 12, y: row(1).minY + 4, width: 12, height: 16), background: (clear, row(1).midY)) }
    return probes
  }
}

/// The number that names the second column for what the application says of it.
private func places(_ one: TableCase) -> [String: Int] {
  var found: [String: Int] = one.width == nil ? [:] : ["kept": 1]
  if let side = one.side { found[side == .center ? "at-middle" : "at-end"] = 1 }
  return found
}

private func given(_ one: TableCase) -> Facts {
  let shown = one.open == nil ? entries : one.open == true ? outline + (outline[1].kids ?? []) : outline
  let tree: (Entry) -> [String: Int] = { places(one).merging(["children": $0.kids == nil ? 0 : 1, "depth": one.open == true && $0.name == "Gamma" ? 1 : 0]) { $1 }.filter { $0.value != 0 } }
  let states: (Entry) -> [String] = { (one.selected.contains($0.id) ? ["selected"] : []) + (one.open == true && $0.kids != nil ? ["expanded"] : []) }
  return [
    "header": ["Name", "Size"].enumerated().map { at, title in
      let sorted = at == 0 ? one.order : nil
      var column: Facts = ["kind": "table-column", "slots": ["label": [title]], "state": sorted == nil ? [] : ["selected"], "numbers": sorted.map { ["ascending": $0 == .forward ? 1 : 0] } ?? [:]]
      if at == 1, let width = one.width { column["width"] = width }
      return column
    },
    "content": shown.map { entry in
      let last: Any = one.width.map { ["text": entry.size, "width": $0] as Facts } ?? entry.size
      return ["kind": "table-row", "state": states(entry), "numbers": tree(entry), "slots": ["content": [entry.name, last]]] as Facts
    },
  ]
}

private let columnCases = [
  TableCase(name: "columns"), TableCase(name: "columns-chosen", selected: ["Beta"]), TableCase(name: "columns-forward", order: .forward),
  TableCase(name: "columns-wide", width: 60), TableCase(name: "columns-striped", striped: true), TableCase(name: "columns-unstriped", striped: false),
  TableCase(name: "columns", style: "bordered"), TableCase(name: "columns-striped", style: "bordered", striped: true),
  TableCase(name: "columns-unstriped", style: "bordered", striped: false), TableCase(name: "columns-chosen", style: "bordered", selected: ["Beta"]),
  TableCase(name: "columns-reverse", order: .reverse), TableCase(name: "columns-open", open: true), TableCase(name: "columns-closed", open: false),
  TableCase(name: "columns-end", side: .trailing), TableCase(name: "columns-middle", side: .center), TableCase(name: "columns-numeric", side: .numeric),
]

let tableOfColumnsSpecs: [Spec] = columnCases.map { one in
  var counts: Facts = places(one)
  counts["fills"] = 1
  if one.striped != false { counts["striped"] = 1 }
  if one.style == "bordered" { counts["bordered"] = 1 }
  if one.open != nil { counts["outline"] = 1 }
  return Spec(
    kind: "table", variant: one.style == "inset" ? nil : "full-width", source: "SwiftUI.Table", part: one.name, probes: probes(one), given: given(one), counts: counts,
    stage: { stage(one, $0) }, make: { NSView() })
}
