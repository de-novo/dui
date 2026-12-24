// The other styles of a window's bar (`NSWindow.ToolbarStyle`), the line under it, and the bars of
// windows that cannot be closed, minimized or resized.
import AppKit

private typealias Style = NSWindow.ToolbarStyle

/// The icon as the style draws it: AppKit makes a picture no higher than 14 points in a low bar.
private func iconSlot(_ word: String) -> Facts {
  word == "compact" ? ["icon": [["block": ["width": 14, "height": 14, "color": "ink"]] as Facts]] : iconSlots
}
/// A bar with an icon and a text in one style, which the model has as a number of that name.
private func styled(_ word: String, _ style: Style, name: String? = nil, given: Facts = ["title": ["Notes"]], probes: [String: Probe] = [:], _ change: @escaping (NSWindow) -> Void = { _ in }) -> BarCase {
  BarCase(
    source: "NSWindow.ToolbarStyle.\(word)", name: name.map { "\(word)-\($0)" } ?? word, items: { [icon("a"), words("Save")] },
    says: { $0.toolbarStyle = style; change($0) }, counts: word == "unified" ? [:] : [word: 1], given: given.merging(["trailing": [button(iconSlot(word)), button(["label": ["Save"]])]]) { $1 }, probes: probes)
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

/// The same bar with other items.
private func with(_ name: String, _ given: [Facts], in one: BarCase, mode: NSToolbar.DisplayMode = .iconOnly, _ items: @escaping () -> [NSToolbarItem]) -> BarCase {
  var other = one
  (other.name, other.items, other.displayMode, other.probes) = ("\(one.name!)-\(name)", items, mode, [:])
  other.given["trailing"] = given
  return other
}
/// An icon before the title and a text at the other end.
private func led(_ word: String, _ style: Style) -> BarCase {
  var one = with("leading", [button(["label": ["Save"]])], in: styled(word, style)) { [icon("a") { $0.isNavigational = true }, words("Save")] }
  one.given["leading"] = [button(iconSlot(word))]
  return one
}
private let threeIcons: () -> [NSToolbarItem] = { [icon("a"), icon("b"), words("Save"), words("Open")] }
private func three(_ word: String) -> [Facts] { [joined(2, iconSlot(word)), button(["label": ["Save"]]), button(["label": ["Open"]])] }
/// The bar of a settings window: a chosen page, with the names under the icons.
private var settings: BarCase {
  let names = ["General", "Colors"]
  let given = names.enumerated().map { at, name in button(["icon": [glyph], "caption": [name]], variant: "selectable", state: at == 0 ? ["selected"] : []) }
  var one = with("settings", given, in: styled("preference", .preference), mode: .iconAndLabel) { [icon("a") { $0.label = names[0] }, icon("b") { $0.label = names[1] }] }
  one.selected = "a"
  one.probes = [
    "plate": .fill(NSRect(x: 178, y: 29, width: 61, height: 54), background: (176, 56)), "chosenCaption": .markOnFill(NSRect(x: 188, y: 62, width: 48, height: 13)),
    "caption": .text(NSRect(x: 244, y: 62, width: 48, height: 13), names[1]),
  ]
  return one
}

/// Items of which one stands in the middle of the window.
private func centered(_ name: String, width: CGFloat) -> BarCase {
  BarCase(
    source: "NSToolbar.centeredItemIdentifiers", name: name, width: width, items: { [icon("a"), words("Save"), icon("b")] },
    says: { $0.toolbar?.centeredItemIdentifiers = [words("Save").itemIdentifier] },
    given: ["title": ["Notes"], "preceding": [button(iconSlots)], "center": [button(["label": ["Save"]])], "following": [button(iconSlots)]])
}

let barStyleCases: [BarCase] = [
  centered("centered", width: 480), centered("centered-wide", width: 700),
  with("more", three("compact"), in: styled("compact", .unifiedCompact), threeIcons), with("more", three("expanded"), in: styled("expanded", .expanded), threeIcons),
  with("more", three("preference"), in: styled("preference", .preference), threeIcons), with("more", three("unified"), in: styled("unified", .unified), threeIcons), settings,
  styled("compact", .unifiedCompact, probes: parts(icon: 390, text: 430, middle: 20, title: NSRect(x: 88, y: 8, width: 52, height: 24)).merging(lights(19, 20)) { $1 }),
  styled("compact", .unifiedCompact, name: "untitled", given: [:], hidden),
  styled("compact", .unifiedCompact, name: "subtitle", given: ["title": ["Notes"], "subtitle": ["3 notes"]]) { $0.subtitle = "3 notes" },
  styled("expanded", .expanded, probes: parts(icon: 10, text: 52, middle: 46, title: NSRect(x: 80, y: 6, width: 52, height: 22))),
  styled("expanded", .expanded, name: "subtitle", given: ["title": ["Notes"], "subtitle": ["3 notes"]]) { $0.subtitle = "3 notes" },
  styled("preference", .preference, probes: parts(icon: 202, text: 240, middle: 56, title: NSRect(x: 219, y: 5, width: 46, height: 20)).merging(["glassBox": .fill(NSRect(x: 236, y: 28, width: 50, height: 56), background: (286, 56))]) { $1 }),
  styled("preference", .preference, name: "subtitle", given: ["title": ["Notes"], "subtitle": ["3 notes"]]) { $0.subtitle = "3 notes" },
  styled("unified", .unified), styled("unified", .unified, name: "untitled", given: [:], hidden), led("compact", .unifiedCompact), led("expanded", .expanded), led("preference", .preference),
  // `titlebarSeparatorStyle` changes nothing here: the line is part of what lies behind the bar.
  saying("line", [:], probes: line(31.5)) { $0.titlebarSeparatorStyle = .line },
  saying("no-line", [:], probes: line(31.5)) { $0.titlebarSeparatorStyle = .none },
  saying("line-tools", [:], tools: true, probes: line(51.5)) { $0.titlebarSeparatorStyle = .line },
  saying(
    "clear", ["clear-titlebar": 1], tools: true,
    probes: [
      "title": .mark(NSRect(x: 106, y: 16, width: 48, height: 20), background: nil), "iconFill": .color(440, 26), "iconInk": .color(454, 26),
      "iconRim": .color(436.25, 26),
    ]) { $0.titlebarAppearsTransparent = true },
  saying("closable", ["titled": 1, "closable": 1], mask: [.titled, .closable], probes: lights(16, 16)),
  saying("fixed", ["titled": 1, "closable": 1, "miniaturizable": 1], mask: [.titled, .closable, .miniaturizable]),
  saying("titled", ["titled": 1], mask: [.titled]),
]
