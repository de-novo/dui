// What SwiftUI writes without a border: the labels of menus, texts beside a picture, fields to type
// in and the rows of a form.
import AppKit
import SwiftUI

private let picture = Image(nsImage: blockImage(16))
private let icon: Facts = ["block": ["width": 16, "height": 16, "color": "#008080"]]
private let wifi = Toggle("Wifi", isOn: .constant(true))
private let sound = Toggle("Sound", isOn: .constant(false))
private func box(_ label: String, isOn: Bool) -> Facts { ["kind": "checkbox", "state": isOn ? ["checked"] : [], "slots": ["label": [label]]] }
private let boxes: Facts = ["content": [box("Wifi", isOn: true), box("Sound", isOn: false)]]

/// The arrow at the end of a menu's label, and the words before it.
private func menuParts(_ view: NSView) -> [String: Probe] {
  let (width, height) = (view.bounds.width, view.bounds.height)
  return ["arrow": .mark(NSRect(x: width - 14, y: 0, width: 14, height: height), background: (width - 14, 0)), "words": .text(NSRect(x: 0, y: 0, width: width - 14, height: height), "Sort")]
}

/// The picture of a label, and the words after it.
private func labelParts(_ view: NSView) -> [String: Probe] {
  let box = view.bounds
  return ["icon": .extent(8, box.height / 2), "words": .text(NSRect(x: 18, y: 0, width: box.width - 18, height: box.height), "Tea")]
}

/// The boxes of a form in columns, one under the other.
private func columnParts(_ view: NSView) -> [String: Probe] {
  ["boxes": .runs(x: 8, top: -2, bottom: view.bounds.height + 2), "first": .text(NSRect(x: 18, y: 0, width: 42, height: 18), "Wifi")]
}

/// The card of a grouped form: a row with its words and its switch, the line under it, and the
/// next row.
private func cardParts(_ view: NSView) -> [String: Probe] {
  [
    "card": .fill(view.bounds, background: (2, 2)), "line": .extent(150, 57.25), "lineColor": .color(150, 57.25),
    "first": .text(NSRect(x: 26, y: 24, width: 60, height: 28), "Wifi"), "second": .text(NSRect(x: 26, y: 62, width: 60, height: 28), "Sound"),
    "on": .fill(NSRect(x: 225, y: 24, width: 48, height: 28), background: (226, 25)), "off": .fill(NSRect(x: 225, y: 62, width: 48, height: 28), background: (226, 63)),
  ]
}

private func menu(_ variant: String?, _ source: String, _ view: some View) -> HostedCase {
  HostedCase(kind: "menu-button", variant: variant, source: source, sizes: sizesShown, given: ["label": ["Sort"]], said: [.nothing], words: "Sort", place: .start, probes: menuParts, view: AnyView(view))
}

private func label(_ part: String?, _ given: Facts, _ view: some View) -> HostedCase {
  HostedCase(kind: "icon-label", source: "SwiftUI.Label", sizes: part == nil ? sizesShown : [], given: given, said: [.nothing], part: part, words: "Tea", place: part == "text" ? .start : .end, probes: labelParts, view: AnyView(view))
}

/// A form with other rows than boxes, in a room of its own size.
private func form(_ part: String, _ variant: String?, _ width: CGFloat, _ height: CGFloat, _ view: some View) -> HostedCase {
  HostedCase(kind: "form", variant: variant, source: "SwiftUI.FormStyle.\(variant ?? "columns")", states: [[]], said: [.nothing], part: part, view: AnyView(view.frame(width: width, height: height)))
}

private func field(_ variant: String?, _ source: String, _ view: some View) -> HostedCase {
  HostedCase(kind: "text-field", variant: variant, source: "SwiftUI.TextFieldStyle.\(source)", given: ["text": ["Ada"]], said: [.nothing], words: "Ada", place: .start, view: AnyView(view.frame(width: 160)))
}
private let name = TextField("Name", text: .constant("Ada"))
private let tea = Label { Text("Tea") } icon: { picture }

let plainCases: [HostedCase] = [
  menu("borderless", "SwiftUI.MenuStyle.borderlessButton", Menu("Sort") { Button("Name") {} }.menuStyle(.borderlessButton)),
  menu("borderless-plain", "SwiftUI.BorderlessButtonMenuButtonStyle", MenuButton("Sort") { Button("Name") {} }.menuButtonStyle(BorderlessButtonMenuButtonStyle())),
  menu(nil, "SwiftUI.MenuStyle.button", Menu("Sort") { Button("Name") {} }.menuStyle(.button)),
  label(nil, ["label": ["Tea"], "icon": [icon]], tea), label("picture", ["icon": [icon]], tea.labelStyle(.iconOnly)), label("text", ["label": ["Tea"]], tea.labelStyle(.titleOnly)),
  field("borderless", "plain", name.textFieldStyle(.plain)), field(nil, "roundedBorder", name.textFieldStyle(.roundedBorder)),
  HostedCase(kind: "form", source: "SwiftUI.FormStyle.columns", states: [[]], given: boxes, said: [.nothing], probes: columnParts, view: AnyView(Form { wifi; sound }.formStyle(.columns))),
  HostedCase(kind: "form", variant: "grouped", source: "SwiftUI.FormStyle.grouped", states: [[]], given: boxes, said: [.nothing], probes: cardParts, view: AnyView(Form { wifi; sound }.formStyle(.grouped).frame(width: 300, height: 160))),
  form("fields", nil, 300, 80, Form { name; wifi }.formStyle(.columns)), form("fields", "grouped", 300, 200, Form { name; Text("Note"); wifi }.formStyle(.grouped)),
  form("sections", "grouped", 300, 240, Form { Section("Net") { wifi }; Section { sound } footer: { Text("Loud") } }.formStyle(.grouped)),
]
