// SwiftUI.Table where the window is wide enough for its columns: the header, a chosen row and
// the arrow of a sorted column.
import SwiftUI

private struct Entry: Identifiable {
  let id: Int
  let name: String
  let color: String
  var children: [Entry]? = nil
}

private let entries = [
  Entry(id: 0, name: "One", color: "Red"), Entry(id: 1, name: "Two", color: "Blue"),
  Entry(id: 2, name: "Three", color: "Green"),
]

/// A table in the regular width of an iPad, without the insets of a safe area.
private func wide<Content: View>(_ table: Content) -> UIView {
  let view = hosted(table.environment(\.horizontalSizeClass, .regular), size: CGSize(width: 480, height: 240))
  view.traitOverrides.horizontalSizeClass = .regular
  return view
}

private func cells(_ one: String, _ two: String, state: [String] = [], numbers: Facts = [:]) -> Facts {
  inner("table-row", state: state, ["content": [one, two]]).merging(["numbers": numbers]) { $1 }
}

private func columns(_ numbers: Facts = [:]) -> Facts {
  inner("table-row", variant: "header", ["content": ["Name", "Color"]]).merging(["numbers": numbers]) { $1 }
}

private func sorted(_ order: SortOrder) -> UIView {
  wide(Table(entries, sortOrder: .constant([KeyPathComparator(\Entry.name, order: order)])) {
    TableColumn("Name", value: \.name)
    TableColumn("Color", value: \.color)
  })
}

private let three = [cells("One", "Red"), cells("Two", "Blue"), cells("Three", "Green")]

private let nested = [
  Entry(id: 0, name: "One", color: "Red", children: [Entry(id: 3, name: "Four", color: "Gray")]), entries[1],
]

@TableColumnBuilder<Entry, Never>
private var plain: some TableColumnContent<Entry, Never> {
  TableColumn("Name", value: \.name)
  TableColumn("Color", value: \.color)
}

let tableSpecs: [Spec] = [
  Spec(kind: "table", variant: nil, source: "SwiftUI.Table(_:columns:)",
       slots: ["content": [columns()] + three], make: { wide(Table(entries) { plain }) }),
  Spec(kind: "table", variant: nil, example: "selected", source: "SwiftUI.Table(_:selection:columns:)",
       slots: ["content": [columns(), cells("One", "Red"), cells("Two", "Blue", state: ["selected"]), cells("Three", "Green")]],
       make: { wide(Table(entries, selection: .constant(1)) { plain }) }),
  Spec(kind: "table", variant: nil, example: "children", source: "SwiftUI.Table(_:children:columns:)",
       slots: ["content": [columns(), cells("One", "Red", numbers: ["children": 1]), cells("Two", "Blue")]],
       make: { wide(Table(nested, children: \.children) { plain }) }),
  Spec(kind: "table", variant: nil, example: "expanded", source: "SwiftUI.DisclosureTableRow(_:isExpanded:content:)",
       slots: [
         "content": [
           columns(), cells("One", "Red", state: ["expanded"], numbers: ["children": 1]),
           cells("Four", "Gray", numbers: ["depth": 1]), cells("Two", "Blue"),
         ]
       ],
       make: {
         wide(Table(of: Entry.self) { plain } rows: {
           DisclosureTableRow(nested[0], isExpanded: .constant(true)) { TableRow(nested[0].children![0]) }
           TableRow(nested[1])
         })
       }),
  Spec(kind: "table", variant: nil, example: "ascending", source: "SwiftUI.Table(_:sortOrder:columns:)",
       slots: ["content": [columns(["ascending": 0])] + three], make: { sorted(.forward) }),
  Spec(kind: "table", variant: nil, example: "descending", source: "SwiftUI.Table(_:sortOrder:columns:)",
       slots: ["content": [columns(["descending": 0])] + three], make: { sorted(.reverse) }),
]
