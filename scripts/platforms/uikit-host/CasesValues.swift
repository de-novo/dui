// Controls that show a number, a color or a page: the gauge, the color well, the page dots, and
// the parts an application adds to a slider or a stepper.
import SwiftUI
import UIKit

private func slider(_ change: (UISlider) -> Void) -> UIView {
  let slider = UISlider()
  slider.value = 0.3
  change(slider)
  return slider
}

private func sliderSpec(_ example: String, _ source: String, slots: [String: [Any]] = [:], numbers: Facts = [:], _ change: @escaping (UISlider) -> Void) -> Spec {
  Spec(kind: "slider", variant: nil, example: example, source: source, frame: CGSize(width: 240, height: 0),
       slots: slots, numbers: numbers, make: { slider(change) })
}

private func well(_ color: UIColor?) -> UIView {
  let well = UIColorWell()
  well.selectedColor = color
  return well
}

/// Page dots are white unless the application colors them, so they stand on black.
func pageDots(_ change: (UIPageControl) -> Void) -> UIView {
  let dots = UIPageControl()
  dots.numberOfPages = 3
  dots.currentPage = 1
  dots.backgroundColor = .black
  change(dots)
  // The control changes its own frame with the page it shows, so a view of the size it answers
  // for this many pages holds it.
  let holder = UIView(frame: CGRect(origin: .zero, size: dots.size(forNumberOfPages: 3)))
  holder.backgroundColor = .black
  dots.frame = holder.bounds
  dots.autoresizingMask = [.flexibleWidth, .flexibleHeight]
  holder.addSubview(dots)
  return holder
}

private let red = "#ff0000"

