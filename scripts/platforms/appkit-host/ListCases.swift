// The lists of SwiftUI the host draws. SwiftUI makes each one from a table view of AppKit, which
// tells where its rows stand; the texts are SwiftUI's own.
import AppKit
import SwiftUI

private enum Style: String, CaseIterable { case inset, plain, sidebar, bordered }

private struct ListCase {
  var name: String? = nil
  var style: Style = .inset
  var selected: Set<String> = []
  var focused = false
  var sections = true
  var footer = true
  /// The first row has a second text at its end.
  var ends = false
}

private let rows = ["Alpha", "Beta", "Gamma", "Delta"]
private let end = "HHH"

private struct Page: View {
  let one: ListCase
  @State var selected: Set<String>
  var body: some View {
    let list = List(selection: $selected) {
      if one.sections {
        Section { row(0); row(1) } header: { Text("Fruit") } footer: { if one.footer { Text("Foot") } }
        Section("More") { row(2); row(3) }
      } else {
        row(0); row(1); row(2); row(3)
      }
    }
    switch one.style {
    case .inset: list.listStyle(.inset)
    case .plain: list.listStyle(.plain)
    case .sidebar: list.listStyle(.sidebar)
    case .bordered: list.listStyle(.bordered)
    }
  }
  @ViewBuilder private func row(_ at: Int) -> some View {
    if one.ends && at == 0 {
      HStack(spacing: 0) { Text(rows[at]); Spacer(minLength: 0); Text(end) }.tag(rows[at])
    } else {
      Text(rows[at]).tag(rows[at])
    }
  }
}

func tableView(in view: NSView) -> NSTableView? {
  (view as? NSTableView) ?? view.subviews.lazy.compactMap(tableView).first
}

/// The rects of the rows, headers and footers from the top left of the list.
func rowRects(_ view: NSView) -> [NSRect] {
  guard let table = tableView(in: view) else { return [] }
  return (0..<table.numberOfRows).map { place(table.convert(table.rect(ofRow: $0), to: view), in: view) }
}

private func place(_ area: NSRect, in frame: NSView) -> NSRect {
  NSRect(x: area.minX, y: frame.isFlipped ? area.minY : frame.bounds.height - area.maxY, width: area.width, height: area.height)
}

private func stage(_ one: ListCase, _ scene: Scene) -> Staged {
  let size = NSSize(width: 220, height: one.sections ? 230 : 160)
  let view = NSHostingView(rootView: Page(one: one, selected: one.selected).frame(width: size.width, height: size.height))
  view.frame = NSRect(origin: .zero, size: size)
  return focusedTable(stagedLayers(view, in: scene), view, one.focused)
}

/// The list after its table got the keyboard, when it shall have it.
func focusedTable(_ staged: Staged, _ view: NSView, _ focused: Bool) -> Staged {
  guard focused, let table = tableView(in: view) else { return staged }
  staged.window.makeFirstResponder(table)
  settle(staged.window)
  return Staged(window: staged.window, frame: view, layers: [view])
}

/// The texts and what stands behind them. The first header floats at the top edge.
private func listProbes(_ one: ListCase) -> (NSView) -> [String: Probe] {
  { view in
    let rects = rowRects(view)
    let end = view.bounds.width - 24
    let ink = { (at: Int) in NSRect(x: 5, y: rects[at].minY + 3, width: 60, height: rects[at].height - 6) }
    let first = one.sections ? 1 : 0
    var probes: [String: Probe] = [
      "view": .color(end, view.bounds.height - 3), "border": .extent(end, view.bounds.height - 0.5), "rowInk": .mark(ink(first), background: nil),
      "line": .extent(end, rects[first].maxY - 0.5),
    ]
    if one.ends { probes["end"] = .mark(NSRect(x: 160, y: rects[0].minY + 3, width: 58, height: rects[0].height - 6), background: nil) }
    if one.sections {
      // The list of a sidebar shows no footers.
      let header = one.footer && one.style != .sidebar ? 4 : 3
      probes["header"] = .mark(ink(header), background: nil)
      probes["headerLine"] = .extent(end, rects[header].maxY - 0.5)
      probes["firstLine"] = .color(end, 27.25 + (one.style == .bordered ? 1 : 0))
      probes["firstLineBelow"] = .color(end, 27.75 + (one.style == .bordered ? 1 : 0))
      probes["firstLineEdge"] = .color(view.bounds.width - 3, 27.25 + (one.style == .bordered ? 1 : 0))
      probes["firstLineEdgeBelow"] = .color(view.bounds.width - 3, 27.75 + (one.style == .bordered ? 1 : 0))
    }
    if !one.selected.isEmpty {
      let chosen = rects[first + 1]
      probes["chosenFill"] = .color(end, chosen.minY + 6)
      probes["chosenInk"] = .markOnFill(ink(first + 1).insetBy(dx: 7, dy: 1))
      probes["chosen"] = .fill(chosen.insetBy(dx: 0, dy: -2), background: (end, rects[first].minY + 2))
      probes["joint"] = .extent(end, chosen.maxY - 0.5)
    }
    return probes
  }
}

