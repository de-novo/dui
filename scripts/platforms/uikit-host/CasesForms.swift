// A form in columns: its rows lie under each other without cards, with their titles in a column of
// their own.
import SwiftUI
import UIKit

private let width: CGFloat = 320

private func form<Content: View>(_ example: String, _ content: [Any], titled: Bool = false, @ViewBuilder _ make: @escaping () -> Content) -> Spec {
  Spec(kind: "form", variant: nil, example: example, source: "SwiftUI.FormStyle.columns", slots: ["content": content], numbers: titled ? ["titled": 1] : [:], make: {
    let content = Form { make() }.formStyle(.columns).frame(width: width)
    return hosted(content)
  })
}

let formSpecs: [Spec] = [
  form("blocks", [box(60, 20), box(100, 30)]) {
    block(60, 20)
    block(100, 30)
  },
  form("texts", [["text": "Alpha"], ["text": "Beta gamma"]]) {
    Text("Alpha")
    Text("Beta gamma")
  },
  form("labelled", ["One", box(80, 20), "Longer title", box(50, 30)], titled: true) {
    LabeledContent("One") { block(80, 20) }
    LabeledContent("Longer title") { block(50, 30) }
  },
  form("mixed", ["One", box(80, 20), "", box(100, 30)], titled: true) {
    LabeledContent("One") { block(80, 20) }
    block(100, 30)
  },
  form("controls", ["Sound", inner("switch", state: ["checked"]), "", inner("text-field", variant: "borderless", ["text": ["Ada"]])], titled: true) {
    Toggle("Sound", isOn: .constant(true))
    TextField("Name", text: .constant("Ada"))
  },
  form("sections", [box(60, 20), ["text": "Head"], box(100, 30)]) {
    block(60, 20)
    Section { block(100, 30) } header: { Text("Head") }
  },
]
