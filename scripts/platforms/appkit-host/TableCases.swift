// The tables the host draws: the four styles, their header, and how rows show that they are
// selected, striped or a group. Core Animation draws them, as on the screen: AppKit joins
// neighbouring selected rows and mixes the colors of a sidebar only there.
import AppKit

private struct TableCase {
  var name: String? = nil
  var style: NSTableView.Style = .inset
  var selected: IndexSet = []
  var focused = false
  var groups: Set<Int> = []
  var striped = false
  var grid: NSTableView.GridLineStyle = []
  var header = true
  /// The first column's rows are sorted, upwards or downwards.
  var ascending: Bool? = nil
  var rowSize: NSTableView.RowSizeStyle? = nil
  /// The rows are as high as what stands in them, the second one with a text in two lines.
  var fitted = false
  /// The group rows stay at the top while the rows under them scroll.
  var floats = false
}

private let columnWidth: CGFloat = 80
private let rows = [["Alpha", "1 KB"], ["Beta", "2 KB"], ["Gamma", "3 KB"]]
/// The side of the block in the second row of a table whose rows are as high as what they hold.
private let tall: CGFloat = 40

private final class Rows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
  let groups: Set<Int>
  let fitted: Bool
  init(_ one: TableCase) { (groups, fitted) = (one.groups, one.fitted) }
  func numberOfRows(in table: NSTableView) -> Int { rows.count }
  func tableView(_ table: NSTableView, isGroupRow row: Int) -> Bool { groups.contains(row) }
  func tableView(_ table: NSTableView, viewFor column: NSTableColumn?, row: Int) -> NSView? {
    let cell = NSTableCellView()
    if fitted { return filled(cell, column.flatMap(table.tableColumns.firstIndex) ?? 0, row) }
    let label = NSTextField(labelWithString: rows[row][column.flatMap(table.tableColumns.firstIndex) ?? 0])
    label.translatesAutoresizingMaskIntoConstraints = false
    cell.addSubview(label)
    cell.textField = label
    NSLayoutConstraint.activate([
      label.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 2),
      label.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
    ])
    return cell
  }
  /// A view that gives its cell its height: a block in the second row, a text elsewhere.
  private func filled(_ cell: NSTableCellView, _ column: Int, _ row: Int) -> NSView {
    let isBlock = row == 1 && column == 0
    let view = isBlock ? blockView(tall, tall).sized() : NSTextField(labelWithString: rows[row][column])
    view.translatesAutoresizingMaskIntoConstraints = false
    cell.addSubview(view)
    // The text beside the block is not as high as it, and stands in the middle as in other rows.
    let sides = row == 1 && !isBlock ? [view.centerYAnchor.constraint(equalTo: cell.centerYAnchor)] : [view.topAnchor.constraint(equalTo: cell.topAnchor), view.bottomAnchor.constraint(equalTo: cell.bottomAnchor)]
    NSLayoutConstraint.activate([view.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 2)] + sides)
    return cell
  }
}
private var keptRows: [Rows] = []

private func table(_ one: TableCase) -> NSTableView {
  let table = NSTableView()
  table.style = one.style
  for name in ["Name", "Size"] {
    let column = NSTableColumn(identifier: .init(name))
    column.title = name
    column.width = columnWidth
    table.addTableColumn(column)
  }
  let source = Rows(one)
  keptRows.append(source)
  table.dataSource = source
  table.delegate = source
  table.allowsMultipleSelection = true
  // A group row that floats covers the rows under it.
  table.floatsGroupRows = one.floats
  table.usesAlternatingRowBackgroundColors = one.striped
  table.gridStyleMask = one.grid
  if let size = one.rowSize { table.rowSizeStyle = size }
  table.usesAutomaticRowHeights = one.fitted
  if !one.header { table.headerView = nil }
  if let ascending = one.ascending {
    table.setIndicatorImage(NSImage(named: ascending ? "NSAscendingSortIndicator" : "NSDescendingSortIndicator"), in: table.tableColumns[0])
    table.highlightedTableColumn = table.tableColumns[0]
  }
  table.reloadData()
  table.selectRowIndexes(one.selected, byExtendingSelection: false)
  return table
}

private func stage(_ one: TableCase, _ scene: Scene) -> Staged {
  let table = table(one)
  let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 240, height: 130))
  scroll.hasVerticalScroller = false
  scroll.documentView = table
  return stagedLayers(scroll, in: scene, focus: one.focused ? table : nil)
}

