// The alerts the host draws, each in the panel that `NSAlert` makes for it.
import AppKit

struct AlertCase {
  var variant: String? = nil
  var name: String? = nil
  var text = "It cannot be undone."
  var buttons = ["Erase", "Keep"]
  var accessory: NSSize? = nil
  var suppression = false
}

private func alert(_ one: AlertCase) -> NSAlert {
  let alert = NSAlert()
  alert.messageText = "Erase the disk?"
  alert.informativeText = one.text
  alert.alertStyle = one.variant == "critical" ? .critical : .warning
  alert.icon = blockImage(64)
  for title in one.buttons { alert.addButton(withTitle: title) }
  if let size = one.accessory { alert.accessoryView = blockView(size.width, size.height) }
  alert.showsSuppressionButton = one.suppression
  return alert
}

/// The panel of an alert, told that it is key in an active scene. Neither call reaches the
/// window server, as the panel is never ordered in.
func stagedPanel(_ panel: NSWindow, _ scene: Scene) -> Staged {
  panel.isReleasedWhenClosed = false
  panel.layoutIfNeeded()
  if scene.active {
    panel.becomeKey()
    panel.becomeMain()
  }
  let frame = panel.contentView!.superview!
  frame.layoutSubtreeIfNeeded()
  return Staged(window: panel, frame: frame, layers: [frame])
}

private func staged(_ one: AlertCase, _ scene: Scene) -> Staged {
  let alert = alert(one)
  let panel = alert.window
  panel.appearance = scene.appearance
  alert.layout()
  kept.append(alert)
  return stagedPanel(panel, scene)
}
/// An alert owns its panel, so it has to outlive the pictures of it.
private var kept: [NSAlert] = []

/// A button of an alert as it shows: AppKit makes each one large, and one is the default.
func action(_ title: String, isDefault: Bool = false, isDestructive: Bool = false) -> Facts {
  var button: Facts = ["kind": "button", "size": "large", "label": title]
  if isDefault { button["variant"] = "default" }
  if isDestructive { button["variant"] = "destructive" }
  return button
}

/// What the alert shows. AppKit gives the first button the key equivalent Return and moves
/// one called Cancel to the end.
private func given(_ one: AlertCase) -> Facts {
  var slots: Facts = ["title": ["Erase the disk?"], "icon": [blockIcon]]
  if !one.text.isEmpty { slots["text"] = [one.text] }
  let shown = one.buttons.filter { $0 != "Cancel" } + one.buttons.filter { $0 == "Cancel" }
  slots["actions"] = shown.map { action($0, isDefault: $0 == one.buttons[0] && $0 != "Cancel") }
  if let size = one.accessory { slots["content"] = [block(size.width, size.height)] }
  if one.suppression {
    // AppKit writes the title when it lays the alert out.
    let shown = alert(one)
    shown.layout()
    slots["suppression"] = [["kind": "checkbox", "label": shown.suppressionButton?.title ?? ""]]
  }
  return slots
}

private func fill(_ view: NSView) -> [String: Probe] {
  let size = view.bounds.size
  // The button at the trailing end of the last row, clear of its title and on it.
  let action = NSRect(x: size.width - 126, y: size.height - 44, width: 110, height: 28)
  return [
    "action": .color(action.minX + 14, action.midY),
    "actionInk": .mark(action.insetBy(dx: 30, dy: 5), background: (action.minX + 14, action.midY)),
    // The rim of the glass is read where it is flat: the pixels inside it differ by a step
    // from one run to the next.
    "fill": .color(8, size.height / 2), "rim": .color(0.25, size.height / 2), "rimInner": .color(0.75, size.height / 2),
    "corner": .corner(fill: (12, size.height / 2), column: size.width / 2),
    "icon": .extent(size.width / 2 + 8, 60),
  ]
}

let alertSpecs: [Spec] = [
  AlertCase(), AlertCase(name: "one", buttons: ["Done"]), AlertCase(name: "stacked", buttons: ["Erase", "Later", "Keep"]),
  AlertCase(name: "title", text: ""), AlertCase(name: "accessory", accessory: NSSize(width: 120, height: 24)),
  AlertCase(name: "suppression", suppression: true), AlertCase(name: "cancel", buttons: ["Cancel", "Erase"]),
  AlertCase(variant: "critical"),
].map { one in
  Spec(
    kind: "alert-dialog", variant: one.variant, source: "NSAlert", part: one.name,
    probes: fill, given: given(one), stage: { staged(one, $0) }, make: { NSView() })
} + dialogCases.map { one in
  Spec(
    kind: "alert-dialog", variant: nil, source: "SwiftUI", part: one.name, probes: fill, given: one.given,
    stage: { presented(one.view, $0) }, make: { NSView() })
}