let valueSpecs: [Spec] = [
  Spec(kind: "gauge", variant: nil, source: "SwiftUI.Gauge.init(value:in:label:currentValueLabel:minimumValueLabel:maximumValueLabel:)",
       slots: ["label": ["Label"], "value-label": ["40"], "minimum-label": ["0"], "maximum-label": ["9"]],
       numbers: ["value": 0.4, "minimum": 0, "maximum": 1],
       make: {
         hosted(Gauge(value: 0.4) { Text("Label") } currentValueLabel: { Text("40") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") }
           .frame(width: 200))
       }),
  Spec(kind: "gauge", variant: nil, example: "bare", source: "SwiftUI.Gauge.init(value:in:label:)",
       slots: ["label": ["Label"]], numbers: ["value": 0.4, "minimum": 0, "maximum": 1],
       make: { hosted(Gauge(value: 0.4) { Text("Label") }.frame(width: 200)) }),
  Spec(kind: "color-button", variant: nil, source: "UIColorWell()", states: [[], ["disabled"]], accent: red,
       make: { well(UIColor(red: 1, green: 0, blue: 0, alpha: 1)) }),
  Spec(kind: "color-button", variant: nil, example: "empty", source: "UIColorWell()", make: { well(nil) }),
  Spec(kind: "color-button", variant: nil, example: "label", source: "SwiftUI.ColorPicker.init(_:selection:supportsOpacity:)",
       slots: ["label": ["Label"]], accent: red,
       make: { hosted(ColorPicker("Label", selection: .constant(Color(red: 1, green: 0, blue: 0))).frame(width: 200)) }),
  Spec(kind: "page-indicator", variant: nil, source: "UIPageControl()",
       numbers: ["count": 3, "index": 1], background: "#000000", make: { pageDots { _ in } }),
  Spec(kind: "page-indicator", variant: nil, example: "progress", source: "UIPageControlProgress()",
       numbers: ["count": 3, "index": 0, "progress": 0.5], background: "#000000",
       make: {
         pageDots {
           let progress = UIPageControlProgress()
           progress.currentProgress = 0.5
           $0.currentPage = 0
           $0.progress = progress
         }
       }),
  Spec(kind: "page-indicator", variant: "prominent", source: "UIPageControl.backgroundStyle",
       numbers: ["count": 3, "index": 1], background: "#000000", moves: 0.5, make: { pageDots { $0.backgroundStyle = .prominent } }),
  Spec(kind: "page-indicator", variant: "prominent", example: "on-white", source: "UIPageControl.backgroundStyle",
       numbers: ["count": 3, "index": 1], background: "#ffffff", moves: 0.5, make: { pageDots { $0.backgroundStyle = .prominent; $0.backgroundColor = .white } }),
  Spec(kind: "page-indicator", variant: nil, example: "pictures", source: "UIPageControl.preferredIndicatorImage",
       slots: ["content": [box(12, 8), box(12, 8), box(12, 8)]], numbers: ["count": 3, "index": 1], background: "#000000",
       make: { pageDots { $0.preferredIndicatorImage = blockImage(12, 8) } }),
  Spec(kind: "stepper", variant: nil, example: "label", source: "SwiftUI.Stepper.init(_:value:in:step:onEditingChanged:)",
       slots: ["label": ["Label"]], numbers: ["value": 1, "minimum": 0, "maximum": 9],
       make: { hosted(Stepper("Label", value: .constant(1), in: 0...9).frame(width: 240)) }),
  sliderSpec("images", "UISlider.minimumValueImage", slots: ["minimum-image": [box(16, 12)], "maximum-image": [box(24, 18)]]) {
    $0.minimumValueImage = blockImage(16, 12)
    $0.maximumValueImage = blockImage(24, 18)
  },
  Spec(kind: "slider", variant: nil, example: "labels", source: "SwiftUI.Slider.init(value:in:label:minimumValueLabel:maximumValueLabel:onEditingChanged:)",
       slots: ["minimum-label": ["0"], "maximum-label": ["9"]], numbers: ["value": 0.3, "minimum": 0, "maximum": 1],
       make: { hosted(Slider(value: .constant(0.3)) { Text("Label") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") }.frame(width: 240)) }),
  // SwiftUI marks the steps of a slider by itself, or as the application says for each value.
  Spec(kind: "slider", variant: nil, example: "steps", source: "SwiftUI.Slider.init(value:in:step:onEditingChanged:)",
       numbers: ["value": 3, "minimum": 0, "maximum": 10, "tickMarks": 6],
       make: { hosted(Slider(value: .constant(3), in: 0...10, step: 2).frame(width: 240)) }),
  Spec(kind: "slider", variant: nil, example: "step-ticks", source: "SwiftUI.Slider.init(value:in:step:neutralValue:enabledBounds:label:currentValueLabel:minimumValueLabel:maximumValueLabel:tick:onEditingChanged:)",
       slots: ["minimum-label": ["0"], "maximum-label": ["9"]], numbers: ["value": 3, "minimum": 0, "maximum": 10, "tickMarks": 3],
       make: {
         hosted(Slider(value: .constant(3), in: 0...10, step: 1) { Text("Label") } currentValueLabel: { Text("3") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") } tick: { value in
           value.truncatingRemainder(dividingBy: 5) == 0 ? SliderTick(value) : nil
         }.frame(width: 240))
       }),
  sliderSpec("neutral", "UISlider.TrackConfiguration.neutralValue", numbers: ["neutral": 0.6]) {
    $0.trackConfiguration = .init(allowsTickValuesOnly: false, neutralValue: 0.6, ticks: [])
  },
  sliderSpec("ticks", "UISlider.TrackConfiguration.ticks", numbers: ["tickMarks": 3]) {
    $0.trackConfiguration = .init(allowsTickValuesOnly: false, neutralValue: 0, ticks: [0, 0.5, 1].map { .init(position: $0) })
  },
]

private func field(_ change: (UITextField) -> Void) -> UIView {
  let field = UITextField()
  field.text = "Text"
  change(field)
  return field
}

let fieldSpecs: [Spec] = [
  Spec(kind: "text-field", variant: nil, example: "icons", source: "UITextField.leftView", frame: CGSize(width: 200, height: 0),
       slots: ["leading-icon": [box(16, 16)], "trailing-icon": [box(20, 10)]],
       make: {
         field {
           $0.borderStyle = .roundedRect
           $0.leftView = UIImageView(image: blockImage(16, 16))
           $0.rightView = UIImageView(image: blockImage(20, 10))
           ($0.leftViewMode, $0.rightViewMode) = (.always, .always)
         }
       }),
  Spec(kind: "text-field", variant: "borderless", source: "UITextField.BorderStyle.none", states: [[], ["disabled"]],
       frame: CGSize(width: 200, height: 0), make: { field { $0.borderStyle = .none } }),
]

/// Content in the color of a text, as the comparison draws it.
private func inked(_ width: CGFloat, _ height: CGFloat) -> some View {
  Rectangle().fill(.primary).frame(width: width, height: height)
}

/// The box of a group, around plain content.
let boxSpecs: [Spec] = [
  Spec(kind: "group-box", variant: nil, source: "SwiftUI.GroupBox.init(_:content:)",
       slots: ["label": ["Label"], "content": [box(100, 20)]], make: { hosted(GroupBox("Label") { inked(100, 20) }.fixedSize()) }),
  Spec(kind: "group-box", variant: nil, example: "bare", source: "SwiftUI.GroupBox.init(content:)",
       slots: ["content": [box(100, 20)]], make: { hosted(GroupBox { inked(100, 20) }.fixedSize()) }),
  Spec(kind: "group-box", variant: nil, example: "wide", source: "SwiftUI.GroupBox.init(label:content:)",
       slots: ["label": ["Label"], "content": [box(100, 20)]], make: { hosted(GroupBox(label: Text("Label")) { inked(100, 20) }.frame(width: 300)) }),
]

/// What a button shows beside its title.
let buttonPartSpecs: [Spec] = [
  ("subtitle", { $0.subtitle = "Subtitle" }), ("icon", { ($0.image, $0.subtitle) = (blockImage(16, 16), "Subtitle") }),
  ("indicator", { $0.indicator = .popup }),
].map { (example: String, change: @escaping (inout UIButton.Configuration) -> Void) in
  let slots: [String: [String: [Any]]] = ["subtitle": ["subtitle": ["Subtitle"]], "icon": ["subtitle": ["Subtitle"], "icon": [box(16, 16)]]]
  return Spec(kind: "button", variant: "filled", example: example, source: "UIButton.Configuration.\(example)", sizes: [.medium],
       slots: slots[example, default: [:]], numbers: example == "indicator" ? ["indicator": 1] : [:],
       make: {
         var configuration = UIButton.Configuration.filled()
         change(&configuration)
         return button(configuration)
       })
}

/// The text of a menu picker and the two arrows at its end, each in its half of the height.
func arrowProbes(_ view: UIView) -> [String: Probe] {
  let (width, middle) = (view.bounds.width, view.bounds.midY)
  let half = { (y: CGFloat) in Probe.fill(CGRect(x: width - 27, y: y, width: 23, height: middle - 2), background: CGPoint(x: 2, y: 2)) }
  return ["up": half(2), "down": half(middle), "words.text": .text(CGRect(x: 4, y: 2, width: width - 32, height: 2 * middle - 4), "Option")]
}
