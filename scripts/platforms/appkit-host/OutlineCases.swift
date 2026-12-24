// The tables whose rows hold others: AppKit's outline in its four styles, how far a row goes in, where
// its arrow stands, and the color that the icon of a row takes from its tint.
import AppKit

private final class Node: NSObject {
  let name: String
  let size: String
  let inner: [Node]
  let isOpen: Bool
  init(_ name: String, _ size: String, isOpen: Bool = false, _ inner: [Node] = []) { (self.name, self.size, self.isOpen, self.inner) = (name, size, isOpen, inner) }
}
private let nodes = [
  Node("Alpha", "1 KB"), Node("Beta", "2 KB", isOpen: true, [Node("Gamma", "3 KB", isOpen: true, [Node("Delta", "4 KB")])]), Node("Epsilon", "5 KB", [Node("Zeta", "6 KB")]),
]
/// The rows on show: each node with how deep it stands.
private func shown(_ list: [Node], _ depth: Int = 0) -> [(node: Node, depth: Int)] { list.flatMap { [($0, depth)] + ($0.isOpen ? shown($0.inner, depth + 1) : []) } }

private struct OutlineCase {
  var name: String
  var style: NSTableView.Style = .inset
  var perLevel: CGFloat? = nil
  var followsCell = true
  var icons = false
  var selected: Int? = nil
}
/// Narrow enough for every style, or AppKit makes them narrower itself.
private let widths: [CGFloat] = [116, 60]
private let side: CGFloat = 14
private let teal = NSColor(srgbRed: 0, green: 0.5, blue: 0.5, alpha: 1)
/// What the delegate answers for the rows with icons, from the first one on.
private let tints: [NSTintConfiguration?] = [nil, .monochrome, .init(fixedColor: teal), .init(preferredColor: teal), .default]

private final class Source: NSObject, NSOutlineViewDataSource, NSOutlineViewDelegate {
  let icons: Bool
  init(icons: Bool) { self.icons = icons }
  private func inner(_ item: Any?) -> [Node] { (item as? Node)?.inner ?? nodes }
  func outlineView(_: NSOutlineView, numberOfChildrenOfItem item: Any?) -> Int { inner(item).count }
  func outlineView(_: NSOutlineView, child index: Int, ofItem item: Any?) -> Any { inner(item)[index] }
  func outlineView(_: NSOutlineView, isItemExpandable item: Any) -> Bool { !inner(item).isEmpty }
  func outlineView(_: NSOutlineView, tintConfigurationForItem item: Any) -> NSTintConfiguration? {
    icons ? shown(nodes).firstIndex { $0.node === item as? Node }.flatMap { tints[$0] } : nil
  }
  func outlineView(_ outline: NSOutlineView, viewFor column: NSTableColumn?, item: Any) -> NSView? {
    guard let node = item as? Node else { return nil }
    let isFirst = column === outline.outlineTableColumn
    let cell = NSTableCellView()
    let label = NSTextField(labelWithString: isFirst ? node.name : node.size)
    cell.textField = label
    var start: CGFloat = 2
    if icons, isFirst {
      let image = blockImage(side)
      image.isTemplate = true
      let picture = NSImageView(image: image)
      picture.frame = NSRect(x: 2, y: 5, width: side, height: side)
      cell.addSubview(picture)
      cell.imageView = picture
      start += side + 8
    }
    label.translatesAutoresizingMaskIntoConstraints = false
    cell.addSubview(label)
    NSLayoutConstraint.activate([label.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: start), label.centerYAnchor.constraint(equalTo: cell.centerYAnchor)])
    return cell
  }
}
private var kept: [Source] = []

private func stage(_ one: OutlineCase, _ scene: Scene) -> Staged {
  let outline = NSOutlineView()
  outline.style = one.style
  for (name, width) in zip(["Name", "Size"], widths) {
    let column = NSTableColumn(identifier: .init(name))
    column.title = name
    column.width = width
    outline.addTableColumn(column)
  }
  outline.outlineTableColumn = outline.tableColumns[0]
  outline.autoresizesOutlineColumn = false
  outline.columnAutoresizingStyle = .noColumnAutoresizing
  outline.indentationMarkerFollowsCell = one.followsCell
  if let level = one.perLevel { outline.indentationPerLevel = level }
  let source = Source(icons: one.icons)
  kept.append(source)
  outline.dataSource = source
  outline.delegate = source
  outline.reloadData()
  for (node, _) in shown(nodes) where node.isOpen { outline.expandItem(node) }
  if let row = one.selected { outline.selectRowIndexes([row], byExtendingSelection: false) }
  let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 240, height: 170))
  scroll.hasVerticalScroller = false
  scroll.documentView = outline
  return stagedLayers(scroll, in: scene, focus: one.selected == nil ? nil : outline)
}