/// A view with a size of its own, alone in a window that lays it out and never shows it, for
/// Core Animation to draw. With `focus` that view takes the keys.
func stagedLayers(_ view: NSView, in scene: Scene, style: NSWindow.StyleMask = [.titled], focus: NSView? = nil) -> Staged {
  let window = host(view, in: scene, style: style) { $0.frame.size }
  if let focus { window.makeFirstResponder(focus) }
  settle(window)
  window.displayIfNeeded()
  return Staged(window: window, frame: view, layers: [view])
}

/// The rects AppKit gives the columns and rows, from the top left of the scroll view.
func tableParts(_ scroll: NSScrollView) -> Facts {
  guard let table = scroll.documentView as? NSTableView else { return [:] }
  let inside = { (area: NSRect, view: NSView) in rect(view.convert(area, to: scroll)) }
  var facts: Facts = [
    "rows": (0..<table.numberOfRows).map { inside(table.rect(ofRow: $0), table) },
    "columns": (0..<table.numberOfColumns).map { inside(table.rect(ofColumn: $0), table) },
    "cells": (0..<table.numberOfColumns).map { inside(table.frameOfCell(atColumn: $0, row: 1), table) },
    "rowHeight": number(table.rowHeight), "spacing": size(table.intercellSpacing),
  ]
  if let header = table.headerView {
    facts["header"] = inside(header.bounds, header)
    facts["titles"] = table.tableColumns.enumerated().map { at, column in
      inside(column.headerCell.titleRect(forBounds: header.headerRect(ofColumn: at)), header)
    }
    if let font = table.tableColumns[0].headerCell.font { facts["titleFont"] = describe(font) }
  }
  let floating = (0..<table.numberOfRows).filter { table.rowView(atRow: $0, makeIfNecessary: false)?.isFloating == true }
  if !floating.isEmpty { facts["floating"] = floating }
  if let outline = table as? NSOutlineView { facts.merge(outlineParts(outline, in: scroll)) { $1 } }
  if table.numberOfRows > 1, let field = (table.view(atColumn: 0, row: 1, makeIfNecessary: true) as? NSTableCellView)?.textField, let font = field.font {
    facts["font"] = describe(font)
  }
  return facts
}

/// The header with its lines, a row and its band, and the chosen rows as one filled shape.
private func tableProbes(_ one: TableCase) -> (NSView) -> [String: Probe] {
  { view in
    guard let scroll = view as? NSScrollView, let table = scroll.documentView as? NSTableView else { return [:] }
    let row = { (at: Int) in table.convert(table.rect(ofRow: at), to: scroll) }
    let column = table.convert(table.rect(ofColumn: 0), to: scroll)
    let end = scroll.bounds.width - 20
    var probes: [String: Probe] = ["view": .color(end, scroll.bounds.height - 1)]
    if let header = table.headerView {
      let height = header.frame.height
      probes["header"] = .color(end, height / 2)
      probes["headerLine"] = .extent(end, height - 0.5)
      probes["columnLine"] = .extent(column.maxX - 0.25, height / 2)
      probes["title"] = .mark(NSRect(x: column.minX + 5, y: 4, width: 36, height: height - 8), background: nil)
      if !one.grid.isEmpty { probes["gridStart"] = .extent(column.minX - 0.5, row(1).midY) }
      if one.ascending != nil { probes["sort"] = .mark(NSRect(x: column.maxX - 20, y: 4, width: 17, height: height - 8), background: nil) }
    }
    let ink = NSRect(x: column.minX + 5, y: row(1).minY + 4, width: 40, height: 16)
    probes["rowInk"] = .mark(ink, background: nil)
    if let first = one.selected.first, let last = one.selected.last {
      let area = row(first).union(row(last))
      probes["chosen"] = .fill(area.insetBy(dx: 0, dy: -2), background: (end, row(0).minY - 3))
      probes["chosenInk"] = .markOnFill(ink)
      probes["corner"] = .corner(fill: (end - 100, area.midY), column: end - 100)
      probes["chosenFill"] = .color(end, area.minY + 6)
      probes["chosenLine"] = .extent(end, row(first).maxY - 0.25)
      probes["chosenLineBelow"] = .extent(end, row(first).maxY + 0.25)
    }
    if one.striped {
      probes["band"] = .fill(row(1).insetBy(dx: 0, dy: -2), background: (end, row(0).midY))
      probes["bandFill"] = .color(end, row(1).midY)
    }
    if !one.grid.isEmpty {
      probes["gridRow"] = .extent(end, row(0).maxY - 0.5)
      probes["gridColumn"] = .extent(column.maxX - 0.5, row(0).midY)
    }
    if let group = one.groups.first {
      probes["groupLine"] = .extent(end, row(group).maxY - 0.5)
      probes["groupInk"] = .mark(row(group).insetBy(dx: 5, dy: 4), background: nil)
      if one.floats {
        // It stands at the edge of the rows, wherever its own place is, with a line of two halves.
        let below = row(group).height + (table.headerView?.frame.height ?? 0)
        probes["floatEdge"] = .color(end, below - 0.75)
        probes["floatEdgeBelow"] = .color(end, below - 0.25)
      }
    }
    return probes
  }
}

