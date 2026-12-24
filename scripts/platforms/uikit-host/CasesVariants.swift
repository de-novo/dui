// The styles of a control that its plain cases leave out: older kinds of buttons, bordered fields,
// a slider without a thumb, segments as wide as their titles.
import SwiftUI
import UIKit

private let fieldSize = CGSize(width: 160, height: 0)

private func typed(_ type: UIButton.ButtonType) -> UIView {
  let button = UIButton(type: type)
  button.setTitle("Button", for: .normal)
  return button
}

private let typedSpecs: [Spec] = [("system", UIButton.ButtonType.system), ("custom", .custom)].map { name, type in
  Spec(kind: "button", variant: name, source: "UIButton.ButtonType.\(name)", states: pressable, make: { typed(type) })
}

private func paste(_ display: UIPasteControl.DisplayMode, _ corners: UIButton.Configuration.CornerStyle) -> UIView {
  let configuration = UIPasteControl.Configuration()
  configuration.displayMode = display
  configuration.cornerStyle = corners
  return UIPasteControl(configuration: configuration)
}

private func pasteSpec(_ example: String?, _ source: String, _ numbers: Facts = [:], _ display: UIPasteControl.DisplayMode = .iconAndLabel,
                       _ corners: UIButton.Configuration.CornerStyle = .dynamic) -> Spec {
  Spec(kind: "paste-button", variant: nil, example: example, source: "UIPasteControl.Configuration\(source)", ownProbes: buttonProbes,
       numbers: numbers, make: { paste(display, corners) })
}

private let pasteSpecs: [Spec] = [
  pasteSpec(nil, "()"),
  pasteSpec("icon", ".displayMode", ["icon-only": 1], .iconOnly),
  pasteSpec("label", ".displayMode", ["label-only": 1], .labelOnly),
  pasteSpec("small-corners", ".cornerStyle", ["small-corners": 1], .iconAndLabel, .small),
  pasteSpec("medium-corners", ".cornerStyle", ["medium-corners": 1], .iconAndLabel, .medium),
  pasteSpec("large-corners", ".cornerStyle", ["large-corners": 1], .iconAndLabel, .large),
  pasteSpec("fixed-corners", ".cornerStyle", ["fixed-corners": 1], .iconAndLabel, .fixed),
  pasteSpec("capsule", ".cornerStyle", ["capsule": 1], .iconAndLabel, .capsule),
]

private func field(_ change: (UITextField) -> Void) -> UIView {
  let field = UITextField()
  field.text = "Text"
  change(field)
  return field
}

/// The round button at the end of a new field fades in.
private let clearFades: TimeInterval = 0.7

private let borderedSpecs: [Spec] = [
  Spec(kind: "text-field", variant: "line", source: "UITextField.BorderStyle.line", states: [[], ["disabled"]], frame: fieldSize, make: { field { $0.borderStyle = .line } }),
  Spec(kind: "text-field", variant: "bezel", source: "UITextField.BorderStyle.bezel", states: [[], ["disabled"]], frame: fieldSize, make: { field { $0.borderStyle = .bezel } }),
  Spec(kind: "text-field", variant: nil, example: "clear", source: "UITextField.clearButtonMode", frame: fieldSize, ownProbes: clearProbes, numbers: ["clear-button": 1], moves: clearFades,
       make: { field { $0.borderStyle = .roundedRect; $0.clearButtonMode = .always } }),
  Spec(kind: "text-field", variant: "borderless", example: "clear", source: "UITextField.clearButtonMode", frame: fieldSize, ownProbes: clearProbes, numbers: ["clear-button": 1], moves: clearFades,
       make: { field { $0.clearButtonMode = .always } }),
]

/// The round button at the end of a field.
private func clearProbes(_ view: UIView) -> [String: Probe] {
  guard let field = view as? UITextField else { return [:] }
  return fieldProbes(view).merging(["clear": .markOnFill(field.clearButtonRect(forBounds: field.bounds).insetBy(dx: -1, dy: -1))]) { $1 }
}

