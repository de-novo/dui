// The items of a toolbar that the host draws in the bar of a window, and where their pictures
// are read. Points are from the bar's top left; the window is 480 points wide.
import AppKit
import SwiftUI

/// A toolbar item that does something: AppKit writes one without an action as a plain label.
func item(_ name: String, _ change: (NSToolbarItem) -> Void) -> NSToolbarItem {
  let item = NSToolbarItem(itemIdentifier: .init(name))
  item.isBordered = true
  item.target = NSApp
  item.action = #selector(NSApplication.hide(_:))
  item.autovalidates = false
  item.isEnabled = true
  change(item)
  return item
}
func icon(_ name: String, _ change: (NSToolbarItem) -> Void = { _ in }) -> NSToolbarItem {
  item(name) {
    $0.image = glyphImage
    change($0)
  }
}
func words(_ title: String, _ change: (NSToolbarItem) -> Void = { _ in }) -> NSToolbarItem {
  item(title) {
    $0.title = title
    change($0)
  }
}

/// A square in the color of the text around it, as a symbol of the system is.
let glyph: Facts = ["block": ["width": 16, "height": 16, "color": "ink"]]
private var glyphImage: NSImage {
  let image = blockImage(16)
  image.isTemplate = true
  return image
}

func button(_ slots: Facts, variant: String? = nil, state: [String] = []) -> Facts {
  var button: Facts = ["kind": "toolbar-button", "slots": slots]
  button["variant"] = variant
  if !state.isEmpty { button["state"] = state }
  return button
}
/// Icons side by side, which AppKit draws on one piece of glass.
func joined(_ count: Int, _ icon: Facts = iconSlots) -> Facts {
  group("joined", (0..<count).map { _ in button(icon, variant: "joined") })
}
private func group(_ variant: String, _ items: [Facts]) -> Facts {
  ["kind": "button-group", "variant": variant, "slots": ["content": items]]
}
/// The part of a group with this content; the second one is chosen where the group has a choice.
private func parts(_ contents: [Facts], chosen: Bool) -> [Facts] {
  contents.enumerated().map { at, slots in button(slots, variant: "segment", state: chosen && at == 1 ? ["selected"] : []) }
}
private func search(_ slots: Facts) -> Facts { ["kind": "search-field", "variant": "toolbar", "slots": slots] }
/// AppKit writes the text of its own item paler than SwiftUI writes that of `searchable`.
private func ownSearch(_ slots: Facts) -> Facts { search(slots).merging(["numbers": ["pale-text": 1]]) { $1 } }

private typealias Choice = NSToolbarItemGroup.SelectionMode
private func grouped(_ titles: [String]?, _ mode: Choice, _ look: NSToolbarItemGroup.ControlRepresentation = .expanded) -> NSToolbarItemGroup {
  let action = #selector(NSApplication.hide(_:))
  let names = titles ?? ["One", "Two"]
  let group = titles == nil
    ? NSToolbarItemGroup(itemIdentifier: .init("group"), images: names.map { _ in glyphImage }, selectionMode: mode, labels: names, target: NSApp, action: action)
    : NSToolbarItemGroup(itemIdentifier: .init("group"), titles: names, selectionMode: mode, labels: names, target: NSApp, action: action)
  group.controlRepresentation = look
  for item in [group] + group.subitems {
    item.autovalidates = false
    item.isEnabled = true
  }
  if mode != .momentary { group.selectedIndex = 1 }
  return group
}
/// A group that an application makes of items of its own.
private func held(_ items: [NSToolbarItem]) -> NSToolbarItemGroup {
  let group = NSToolbarItemGroup(itemIdentifier: .init("group"))
  group.subitems = items
  return group
}
private func searchItem(_ text: String) -> NSToolbarItem {
  let item = NSSearchToolbarItem(itemIdentifier: .init("search"))
  item.autovalidates = false
  item.isEnabled = true
  item.searchField.placeholderString = "Find"
  item.searchField.stringValue = text
  return item
}
let iconButton = button(["icon": [glyph]])

