// The menus and popovers the host opens, and what is read from them.
import AppKit

private struct Item {
  var title = "Copy"
  var shortcut = ""
  var modifiers: NSEvent.ModifierFlags = .command
  var state: NSControl.StateValue = .off
  var enabled = true
  var icon = false
  var ownMark = false
  var ownView = false
  var subtitle: String? = nil
  var badge: NSMenuItemBadge? = nil
  var badgeText: String? = nil
  var submenu = false
  var level = 0
  var header = false
  var line = false

  var item: NSMenuItem {
    if line { return .separator() }
    if header { return .sectionHeader(title: title) }
    let item = NSMenuItem(title: title, action: nil, keyEquivalent: shortcut)
    item.keyEquivalentModifierMask = modifiers
    item.state = state
    item.isEnabled = enabled
    if icon { item.image = blockImage(16) }
    item.subtitle = subtitle
    item.badge = badge
    if submenu { item.submenu = NSMenu() }
    item.indentationLevel = level
    if ownMark {
      item.onStateImage = blockImage(13)
      item.mixedStateImage = blockImage(13)
      item.offStateImage = blockImage(13)
    }
    if ownView { item.view = blockView(100, 50) }
    return item
  }

  var height: CGFloat { line ? 11 : ownView ? 50 : subtitle == nil ? 24 : 36 }

  /// The signs of the other keys, in the order of the Human Interface Guidelines.
  private var signs: String {
    let marks: [(NSEvent.ModifierFlags, String)] = [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]
    return marks.filter { modifiers.contains($0.0) }.map(\.1).joined()
  }

  func given(highlighted: Bool) -> Facts {
    if line { return ["kind": "menu-separator"] }
    if ownView { return ["kind": "menu-item", "slots": ["content": [block(100, 50)]]] }
    var states: [String] = []
    if state == .on { states.append("checked") }
    if state == .mixed { states.append("mixed") }
    if !enabled { states.append("disabled") }
    if highlighted { states.append("hovered") }
    var slots: Facts = ["label": [title]]
    if !shortcut.isEmpty { (slots["shortcut"], slots["shortcut-modifiers"]) = ([shortcut.uppercased()], [signs]) }
    if icon { slots["icon"] = [blockIcon] }
    if ownMark { slots["state-icon"] = [blockIcon] }
    if let subtitle { slots["subtitle"] = [subtitle] }
    if let badgeText { slots["badge"] = [badgeText] }
    var facts: Facts = ["kind": "menu-item", "states": states, "slots": slots]
    if header { facts["variant"] = "section-header" }
    var numbers: Facts = [:]
    if submenu { numbers["submenu"] = 1 }
    if level > 0 { numbers["indentation"] = level }
    if !numbers.isEmpty { facts["numbers"] = numbers }
    return facts
  }
}

private struct MenuCase {
  let name: String?
  let items: [Item]
  var highlight = 0
}

private let menuCases: [MenuCase] = [
  MenuCase(name: nil, items: [Item(title: "Cut"), Item(title: "Paste as text")]),
  MenuCase(name: "states", items: [Item(state: .on), Item(state: .mixed), Item(title: "Paste")]),
  MenuCase(name: "shortcut", items: [Item(title: "Copy all", shortcut: "c"), Item(title: "Cut")]),
  MenuCase(name: "modifiers", items: [Item(shortcut: "k", modifiers: [.option, .shift, .command]), Item(shortcut: "w", modifiers: [.control, .command]), Item(shortcut: "i"), Item(title: "Cut")]),
  MenuCase(name: "separator", items: [Item(title: "Cut"), Item(line: true), Item(title: "Paste")]),
  MenuCase(name: "header", items: [Item(title: "Sort", header: true), Item(title: "By name")]),
  MenuCase(name: "icon", items: [Item(icon: true), Item(title: "Paste")]),
  MenuCase(name: "icon-state", items: [Item(state: .on, icon: true), Item(title: "Paste")]),
  MenuCase(name: "state-image", items: [Item(state: .on, ownMark: true), Item(state: .mixed, ownMark: true), Item(title: "Paste", ownMark: true)]),
  MenuCase(name: "view", items: [Item(ownView: true)]),
  MenuCase(name: "subtitle", items: [Item(subtitle: "All of it"), Item(title: "Paste")]),
  MenuCase(name: "badge", items: [Item(badge: NSMenuItemBadge(count: 3), badgeText: "3"), Item(title: "Paste", badge: NSMenuItemBadge(string: "New"), badgeText: "New")]),
  MenuCase(name: "submenu", items: [Item(submenu: true), Item(title: "Paste as text")]),
  MenuCase(name: "level", items: [Item(title: "Edit"), Item(level: 1)]),
  MenuCase(name: "disabled", items: [Item(shortcut: "c", state: .on, enabled: false, icon: true), Item(title: "Paste")]),
  MenuCase(name: "highlighted", items: [Item(title: "Cut"), Item(shortcut: "c", state: .on), Item(title: "More", submenu: true)], highlight: 2),
]

