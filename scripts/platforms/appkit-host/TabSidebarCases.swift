// The sidebar that SwiftUI's adaptable tab views show on macOS: a sheet of glass with a row for
// each tab, a heading over the tabs of a section, and what an app puts around the rows.
import AppKit
import SwiftUI

private struct SidebarCase {
  var name: String
  var selected = 0
  var focused = false
  /// A header, a footer and a bar at the bottom.
  var around = false
}

private let area = NSSize(width: 420, height: 300)

private struct Sidebar: View {
  let one: SidebarCase
  @State var selected: Int
  private var page: some View {
    Color(nsColor: blockColor).frame(width: 40, height: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
  }
  private func icon(_ size: CGFloat, _ title: String) -> some View {
    Label { Text(title) } icon: { Image(nsImage: blockImage(size)) }
  }
  var body: some View {
    let tabs = TabView(selection: $selected) {
      Tab(value: 0) { page } label: { icon(16, "One") }
      Tab(value: 1) { page } label: { icon(10, "Two") }.badge(3)
      Tab(value: 2) { page } label: { Text("Plain") }
      TabSection("More") { Tab(value: 3) { page } label: { Text("Three") }.badge("New") }
    }.tabViewStyle(.sidebarAdaptable)
    if one.around {
      tabs.tabViewSidebarHeader { Text("Head") }.tabViewSidebarFooter { Text("Foot") }.tabViewSidebarBottomBar { Text("Bottom") }
    } else {
      tabs
    }
  }
}

private func table(in view: NSView) -> NSTableView? {
  (view as? NSTableView) ?? view.subviews.lazy.compactMap(table).first
}

private func staged(_ one: SidebarCase, _ scene: Scene) -> Staged {
  let view = NSHostingView(rootView: Sidebar(one: one, selected: one.selected).frame(width: area.width, height: area.height))
  view.frame = NSRect(origin: .zero, size: area)
  let staged = stagedLayers(view, in: scene)
  guard one.focused, let table = table(in: view) else { return staged }
  staged.window.makeFirstResponder(table)
  settle(staged.window)
  return Staged(window: staged.window, frame: view, layers: [view])
}

/// The tops of the rows: One, Two, Plain, Three.
private func tops(_ one: SidebarCase) -> [CGFloat] {
  [18, 50, 82, 146].map { $0 + (one.around ? 32 : 0) }
}

private func probes(_ one: SidebarCase) -> [String: Probe] {
  let rows = tops(one)
  let ink = { (at: Int, x: CGFloat, width: CGFloat) in NSRect(x: x, y: rows[at] + 6, width: width, height: 20) }
  let icon = { (at: Int) in Probe.extent(37, rows[at] + 16) }
  let other = one.selected == 0 ? 1 : 0
  let badge = one.selected == 1 ? 1 : 3
  var probes: [String: Probe] = [
    "glass": .extent(100, 240), "icon": icon(0), "smallIcon": icon(1), "chosen": .fill(NSRect(x: 12, y: rows[one.selected] - 4, width: 132, height: 40), background: (13, 240)),
    "ink": .mark(ink(other, 52, 40), background: nil), "plainInk": .mark(ink(2, 22, 60), background: nil), "badge": .mark(ink(other == 1 ? 1 : 3, 100, 36), background: nil),
    "chosenInk": .markOnFill(ink(one.selected, one.selected == 3 ? 22 : 52, 40)), "chosenBadge": .markOnFill(ink(badge, 104, 30)),
    "heading": .mark(NSRect(x: 18, y: rows[3] - 18, width: 60, height: 16), background: nil), "content": .extent(168, 10),
  ]
  if one.around {
    probes["head"] = .mark(NSRect(x: 18, y: 24, width: 60, height: 20), background: nil)
    probes["foot"] = .mark(NSRect(x: 18, y: rows[3] + 38, width: 60, height: 20), background: nil)
    probes["bottomLine"] = .extent(100, 267.5)
    probes["bottom"] = .mark(NSRect(x: 12, y: 270, width: 60, height: 20), background: nil)
  }
  return probes
}

private func given(_ one: SidebarCase) -> Facts {
  func row(_ at: Int?, _ slots: Facts, _ variant: String? = nil) -> Facts {
    var row: Facts = ["kind": "tab-sidebar-item", "slots": slots]
    if let variant { row["variant"] = variant }
    if at == one.selected { row["state"] = ["selected"] }
    return row
  }
  var slots: Facts = ["content": [
    row(0, ["icon": [block(16, 16)], "label": ["One"]]), row(1, ["icon": [block(10, 10)], "label": ["Two"], "badge": ["3"]]),
    row(2, ["label": ["Plain"]]), row(nil, ["label": ["More"]], "section"), row(3, ["label": ["Three"], "badge": ["New"]]),
  ]]
  if one.around {
    slots["header"] = [row(nil, ["content": ["Head"]], "header")]
    slots["footer"] = [row(nil, ["content": ["Foot"]], "header")]
    slots["bottom-bar"] = ["Bottom"]
  }
  return ["content": [block(40, 20)], "sidebar": [["kind": "tab-sidebar", "state": one.focused ? ["focused"] : [], "slots": slots] as Facts]]
}

private func words(_ one: SidebarCase) -> [NSRect] {
  let rows = tops(one)
  let inRows = rows.enumerated().flatMap { at, y in [NSRect(x: at < 2 ? 50 : 20, y: y + 6, width: 46, height: 20), NSRect(x: 100, y: y + 6, width: 32, height: 20)] }
  let around = one.around ? [NSRect(x: 20, y: 24, width: 60, height: 20), NSRect(x: 20, y: rows[3] + 38, width: 60, height: 20), NSRect(x: 12, y: 270, width: 60, height: 20)] : []
  return inRows + around + [NSRect(x: 18, y: rows[3] - 18, width: 60, height: 17)]
}

let tabSidebarSpecs: [Spec] = [
  SidebarCase(name: "sidebar"), SidebarCase(name: "sidebar-badge", selected: 1), SidebarCase(name: "sidebar-focused", selected: 1, focused: true),
  SidebarCase(name: "sidebar-around", selected: 3, around: true),
].map { one in
  Spec(
    kind: "page", variant: nil, source: "SwiftUI.TabViewStyle.sidebarAdaptable", part: one.name, probes: { _ in probes(one) }, given: given(one),
    words: { _ in words(one) }, stage: { staged(one, $0) }, make: { NSView() })
}