private func bar(
  _ name: String, _ given: [Facts], leading: [Facts] = [], subtitle: String? = nil, probes: [String: Probe] = [:], _ items: @escaping () -> [NSToolbarItem]
) -> BarCase {
  var slots: Facts = ["title": ["Notes"], "trailing": given]
  if !leading.isEmpty { slots["leading"] = leading }
  if let subtitle { slots["subtitle"] = [subtitle] }
  return BarCase(name: name, subtitle: subtitle, items: items, given: slots, probes: probes)
}

/// A text on glass, read against the glass at its left.
private func ink(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat = 16) -> Probe {
  .mark(NSRect(x: x, y: y, width: width, height: height), background: (x - 2, 26))
}
/// The three buttons of the window, from the center of the first.
func lights(_ x: CGFloat, _ y: CGFloat) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, name) in ["close", "minimize", "zoom"].enumerated() {
    probes[name] = .color(x + 23 * CGFloat(at), y)
    probes[name + "Rim"] = .color(x + 23 * CGFloat(at), y - 6.75)
  }
  return probes
}
let iconSlots: Facts = ["icon": [glyph]]
/// The glass of an icon and of the text "Save" beside it, and what stands on it.
private let pair: [String: Probe] = [
  "iconFill": .color(386, 26), "iconInk": .color(400, 26), "iconRim": .color(382.25, 26), "fill": .color(431, 26), "ink": ink(434, 18, 31),
]