/// The glass around the rows, and what stands in each row: the marks in the room before and after its
/// words, the line of a separator and the fill of the highlighted row.
private func menuProbes(_ one: MenuCase) -> (NSView) -> [String: Probe] {
  { view in
    let size = view.bounds.size
    var probes = glassEdge(size)
    probes["fill"] = .color(size.width / 2, 3)
    var top: CGFloat = 5
    for (at, item) in one.items.enumerated() {
      let row = NSRect(x: 5, y: top, width: size.width - 10, height: item.height)
      let ends = NSRect(x: row.maxX - 42, y: top + 1, width: 41, height: row.height - 2)
      if at + 1 == one.highlight {
        probes["highlight"] = .fill(row.insetBy(dx: -2, dy: 0), background: (size.width / 2, 3))
        probes["highlightCorner"] = .corner(fill: (8, row.midY), column: size.width / 2)
        probes["highlightFill"] = .color(8, row.midY)
      }
      if item.state != .off && !item.ownMark {
        let mark = NSRect(x: 8, y: top + 2, width: 15, height: 20)
        probes[item.state == .on ? "check" : "mixed"] = at + 1 == one.highlight ? .markOnFill(mark) : .mark(mark, background: nil)
      }
      if item.line { probes["line"] = .extent(size.width / 2, top + 5.5) }
      if item.header { probes["header"] = .mark(row.insetBy(dx: 8, dy: 1), background: nil) }
      if item.submenu { probes["arrow"] = .mark(ends, background: nil) }
      if !item.shortcut.isEmpty { probes["shortcut"] = at + 1 == one.highlight ? .markOnFill(ends) : .mark(ends, background: nil) }
      if item.badgeText != nil {
        probes["badge\(at)"] = .fill(NSRect(x: row.maxX - 60, y: top, width: 60, height: row.height), background: (row.maxX - 60, top + 2))
      }
      if item.subtitle != nil { probes["subtitle"] = .mark(NSRect(x: 14, y: top + 19, width: 50, height: 14), background: nil) }
      top += item.height
    }
    return probes
  }
}

let menuSpecs: [Spec] = menuCases.map { one in
  Spec(
    kind: "menu", variant: nil, source: "NSMenu", part: one.name, probes: menuProbes(one),
    given: ["content": one.items.enumerated().map { $1.given(highlighted: $0 + 1 == one.highlight) }],
    counts: ["state-column": one.items.contains { $0.state != .off || $0.ownMark } ? 1 : 0, "submenu-column": one.items.contains { $0.submenu } ? 1 : 0].filter { $0.value > 0 },
    stage: { scene in
      let menu = NSMenu(title: "")
      for one in one.items { menu.addItem(one.item) }
      return openMenu(menu, in: scene, highlight: one.highlight)
    }, make: { NSView() })
}

private let edges: [(String?, NSRectEdge)] = [(nil, .maxY), ("below", .minY), ("left", .minX), ("right", .maxX)]

/// An empty room for the content, so that the whole of the popover shows.
private let clear: Facts = ["block": ["width": 160, "height": 80, "color": "#00000000"]]

/// The body and the arrow, which points at the anchor from the side away from `edge`.
private func popoverProbes(_ edge: NSRectEdge) -> (NSView) -> [String: Probe] {
  { view in
    let (size, room) = (view.bounds.size, CGFloat(13))
    let arrow = switch edge {
    case .maxY: NSRect(x: size.width / 2 - 25, y: size.height - room, width: 50, height: room)
    case .minY: NSRect(x: size.width / 2 - 25, y: 0, width: 50, height: room)
    case .minX: NSRect(x: size.width - room, y: size.height / 2 - 25, width: room, height: 50)
    default: NSRect(x: 0, y: size.height / 2 - 25, width: room, height: 50)
    }
    return [
      "fill": .color(size.width / 2, size.height / 2), "arrow": .fill(arrow, background: (0, 0)),
      "body": .fill(view.bounds.insetBy(dx: room, dy: room), background: (0, 0)),
    ]
  }
}

private func popover(_ name: String?, _ edge: NSRectEdge) -> Spec {
  Spec(
    kind: "popover", variant: name, source: "NSPopover", probes: popoverProbes(edge), given: ["content": [clear]],
    stage: { openPopover(NSView(frame: NSRect(x: 0, y: 0, width: 160, height: 80)), edge: edge, in: $0) }, make: { NSView() })
}

/// The content reaches under the arrow, which cuts it as it cuts the body.
private func filledPopover(_ name: String?, _ edge: NSRectEdge) -> Spec {
  let isLying = edge == .minX || edge == .maxX
  let size = NSSize(width: isLying ? 173 : 160, height: isLying ? 80 : 93)
  return Spec(
    kind: "popover", variant: name, source: "NSPopover.hasFullSizeContent", part: "filled",
    given: ["content": [["block": ["width": size.width, "height": size.height, "color": "#008080"]] as Facts]], counts: ["full-size": 1],
    stage: { openPopover(blockView(size.width, size.height), edge: edge, isFull: true, in: $0) }, make: { NSView() })
}

let popoverSpecs: [Spec] = edges.map(popover) + edges.map(filledPopover)
