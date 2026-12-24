// Parts of controls that UIKit draws in no picture of its own layers: the paste button, whose
// words another process draws, and the mark in a text field that clears it.
import UIKit

private let ways: [(UIPasteControl.DisplayMode, UIButton.Configuration.CornerStyle)] = [
  (.iconAndLabel, .dynamic), (.iconOnly, .dynamic), (.labelOnly, .dynamic),
  (.iconAndLabel, .small), (.iconAndLabel, .medium), (.iconAndLabel, .large), (.iconAndLabel, .capsule), (.iconAndLabel, .fixed),
]

/// The paste buttons one below the other, 60 points apart, each as large as it wants to be.
@MainActor private func pasteButtons() -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = .systemBackground
  UIPasteboard.general.string = "Text"
  let target = UITextField(frame: CGRect(x: 20, y: 700, width: 200, height: 40))
  target.borderStyle = .roundedRect
  page.view.addSubview(target)
  for (at, (mode, corners)) in ways.enumerated() {
    let configuration = UIPasteControl.Configuration()
    (configuration.displayMode, configuration.cornerStyle) = (mode, corners)
    let button = UIPasteControl(configuration: configuration)
    button.target = target
    button.frame = CGRect(origin: CGPoint(x: 40, y: 100 + 60 * at), size: button.intrinsicContentSize)
    page.view.addSubview(button)
  }
  return page
}

/// Fields with the mark that clears them, one below the other: with a border and without, and one
/// that cannot be changed.
@MainActor private func clearedFields() -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = .systemBackground
  let styles: [(UITextField.BorderStyle, Bool)] = [(.roundedRect, true), (.none, true), (.roundedRect, false)]
  for (at, (style, isEnabled)) in styles.enumerated() {
    let field = UITextField(frame: CGRect(x: 40, y: 100 + 80 * at, width: 200, height: 34))
    (field.borderStyle, field.text, field.clearButtonMode, field.isEnabled) = (style, "Text", .always, isEnabled)
    page.view.addSubview(field)
  }
  return page
}

@MainActor let partCases: [PanelCase] = [
  PanelCase(id: "paste-buttons", source: "UIPasteControl.Configuration", isFull: true) { pasteButtons() },
  PanelCase(id: "text-field-clear", source: "UITextField.clearButtonMode", isFull: true) { clearedFields() },
]