private struct Token: Identifiable { let id: String }
/// AppKit makes a picture without glass around it as large as the place it has.
private let bare: Facts = ["numbers": ["borderless": 1]]
private let space: Facts = ["space": true]
/// A text of the app in the middle of the bar, on glass of its own.
private let pageItem = button(["content": ["Page"]])
private let middleSearch = search(["placeholder": ["Find"]]).merging(["numbers": ["principal": 1]]) { $1 }
private let barCases: [BarCase] = [
  BarCase(given: ["title": ["Notes"]], probes: lights(16, 16).merging(["title": .mark(NSRect(x: 82, y: 8, width: 44, height: 16), background: nil)]) { $1 }),
  BarCase(name: "subtitle", subtitle: "3 notes", given: ["title": ["Notes"], "subtitle": ["3 notes"]]),
  bar("icon", [iconButton], probes: lights(26, 26)) { [icon("a")] },
  bar("icons", [joined(2)]) { [icon("a"), icon("b")] },
  bar("three-icons", [joined(3)]) { [icon("a"), icon("b"), icon("c")] },
  bar("four-icons", [joined(4)]) { ["a", "b", "c", "d"].map { icon($0) } },
  bar("leading", [button(["label": ["Save"]])], leading: [iconButton]) { [icon("a") { $0.isNavigational = true }, words("Save")] },
  bar(
    "texts", [iconButton, button(["label": ["Save"]])], subtitle: "3 notes",
    probes: pair.merging([
      "title": .mark(NSRect(x: 106, y: 10, width: 44, height: 16), background: nil),
      "subtitle": .mark(NSRect(x: 106, y: 27, width: 44, height: 14), background: nil),
    ]) { $1 }
  ) { [icon("a"), words("Save")] },
  bar("disabled", [button(iconSlots, state: ["disabled"]), button(["label": ["Save"]], state: ["disabled"])], probes: pair) {
    [icon("a") { $0.isEnabled = false }, words("Save") { $0.isEnabled = false }]
  },
  bar("prominent", [button(iconSlots, variant: "prominent"), button(["label": ["Save"]], variant: "prominent")], probes: pair) {
    [icon("a") { $0.style = .prominent }, words("Save") { $0.style = .prominent }]
  },
  bar(
    "badges", [button(iconSlots.merging(["badge": ["3"]]) { $1 }), button(["label": ["Save"], "badge": ["New"]])],
    probes: ["badge": .color(407.75, 14), "badgeInk": .mark(NSRect(x: 453, y: 10, width: 17, height: 8), background: (461, 8.75))]
  ) { [icon("a") { $0.badge = .count(3) }, words("Save") { $0.badge = .text("New") }] },
  bar("badge-dot", [button(iconSlots.merging(["badge": [""]]) { $1 }), button(["label": ["Save"], "badge": ["12"]])]) {
    [icon("a") { $0.badge = .indicator }, words("Save") { $0.badge = .count(12) }]
  },
  bar("view", [button(["content": [block(60, 20)]], variant: "plain")]) {
    [item("v") { $0.view = blockView(60, 20).sized(); $0.isBordered = false }]
  },
  bar("borderless", [button(["icon": [["block": ["width": 32, "height": 32, "color": "ink"]] as Facts]]).merging(bare) { $1 }, button(["label": ["Save"]]).merging(bare) { $1 }]) { [icon("a") { $0.isBordered = false }, words("Save") { $0.isBordered = false }] },
  bar("space", [iconButton, space, iconButton]) { [icon("a"), NSToolbarItem(itemIdentifier: .space), icon("b")] },
  bar("flexible-space", [iconButton, space, iconButton]) { [icon("a"), NSToolbarItem(itemIdentifier: .flexibleSpace), icon("b")] },
  bar(
    "select-one", [group("select-one", parts([iconSlots, iconSlots], chosen: true))],
    probes: ["chosen": .extent(440.5, 26), "chosenFill": .color(440.5, 26), "chosenInk": .color(452, 26), "glass": .color(405, 26)]
  ) { [grouped(nil, .selectOne)] },
  bar("momentary", [group("momentary", parts([iconSlots, iconSlots], chosen: false))], probes: ["line": .extent(435.5, 26), "lineFill": .color(435.5, 26)]) {
    [grouped(nil, .momentary)]
  },
  bar("titles", [group("select-one", parts([["label": ["One"]], ["label": ["Two"]], ["label": ["Three"]]], chosen: true))], probes: ["chosen": .extent(355, 26)]) {
    [grouped(["One", "Two", "Three"], .selectOne)]
  },
  bar("titles-middle", [group("select-one", parts([["label": ["One"]], ["label": ["Three"]], ["label": ["Two"]]], chosen: true))]) {
    [grouped(["One", "Three", "Two"], .selectOne)]
  },
  bar("titles-start", [group("select-one", parts([["label": ["A long title"]], ["label": ["A"]]], chosen: true))]) { [grouped(["A long title", "A"], .selectOne)] },
  bar("title-actions", [group("momentary", parts([["label": ["One"]], ["label": ["Two"]]], chosen: false))]) { [grouped(["One", "Two"], .momentary)] },
  bar("group-items", [group("items", (0..<2).map { _ in button(iconSlots, variant: "joined") })]) { [held([icon("a"), icon("b")])] },
  bar("group-texts", [group("apart", [button(["label": ["Day"]]), button(["label": ["Week"]])])]) { [held([words("Day"), words("Week")])] },
  bar("collapsed", [group("collapsed", [button(iconSlots, variant: "segment")])], probes: ["upArrow": .mark(NSRect(x: 453, y: 17, width: 14, height: 9), background: nil), "downArrow": .mark(NSRect(x: 453, y: 26, width: 14, height: 9), background: nil)]) {
    [grouped(nil, .selectOne, .collapsed)]
  },
  bar(
    "search", [ownSearch(["placeholder": ["Find"]])],
    probes: ["magnifier": .mark(NSRect(x: 262, y: 14, width: 22, height: 24), background: nil), "ink": .mark(NSRect(x: 285, y: 16, width: 40, height: 20), background: nil)]
  ) { [searchItem("")] },
  bar(
    "search-text", [ownSearch(["text": ["milk"], "placeholder": ["Find"]])],
    probes: ["clear": .mark(NSRect(x: 443, y: 15, width: 22, height: 22), background: nil), "cross": .markOnFill(NSRect(x: 449, y: 22, width: 9, height: 9)), "ink": .mark(NSRect(x: 285, y: 16, width: 40, height: 20), background: nil)]
  ) { [searchItem("milk")] },
  bar("icon-search", [iconButton, ownSearch(["placeholder": ["Find"]])]) { [icon("a"), searchItem("")] },
  accessory("accessory-trailing", .trailing, block(60, 32), "accessory"),
  accessory("accessory-bottom", .bottom, block(480, 36), "below"),
  picked("selected", [iconSlots, iconSlots]) { [icon("a"), icon("b")] },
  picked("selected-texts", [["label": ["One"]], ["label": ["Two"]]]) { [words("a") { $0.title = "One" }, words("b") { $0.title = "Two" }] },
  labels,
]

