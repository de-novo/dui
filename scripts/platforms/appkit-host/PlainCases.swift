// What SwiftUI writes without a border: the labels of menus, texts beside a picture, fields to type
// in and the rows of a form.
import AppKit
import SwiftUI

private let picture = Image(nsImage: blockImage(16))
private let icon: Facts = ["block": ["width": 16, "height": 16, "color": "#008080"]]
private let wifi = Toggle("Wifi", isOn: .constant(true))
private let sound = Toggle("Sound", isOn: .constant(false))
private func box(_ label: String, isOn: Bool) -> Facts { ["kind": "checkbox", "variant": "swiftui", "state": isOn ? ["checked"] : [], "slots": ["label": [label]]] }
private let boxes: Facts = ["content": [box("Wifi", isOn: true), box("Sound", isOn: false)]]
/// A section of a grouped form, whose rows write a box as a small switch.
private func section(_ rows: [Any], _ others: Facts = [:]) -> Facts {
  let content = rows.map { ["kind": "list-row", "slots": ["content": [$0]]] as Facts }
  return ["kind": "list-section", "variant": "grouped", "slots": others.merging(["content": content]) { $1 }]
}
private func flip(_ label: String, isOn: Bool) -> Facts { ["kind": "switch", "size": "mini", "state": isOn ? ["checked"] : [], "slots": ["label": [label]]] }
private let entry: Facts = ["kind": "text-field", "slots": ["text": ["Ada"]]]
private let titledEntry: Facts = ["kind": "text-field", "slots": ["placeholder": ["Name"], "text": ["Ada"]]]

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
    "card": .fill(view.bounds, background: (2, 2)), "cardCorner": .fill(NSRect(x: 16, y: 16, width: 14, height: 16), background: (2, 2)), "line": .extent(150, 57.25), "lineColor": .color(150, 57.25),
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

/// The title of a field beside it.
private func fieldParts(_ view: NSView) -> [String: Probe] {
  ["title": .text(NSRect(x: 0, y: 20, width: 38, height: 18), "Name"), "field": .fill(NSRect(x: 40, y: 8, width: 265, height: 38), background: (41, 9))]
}
/// The cards of two sections, one under the other, the title of the first and the footer of the last.
private func sectionParts(_ view: NSView) -> [String: Probe] {
  [
    "firstCard": .fill(NSRect(x: 10, y: 42, width: 280, height: 45), background: (12, 60)), "secondCard": .fill(NSRect(x: 10, y: 88, width: 280, height: 44), background: (12, 110)), "title": .text(NSRect(x: 26, y: 18, width: 60, height: 22), "Net"),
    "footer": .text(NSRect(x: 26, y: 134, width: 60, height: 22), "Loud"),
  ]
}

/// A form with other rows than boxes, in a room of its own size.
private func form(_ part: String, _ variant: String?, _ width: CGFloat, _ height: CGFloat, _ content: [Any], _ probes: @escaping (NSView) -> [String: Probe], _ view: some View) -> HostedCase {
  HostedCase(kind: "form", variant: variant, source: "SwiftUI.FormStyle.\(variant ?? "columns")", states: [[]], given: ["content": content], counts: variant == nil ? ["titled": 1] : ["sections": 1], said: [.nothing], part: part, probes: probes, view: AnyView(view.frame(width: width, height: height)))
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
  HostedCase(kind: "form", variant: "grouped", source: "SwiftUI.FormStyle.grouped", states: [[]], given: ["content": [section([flip("Wifi", isOn: true), flip("Sound", isOn: false)])]], counts: ["sections": 1], said: [.nothing], probes: cardParts, view: AnyView(Form { wifi; sound }.formStyle(.grouped).frame(width: 300, height: 160))),
  form("fields", nil, 300, 80, ["Name", entry, "", box("Wifi", isOn: true)], fieldParts, Form { name; wifi }.formStyle(.columns)), form("fields", "grouped", 300, 200, [section([titledEntry, "Note", flip("Wifi", isOn: true)])], { _ in [:] }, Form { name; Text("Note"); wifi }.formStyle(.grouped)),
  form("sections", "grouped", 300, 240, [section([flip("Wifi", isOn: true)], ["title": ["Net"]]), section([flip("Sound", isOn: false)], ["footer": ["Loud"]])], sectionParts, Form { Section("Net") { wifi }; Section { sound } footer: { Text("Loud") } }.formStyle(.grouped)),
]
