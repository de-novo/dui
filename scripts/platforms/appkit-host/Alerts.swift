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

/// The panel, told that it is key in an active scene. Neither call reaches the window server,
/// as the panel is never ordered in.
private func staged(_ one: AlertCase, _ scene: Scene) -> Staged {
  let alert = alert(one)
  let panel = alert.window
  panel.isReleasedWhenClosed = false
  panel.appearance = scene.appearance
  alert.layout()
  if scene.active {
    panel.becomeKey()
    panel.becomeMain()
  }
  let frame = panel.contentView!.superview!
  frame.layoutSubtreeIfNeeded()
  kept.append(alert)
  return Staged(window: panel, frame: frame, layers: [frame])
}
/// An alert owns its panel, so it has to outlive the pictures of it.
private var kept: [NSAlert] = []

private func given(_ one: AlertCase) -> Facts {
  var slots: Facts = ["title": ["Erase the disk?"], "icon": [block(64, 64)]]
  if !one.text.isEmpty { slots["text"] = [one.text] }
  slots["actions"] = one.buttons.enumerated().map { at, title in
    var button: Facts = ["kind": "button", "size": "large", "label": title]
    // AppKit gives the first button the key equivalent Return.
    if at == 0 { button["variant"] = "default" }
    return button
  }
  if let size = one.accessory { slots["content"] = [block(size.width, size.height)] }
  if one.suppression { slots["suppression"] = [["kind": "checkbox", "label": alert(one).suppressionButton?.title ?? ""]] }
  return slots
}

private func fill(_ view: NSView) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "fill": .color(8, size.height / 2), "edge": .edge(.left, along: size.height / 2),
    "corner": .corner(fill: (40, 12), column: size.width / 2),
    "icon": .extent(size.width / 2 + 8, 60),
  ]
}

let alertSpecs: [Spec] = [
  AlertCase(), AlertCase(name: "one", buttons: ["Done"]), AlertCase(name: "stacked", buttons: ["Erase", "Later", "Keep"]),
  AlertCase(name: "title", text: ""), AlertCase(name: "accessory", accessory: NSSize(width: 120, height: 24)),
  AlertCase(name: "suppression", suppression: true), AlertCase(variant: "critical"),
].map { one in
  Spec(
    kind: "alert-dialog", variant: one.variant, source: "NSAlert", part: one.name,
    probes: fill, given: given(one), stage: { staged(one, $0) }, make: { NSView() })
}