/// A view in the title bar, stretched to the bar's height or width.
private func accessory(_ name: String, _ side: NSLayoutConstraint.Attribute, _ view: Facts, _ slot: String) -> BarCase {
  BarCase(name: name, accessory: side, given: ["title": ["Notes"], slot: [view]])
}

/// Items of which one is chosen, as in the settings window of an application.
func picked(_ name: String, _ contents: [Facts], _ items: @escaping () -> [NSToolbarItem]) -> BarCase {
  let shown = contents.enumerated().map { at, slots in button(slots, variant: "selectable", state: at == 0 ? ["selected"] : []) }
  return BarCase(
    name: name, items: items, selected: "a", given: ["title": ["Notes"], "trailing": shown],
    probes: ["chosen": .extent(370, 26), "chosenFill": .color(370, 26), "chosenRim": .color(366.25, 26), "shape": .fill(NSRect(x: 364, y: 2, width: 59, height: 48), background: (425, 3))])
}

private let labels = BarCase(
  name: "labels",
  items: {
    [icon("a") { $0.label = "Add" }, icon("b") { $0.label = "Remove" }, words("Save") { $0.label = "Keep" }]
  },
  displayMode: .iconAndLabel,
  given: ["title": ["Notes"], "trailing": [
    button(iconSlots.merging(["caption": ["Add"]]) { $1 }), button(iconSlots.merging(["caption": ["Remove"]]) { $1 }),
    button(["label": ["Save"], "caption": ["Keep"]]),
  ]],
  probes: ["caption": .mark(NSRect(x: 370, y: 47, width: 50, height: 14), background: nil)])