/// The width of the first text of a row, up to the one at its end.
private func room(_ style: Style) -> CGFloat {
  let sides: CGFloat = switch style { case .inset, .sidebar: 32; case .plain: 17; case .bordered: 14 }
  // SwiftUI rounds the width of a text up to a pixel of the picture that is compared.
  let last = NSAttributedString(string: end, attributes: [.font: NSFont.systemFont(ofSize: 13)]).size().width
  return 220 - sides - ceil(last * 2) / 2
}

private func given(_ one: ListCase) -> Facts {
  let row = { (at: Int) in
    ["kind": "list-row", "state": one.selected.contains(rows[at]) ? ["selected"] : [], "slots": ["content": one.ends && at == 0 ? [["text": rows[at], "width": room(one.style)] as Facts, end] : [rows[at]]]] as Facts
  }
  if !one.sections { return ["content": rows.indices.map(row)] }
  var first: Facts = ["title": ["Fruit"], "content": [row(0), row(1)]]
  if one.footer { first["footer"] = ["Foot"] }
  return ["content": [
    ["kind": "list-section", "slots": first] as Facts,
    ["kind": "list-section", "slots": ["title": ["More"], "content": [row(2), row(3)]] as Facts] as Facts,
  ]]
}

private let listCases: [ListCase] = Style.allCases.flatMap { style in
  [
    ListCase(name: "sections", style: style), ListCase(name: "headers", style: style, footer: false),
    ListCase(name: "sections-chosen", style: style, selected: ["Beta"]),
    ListCase(style: style, sections: false), ListCase(name: "chosen", style: style, selected: ["Beta", "Gamma"], sections: false),
    ListCase(name: "chosen", style: style, selected: ["Beta", "Gamma"], focused: true, sections: false),
    ListCase(name: "one", style: style, selected: ["Beta"], sections: false),
    ListCase(name: "ends", style: style, sections: false, ends: true),
  ]
}

/// The texts from the top down.
private func read(_ one: ListCase) -> [String] {
  if !one.sections { return one.ends ? [rows[0], end] + rows.dropFirst() : rows }
  let footer = one.footer && one.style != .sidebar ? ["Foot"] : []
  return ["Fruit", rows[0], rows[1]] + footer + ["More", rows[2], rows[3]]
}

let listSpecs: [Spec] = listCases.map { one in
  Spec(
    kind: "list", variant: one.style == .inset ? nil : one.style.rawValue, source: "SwiftUI.List",
    states: [one.focused ? ["focused"] : []], part: one.name, probes: listProbes(one), given: given(one),
    words: { view in rowRects(view).enumerated().flatMap { at, area in
      // The header that floats at the top leaves its place in the list.
      let y = one.sections && at == 0 && one.style != .sidebar ? (one.style == .bordered ? 1 : 0) : area.minY
      let word = NSRect(x: 6, y: y + 4, width: 60, height: area.height - 6)
      // The first row has a second text at its end.
      return one.ends && at == 0 ? [word, word.offsetBy(dx: view.frame.width - 72, dy: 0)] : [word]
    } },
    reads: read(one),
    // A sidebar leaves the footer of a section out.
    unshown: one.sections && one.style == .sidebar ? 1 : 0,
    stage: { stage(one, $0) }, make: { NSView() })
}
