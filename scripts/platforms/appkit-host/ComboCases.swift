// The combo buttons the host draws: a button with a menu beside it. AppKit pales the title of
// one without an action, so each has an action and a menu with an item.
import AppKit

private struct ComboCase {
  var name: String? = nil
  var variant: String? = nil
  var title = "Button"
  var picture = false
  var width: CGFloat? = nil
  var states: [[String]] = [[]]
}

private func combo(_ one: ComboCase) -> NSComboButton {
  let action = #selector(NSApplication.hide(_:))
  let menu = NSMenu()
  menu.addItem(withTitle: "One", action: action, keyEquivalent: "")
  let button = NSComboButton(title: one.title, menu: menu, target: NSApp, action: action)
  if one.picture { button.image = blockImage(14) }
  if one.variant == "unified" { button.style = .unified }
  return button
}

/// The middle of the line before the arrow, from the trailing edge.
private let arrowRoom: CGFloat = 17

/// The bezel, the line before the arrow, the arrow and the title, and a picture before it.
func comboParts(_ view: NSView) -> [String: Probe] {
  let (width, height) = (view.frame.width, view.frame.height)
  let line = width - arrowRoom
  return [
    "fill": .color(line - 3, height / 2), "picture": .extent(12, height / 2),
    "line": .extent(line, height / 2),
    "arrow": .mark(NSRect(x: line + 1.5, y: 3, width: arrowRoom - 4, height: height - 6), background: (line + 2, height / 2)),
    "ink": .mark(NSRect(x: height / 2, y: 3, width: line - 4 - height / 2, height: height - 6), background: (line - 3, height / 2)),
  ]
}

private let comboCases: [ComboCase] = [
  ComboCase(states: [[], ["disabled"]]), ComboCase(name: "wide", width: 160), ComboCase(name: "picture", picture: true),
  ComboCase(name: "picture-only", title: "", picture: true), ComboCase(variant: "unified"),
]

let comboSpecs: [Spec] = comboCases.map { one in
  var slots: Facts = [:]
  if !one.title.isEmpty { slots["label"] = [one.title] }
  if one.picture { slots["icon"] = [block(14, 14)] }
  return Spec(
    kind: "split-button", variant: one.variant, source: "NSComboButton(title:image:menu:target:action:)",
    sizes: one.width == nil ? allSizes : [.regular], states: one.states, part: one.name, width: one.width, given: slots,
    words: { view in
      if one.title.isEmpty { return [] }
      let (width, height) = (view.frame.width, view.frame.height)
      let start = one.picture ? height / 2 + 14 : 4
      let end = one.variant == "unified" ? width - 4 : width - arrowRoom - 3
      return [NSRect(x: start, y: height / 2 - 7, width: end - start, height: 14)]
    },
    make: { combo(one) })
}