/// Where the first cell of each row and its arrow stand, from the top left of the scroll view.
func outlineParts(_ outline: NSOutlineView, in scroll: NSScrollView) -> Facts {
  let inside = { (area: NSRect) in rect(outline.convert(area, to: scroll)) }
  let rows = 0..<outline.numberOfRows
  return ["firstCells": rows.map { inside(outline.frameOfCell(atColumn: 0, row: $0)) }, "arrows": rows.map { inside(outline.frameOfOutlineCell(atRow: $0)) }, "perLevel": number(outline.indentationPerLevel)]
}

private func probes(_ one: OutlineCase) -> (NSView) -> [String: Probe] {
  { view in
    guard let scroll = view as? NSScrollView, let outline = scroll.documentView as? NSOutlineView else { return [:] }
    var found: [String: Probe] = [:]
    for (row, name) in [(1, "arrowOpen"), (2, "arrowInner"), (4, "arrowClosed")] {
      found[name] = .mark(outline.convert(outline.frameOfOutlineCell(atRow: row), to: scroll).insetBy(dx: -2, dy: 0), background: nil)
    }
    if one.icons {
      for row in 0..<outline.numberOfRows {
        let cell = outline.convert(outline.frameOfCell(atColumn: 0, row: row), to: scroll)
        found["icon\(row)"] = .color(cell.minX + 2 + side / 2, cell.midY)
      }
    }
    return found
  }
}

private let styleNames: [NSTableView.Style: String] = [.plain: "plain", .fullWidth: "full-width", .sourceList: "source-list"]

private func given(_ one: OutlineCase) -> Facts {
  [
    "header": zip(["Name", "Size"], widths).map { ["kind": "table-column", "width": $1, "slots": ["label": [$0]]] as Facts },
    "content": shown(nodes).enumerated().map { at, row in
      // Only a fixed color shows, only in a sidebar, and not on the color of a chosen row.
      let isTinted = at == 2 && one.style == .sourceList && one.selected != at
      let picture: Facts = ["block": ["width": number(side), "height": number(side), "color": isTinted ? "#008080" : "ink"]]
      let name: Any = one.icons ? ["holds": [["kind": "icon-label", "slots": ["icon": [picture], "label": [row.node.name]]] as Facts], "width": widths[0]] as Facts : ["text": row.node.name, "width": widths[0]] as Facts
      let tree = ["depth": row.depth, "children": row.node.inner.isEmpty ? 0 : 1].filter { $0.value != 0 }
      return [
        "kind": "table-row", "state": (row.node.isOpen ? ["expanded"] : []) + (one.selected == at ? ["selected"] : []),
        "numbers": tree, "slots": ["content": [name, ["text": row.node.size, "width": widths[1]] as Facts]],
      ] as Facts
    },
  ]
}

private let outlineCases: [OutlineCase] = [NSTableView.Style.inset, .plain, .fullWidth, .sourceList].map { OutlineCase(name: "outline", style: $0) } + [
  OutlineCase(name: "outline-wide", perLevel: 30), OutlineCase(name: "outline-flat", perLevel: 0), OutlineCase(name: "outline-at-start", followsCell: false), OutlineCase(name: "outline-at-start", style: .sourceList, followsCell: false),
  OutlineCase(name: "outline-icons", icons: true), OutlineCase(name: "outline-icons", style: .sourceList, icons: true), OutlineCase(name: "outline-icons-chosen", style: .sourceList, icons: true, selected: 0), OutlineCase(name: "outline-tint-chosen", style: .sourceList, icons: true, selected: 2),
  OutlineCase(name: "outline-icons-chosen", icons: true, selected: 0),
]

let outlineSpecs: [Spec] = outlineCases.map { one in
  var counts: Facts = ["tree": 1]
  if let level = one.perLevel { counts["per-level"] = level }
  if !one.followsCell { counts["arrows-at-start"] = 1 }
  return Spec(
    kind: "table", variant: styleNames[one.style], source: "NSOutlineView", states: [one.selected == nil ? [] : ["focused"]], part: one.name,
    probes: probes(one), given: given(one), counts: counts, stage: { stage(one, $0) }, make: { NSView() })
}
