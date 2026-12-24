// The other styles of a window's bar (`NSWindow.ToolbarStyle`), the line under it, and the bars of
// windows that cannot be closed, minimized or resized.
import AppKit

private typealias Style = NSWindow.ToolbarStyle

/// A bar with an icon and a text in one style.
private func styled(_ variant: String, _ style: Style, name: String? = nil, given: Facts = ["title": ["Notes"]], probes: [String: Probe] = [:], _ change: @escaping (NSWindow) -> Void = { _ in }) -> BarCase {
  BarCase(
    source: "NSWindow.ToolbarStyle.\(variant)", variant: variant, name: name, items: { [icon("a"), words("Save")] },
    says: { $0.toolbarStyle = style; change($0) }, given: given.merging(["trailing": [iconButton, button(["label": ["Save"]])]]) { $1 }, probes: probes)
}

/// A bar that says more than its style; `mask` is what the user can do with the window.
private func saying(_ name: String, _ counts: Facts, tools: Bool = false, mask: NSWindow.StyleMask? = nil, probes: [String: Probe] = [:], _ change: @escaping (NSWindow) -> Void = { _ in }) -> BarCase {
  var one = BarCase(name: name, says: change, counts: counts, given: tools ? ["title": ["Notes"], "trailing": [iconButton]] : ["title": ["Notes"]], probes: probes)
  if tools { one.items = { [icon("a")] } }
  if let mask { one.mask = mask }
  return one
}

/// The glass of the icon and of the text, their inks and the title of a bar.
private func parts(icon: CGFloat, text: CGFloat, middle: CGFloat, title: NSRect) -> [String: Probe] {
  [
    "iconGlass": .extent(icon + 3, middle), "textGlass": .extent(text + 3, middle), "iconFill": .color(icon + 3, middle), "fill": .color(text + 3, middle),
    "title": .mark(title, background: nil),
  ]
}

private func line(_ y: CGFloat) -> [String: Probe] { ["line": .extent(200, y), "lineColor": .color(200, y)] }
private let hidden: (NSWindow) -> Void = { $0.titleVisibility = .hidden }

let barStyleCases: [BarCase] = [
  styled("unified-compact", .unifiedCompact, probes: parts(icon: 390, text: 430, middle: 20, title: NSRect(x: 88, y: 8, width: 52, height: 24)).merging(lights(19, 20)) { $1 }),
  styled("unified-compact", .unifiedCompact, name: "untitled", given: [:], hidden),
  styled("unified-compact", .unifiedCompact, name: "subtitle", given: ["title": ["Notes"], "subtitle": ["3 notes"]]) { $0.subtitle = "3 notes" },
  styled("expanded", .expanded, probes: parts(icon: 10, text: 52, middle: 46, title: NSRect(x: 80, y: 6, width: 52, height: 22))),
  styled("expanded", .expanded, name: "subtitle", given: ["title": ["Notes"], "subtitle": ["3 notes"]]) { $0.subtitle = "3 notes" },
  styled("preference", .preference), styled("unified", .unified),
  saying("line", ["separator": 1], probes: line(31.5)) { $0.titlebarSeparatorStyle = .line },
  saying("line-tools", ["separator": 1], tools: true, probes: line(51.5)) { $0.titlebarSeparatorStyle = .line },
  saying("shadow-line", ["separator-shadow": 1], tools: true, probes: line(51.5)) { $0.titlebarSeparatorStyle = .shadow },
  saying("clear", ["clear-titlebar": 1], tools: true) { $0.titlebarAppearsTransparent = true },
  saying("closable", ["titled": 1, "closable": 1], mask: [.titled, .closable], probes: lights(16, 16)),
  saying("fixed", ["titled": 1, "closable": 1, "miniaturizable": 1], mask: [.titled, .closable, .miniaturizable]),
  saying("titled", ["titled": 1], mask: [.titled]),
]