private let styleNames: [NSTableView.Style: String] = [.plain: "plain", .fullWidth: "full-width", .sourceList: "source-list"]

private let rowSizes: [NSTableView.RowSizeStyle: String] = [.small: "small", .medium: "medium", .large: "large"]

private func cells(_ row: [String], isGroup: Bool, hasBlock: Bool) -> [Facts] {
  let shown = isGroup ? [row[0]] : row
  return shown.enumerated().map { at, text in hasBlock && at == 0 ? ["holds": [block(tall, tall)], "width": columnWidth] : ["text": text, "width": columnWidth] }
}

private func given(_ one: TableCase) -> Facts {
  var slots: Facts = [
    "content": rows.enumerated().map { at, row in
      let isGroup = one.groups.contains(at)
      let size = one.rowSize.flatMap { rowSizes[$0] }
      return [
        "kind": "table-row", "size": size ?? "", "state": one.selected.contains(at) ? ["selected"] : [], "numbers": isGroup ? (one.floats ? ["group": 1, "floating": 1] : ["group": 1]) : [:],
        "slots": ["content": cells(row, isGroup: isGroup, hasBlock: one.fitted && at == 1)],
      ] as Facts
    }
  ]
  if one.header {
    slots["header"] = ["Name", "Size"].enumerated().map { at, title in
      let sorted = at == 0 ? one.ascending : nil
      return [
        "kind": "table-column", "width": columnWidth, "slots": ["label": [title]], "state": sorted == nil ? [] : ["selected"],
        "numbers": sorted.map { ["ascending": $0 ? 1 : 0] } ?? [:],
      ] as Facts
    }
  }
  return slots
}

private let styles: [NSTableView.Style] = [.inset, .plain, .fullWidth, .sourceList]
private let tableCases: [TableCase] = styles.flatMap { style in
  [
    TableCase(style: style), TableCase(name: "chosen", style: style, selected: [1]),
    TableCase(name: "chosen", style: style, selected: [1], focused: true),
    TableCase(name: "chosen-two", style: style, selected: [1, 2]),
    TableCase(name: "chosen-two", style: style, selected: [1, 2], focused: true),
    TableCase(name: "group", style: style, groups: [0]), TableCase(name: "no-header", style: style, header: false),
    TableCase(name: "grid", style: style, grid: [.solidHorizontalGridLineMask, .solidVerticalGridLineMask]),
  ]
} + [
  TableCase(name: "striped", striped: true), TableCase(name: "striped", style: .plain, striped: true), TableCase(name: "striped", style: .fullWidth, striped: true),
  TableCase(name: "ascending", ascending: true), TableCase(name: "descending", ascending: false),
  TableCase(name: "small-rows", rowSize: .small), TableCase(name: "medium-rows", rowSize: .medium), TableCase(name: "large-rows", rowSize: .large),
  TableCase(name: "grid-rows", style: .plain, grid: [.solidHorizontalGridLineMask]), TableCase(name: "grid-columns", style: .plain, grid: [.solidVerticalGridLineMask]),
  TableCase(name: "fitted", fitted: true), TableCase(name: "fitted", style: .plain, fitted: true),
  TableCase(name: "group-floats", groups: [0], floats: true), TableCase(name: "group-floats", style: .plain, groups: [0], floats: true),
  TableCase(name: "striped-chosen", selected: [1], focused: true, striped: true),
]

let tableSpecs: [Spec] = tableCases.map { one in
  var counts: Facts = [:]
  if one.striped { counts["striped"] = 1 }
  if one.fitted { counts["fitted-rows"] = 1 }
  if one.grid.contains(.solidHorizontalGridLineMask) { counts["row-lines"] = 1 }
  if one.grid.contains(.solidVerticalGridLineMask) { counts["column-lines"] = 1 }
  return Spec(
    kind: "table", variant: styleNames[one.style], source: "NSTableView.Style", states: [one.focused ? ["focused"] : []], part: one.name,
    probes: tableProbes(one), given: given(one), counts: counts, stage: { stage(one, $0) }, make: { NSView() })
}
