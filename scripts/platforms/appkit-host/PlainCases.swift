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

private func menu(_ variant: String?, _ source: String, _ view: some View) -> HostedCase {
  HostedCase(kind: "menu-button", variant: variant, source: source, sizes: sizesShown, given: ["label": ["Sort"]], said: [.nothing], words: "Sort", place: .start, view: AnyView(view))
}

private func label(_ part: String?, _ given: Facts, _ view: some View) -> HostedCase {
  HostedCase(kind: "icon-label", source: "SwiftUI.Label", sizes: part == nil ? sizesShown : [], given: given, said: [.nothing], part: part, words: "Tea", place: part == "text" ? .start : .end, view: AnyView(view))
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
  HostedCase(kind: "form", source: "SwiftUI.FormStyle.columns", states: [[]], given: boxes, said: [.nothing], view: AnyView(Form { wifi; sound }.formStyle(.columns))),
  HostedCase(kind: "form", variant: "grouped", source: "SwiftUI.FormStyle.grouped", states: [[]], given: boxes, said: [.nothing], view: AnyView(Form { wifi; sound }.formStyle(.grouped).frame(width: 300, height: 160))),
]