private func searchBar(_ change: (UISearchBar) -> Void) -> UIView {
  let bar = UISearchBar()
  bar.placeholder = "Search"
  change(bar)
  bar.frame.size = CGSize(width: 320, height: bar.sizeThatFits(CGSize(width: 320, height: 0)).height)
  return bar
}

private func searchSpec(_ example: String, _ source: String, _ numbers: Facts, _ change: @escaping (UISearchBar) -> Void) -> Spec {
  Spec(kind: "search-field", variant: "bar", example: example, source: "UISearchBar.\(source)",
       ownProbes: { view in ["ground": .color(CGPoint(x: 3, y: view.bounds.midY)), "top": .extent(CGPoint(x: view.bounds.midX, y: 0.2)),
                             "field": .extent(CGPoint(x: view.bounds.midX, y: view.bounds.midY))] },
       numbers: numbers, inset: 0, make: { searchBar(change) })
}

private let searchStyleSpecs: [Spec] = [
  searchSpec("default", "SearchBarStyle.default", [:]) { _ in },
  searchSpec("minimal", "SearchBarStyle.minimal", ["minimal": 1]) { $0.searchBarStyle = .minimal },
  searchSpec("dark", "barStyle", ["dark": 1]) { $0.barStyle = .black },
  searchSpec("opaque", "isTranslucent", ["opaque": 1]) { $0.isTranslucent = false },
]

/// Segments that are as wide as their words ask for, in a control of this width or its own.
private func sharedByContent(_ example: String, _ titles: [String], width: CGFloat?) -> Spec {
  Spec(kind: "segmented-control", variant: nil, example: example, source: "UISegmentedControl.apportionsSegmentWidthsByContent", frame: width.map { CGSize(width: $0, height: 0) },
       numbers: ["by-content": 1],
       make: {
         let control = UISegmentedControl(items: titles)
         control.selectedSegmentIndex = 0
         control.apportionsSegmentWidthsByContent = true
         return control
       })
}

private let numberSpecs: [Spec] = [
  Spec(kind: "progress-bar", variant: "bar", source: "UIProgressView.Style.bar", frame: fieldSize,
       make: { let bar = UIProgressView(progressViewStyle: .bar); bar.progress = 0.4; return bar }),
  Spec(kind: "slider", variant: nil, example: "no-thumb", source: "UISlider.Style.thumbless", states: [[], ["disabled"]], frame: CGSize(width: 240, height: 0), numbers: ["no-thumb": 1],
       make: { let slider = UISlider(); slider.value = 0.3; slider.sliderStyle = .thumbless; return slider }),
  sharedByContent("by-content", ["One", "A longer one", "3"], width: 240),
  sharedByContent("by-content-wide", ["One", "A longer one", "3"], width: 340),
  sharedByContent("by-content-own", ["One", "A longer one", "3"], width: nil),
  sharedByContent("by-content-four", ["One", "Some", "A longer one", "Three"], width: 340),
]

private func calendar(_ design: UIFontDescriptor.SystemDesign) -> UIView {
  let view = calendarView(nil)
  (view as? UICalendarView)?.fontDesign = design
  return view
}

private let calendarFontSpecs: [Spec] = [("rounded", UIFontDescriptor.SystemDesign.rounded), ("serif", .serif), ("monospaced", .monospaced)].map { name, design in
  Spec(kind: "calendar", variant: nil, example: "\(name)-font", source: "UICalendarView.fontDesign", slots: ["month": ["January 2026"]],
       numbers: ["days": 31, "firstWeekday": 4, "rows": 5, "\(name)-font": 1], make: { calendar(design) })
}

let variantSpecs = typedSpecs + pasteSpecs + borderedSpecs + searchStyleSpecs + numberSpecs + calendarFontSpecs
