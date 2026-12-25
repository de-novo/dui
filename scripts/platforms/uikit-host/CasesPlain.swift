// The plainest controls, which an application often shows without a style: a label, a link, a line
// between two views, and a field that hides what a person writes.
import SwiftUI
import UIKit

private func label(_ change: (UILabel) -> Void = { _ in }) -> UIView {
  let label = UILabel()
  label.text = "Label"
  change(label)
  return label
}

private let labelSpecs: [Spec] = [
  Spec(kind: "text-label", variant: nil, source: "UIKit.UILabel", slots: ["content": ["Label"]], make: { label() }),
  Spec(kind: "text-label", variant: nil, example: "swiftui", source: "SwiftUICore.Text", ownProbes: { ["words.content": .text($0.bounds, "Label")] },
       slots: ["content": ["Label"]], make: { hosted(Text("Label")) }),
]

private let webPage = URL(fileURLWithPath: "/")
private let linkSpecs: [Spec] = [
  Spec(kind: "link", variant: nil, source: "SwiftUI.Link", ownProbes: { ["words.label": .text($0.bounds, "Label")] },
       slots: ["label": ["Label"]], make: { hosted(Link("Label", destination: webPage)) }),
]

private func lineProbes(_ view: UIView) -> [String: Probe] { ["line": .fill(view.bounds.insetBy(dx: -2, dy: -2), background: around)] }
private func dividerOn(_ name: String, _ ground: Color, _ hex: String) -> Spec {
  Spec(kind: "divider", variant: nil, example: "on-\(name)", source: "SwiftUI.Divider", ownProbes: lineProbes, background: hex,
       make: { hosted(Divider().frame(width: 60).background(ground)) })
}
private let dividerSpecs: [Spec] = [
  Spec(kind: "divider", variant: nil, source: "SwiftUI.Divider", ownProbes: lineProbes, make: { hosted(Divider().frame(width: 60)) }),
  Spec(kind: "divider", variant: "vertical", source: "SwiftUI.Divider", ownProbes: lineProbes, make: { hosted(HStack { Divider() }.frame(height: 20).fixedSize()) }),
  // Two grounds tell how much the line lets through.
  dividerOn("black", .black, "#000000"),
  dividerOn("white", .white, "#ffffff"),
]

private func secret(_ style: UITextField.BorderStyle, text: String? = "Text") -> UIView {
  let field = UITextField()
  field.borderStyle = style
  field.isSecureTextEntry = true
  field.text = text
  field.placeholder = "Code"
  return field
}

/// The dots of a field that hides its text, on the color of the field.
private func secretProbes(_ view: UIView) -> [String: Probe] {
  let inner = view.bounds.insetBy(dx: 1, dy: 4)
  return fieldProbes(view).merging(["bullets": .markOnFill(inner)]) { $1 }
}

private let secretSpecs: [Spec] = [
  Spec(kind: "password-field", variant: nil, source: "UITextField.isSecureTextEntry", states: [[], ["disabled"]], frame: CGSize(width: 160, height: 0), ownProbes: secretProbes,
       make: { secret(.roundedRect) }),
  Spec(kind: "password-field", variant: nil, example: "empty", source: "UITextField.isSecureTextEntry", frame: CGSize(width: 160, height: 0), ownProbes: fieldProbes,
       make: { secret(.roundedRect, text: nil) }),
  Spec(kind: "password-field", variant: "borderless", source: "SwiftUI.SecureField", ownProbes: { ["bullets": .markOnFill($0.bounds)] },
       slots: ["text": ["Text"]], make: { hosted(SecureField("Code", text: .constant("Text")).frame(width: 160)) }),
]

let plainSpecs = labelSpecs + linkSpecs + dividerSpecs + secretSpecs