/// A page whose bar SwiftUI makes: with a search field, and what the field offers.
private func page(_ name: String, width: CGFloat = 480, _ view: some View, given: Facts, probes: [String: Probe] = [:]) -> BarCase {
  let page = NavigationStack { view }
  return BarCase(
    source: "SwiftUI", name: name, width: width, page: AnyView(page),
    given: given.merging(["title": ["Notes"]]) { $1 }, probes: probes)
}
/// The shadow above and below a wide piece of glass, which stands from 8 to 44.
private let shadow: [String: Probe] = Dictionary(uniqueKeysWithValues: [-6, -3, 0, 3, 6, 45, 47, 49, 51, 53, 55, 57, 59].map { y in ("shadow\(y)", .color(600, CGFloat(y) + 0.25)) })
private var note: some View { Text("P").navigationTitle("Notes") }
/// Two icons of the application with a space of the bar between them.
private func pair(_ sizing: SpacerSizing) -> some View {
  let square = Rectangle().frame(width: 16, height: 16)
  return note.toolbar {
    ToolbarItem { Button {} label: { square } }
    ToolbarSpacer(sizing)
    ToolbarItem { Button {} label: { square } }
  }
}
private let typed: Facts = ["text": ["milk"], "placeholder": ["Find"]]
private let pageCases: [BarCase] = [
  page(
    "swiftui-center", note.toolbar { ToolbarItem(placement: .principal) { Text("Page") } }, given: ["center": [pageItem]],
    probes: ["glass": .fill(NSRect(x: 250, y: 4, width: 50, height: 44), background: (302, 26))]),
  page("swiftui-center-wide", width: 700, note.toolbar { ToolbarItem(placement: .principal) { Text("Page") } }, given: ["center": [pageItem]]),
  page(
    "swiftui-center-tools", width: 700, note.toolbar { ToolbarItem(placement: .principal) { Text("Page") }; ToolbarItem { Button("Save") {} } },
    given: ["center": [pageItem], "trailing": [button(["label": ["Save"]])]]),
  page(
    "swiftui-center-search-wide", width: 1000, note.searchable(text: .constant(""), placement: .toolbarPrincipal, prompt: "Find"),
    given: ["center": [middleSearch]], probes: ["field": .fill(NSRect(x: 280, y: 4, width: 440, height: 44), background: (270, 26))]),
  page(
    "swiftui-center-search", width: 700, note.searchable(text: .constant(""), placement: .toolbarPrincipal, prompt: "Find"),
    given: ["center": [middleSearch]]),
  page("swiftui-space", pair(.fixed), given: ["trailing": [iconButton, space, iconButton]]),
  page("swiftui-flexible-space", pair(.flexible), given: ["trailing": [iconButton, space, iconButton]]),
  page("swiftui-subtitle", note.navigationSubtitle("3 notes"), given: ["subtitle": ["3 notes"]]),
  page(
    "swiftui-search", note.searchable(text: .constant("milk"), prompt: "Find"), given: ["trailing": [search(typed)]],
    probes: ["ink": .mark(NSRect(x: 285, y: 16, width: 40, height: 20), background: nil)]),
  page("swiftui-wide", width: 700, note.searchable(text: .constant(""), prompt: "Find"), given: ["trailing": [search(["placeholder": ["Find"]])]], probes: shadow),
  page(
    "swiftui-tokens", note.searchable(text: .constant("milk"), tokens: .constant([Token(id: "One")]), prompt: "Find") { Text($0.id) },
    given: ["trailing": [search(typed.merging(["tokens": ["One"]]) { $1 })]],
    probes: ["token": .extent(293.5, 26), "tokenFill": .color(293.5, 26), "shape": .fill(NSRect(x: 290, y: 16, width: 37, height: 20), background: (328, 17))]),
  page(
    "swiftui-scopes", width: 700,
    note.searchable(text: .constant("milk"), isPresented: .constant(true), prompt: "Find")
      .searchScopes(.constant(0), activation: .onSearchPresentation) { Text("All").tag(0); Text("Mine").tag(1) },
    given: ["trailing": [search(typed)], "scopes": [scope("All", isChosen: true), scope("Mine")]],
    probes: [
      "chosen": .extent(11, 70), "chosenFill": .color(11, 70), "shape": .fill(NSRect(x: 6, y: 58, width: 37, height: 24), background: (45, 59)),
      "ink": .mark(NSRect(x: 16, y: 63, width: 18, height: 14), background: (14, 70)),
      "otherInk": .mark(NSRect(x: 52, y: 63, width: 28, height: 14), background: nil),
    ]),
]
private func scope(_ title: String, isChosen: Bool = false) -> Facts {
  button(["label": [title]], variant: "scope", state: isChosen ? ["selected"] : [])
}

let barSpecs: [Spec] = (barCases + barStyleCases + pageCases).map { one in
  Spec(
    kind: one.kind, variant: one.variant, source: one.source, part: one.name,
    probes: { _ in one.probes }, given: one.given, counts: one.counts, stage: { stagedBar(barWindow(one, $0)) }, make: { NSView() })
}
