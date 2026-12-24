// The pictures that an application puts in place of the parts of a control, and the forms of
// controls that have no picture of their own yet: a slider without a thumb, segments as wide as
// their titles, a field that grows with its lines.
import SwiftUI
import UIKit

private let (green, orange, plum, pale) = (plate(0, 0.6, 0.4), plate(1, 0.6, 0), plate(0.8, 0, 0.4), plate(0.8, 0.9, 1))
private func plum(_ width: CGFloat, _ height: CGFloat) -> UIImage { plate(0.8, 0, 0.4, CGSize(width: width, height: height)) }

/// The colors along one height of a view, each as the run of it from side to side.
private func across(_ heights: [String: CGFloat]) -> (UIView) -> [String: Probe] {
  { view in
    var probes: [String: Probe] = [:]
    for (name, part) in heights {
      let y = view.bounds.height * part
      probes[name] = .segments(y)
      for (side, x) in [("start", 2.0), ("quarter", view.bounds.width * 0.15), ("middle", view.bounds.midX), ("end", view.bounds.width - 2)] {
        probes["\(name).\(side)"] = .extent(CGPoint(x: x, y: y))
      }
    }
    return probes
  }
}

/// A block that UIKit makes as wide as its place, at its own height or at that of the place.
private func block(_ color: String, width: Double? = nil, height: Double? = nil) -> Any {
  var box: Facts = ["color": color]
  if let width { box["width"] = width }
  if let height { box["height"] = height }
  return ["box": box]
}
private let (greenColor, orangeColor, plumColor, paleColor) = ("#009966", "#ff9900", "#cc0066", "#cce6ff")

private func sliderSpec(_ example: String, _ source: String, states: [[String]] = [[], ["disabled"]], numbers: Facts = [:], slots: [String: [Any]] = [:], _ change: @escaping (UISlider) -> Void) -> Spec {
  Spec(kind: "slider", variant: nil, example: example, source: "UISlider.\(source)", states: states, frame: CGSize(width: 160, height: 0),
       ownProbes: { view in sliderProbes(view).merging(across(["row": 0.5])(view)) { $1 } }, slots: slots, numbers: numbers.merging(["value": 0.3]) { $1 },
       make: {
         let slider = UISlider()
         slider.value = 0.3
         change(slider)
         return slider
       })
}

private func barSpec(_ example: String, _ source: String, slots: [String: [Any]] = [:], _ change: @escaping (UIProgressView) -> Void) -> Spec {
  Spec(kind: "progress-bar", variant: example == "bar" ? "bar" : nil, example: example == "bar" ? nil : example, source: "UIProgressView.\(source)", frame: CGSize(width: 160, height: 0), ownProbes: across(["row": 0.5]),
       slots: slots, numbers: ["value": 0.4],
       make: {
         let bar = UIProgressView(progressViewStyle: .default)
         bar.progress = 0.4
         change(bar)
         return bar
       })
}

private func stepperSpec(_ example: String, _ source: String, states: [[String]] = [[], ["disabled"]], _ change: @escaping (UIStepper) -> Void) -> Spec {
  Spec(kind: "stepper", variant: nil, example: example, source: "UIStepper.\(source)", states: states, ownProbes: across(["row": 0.5, "top": 0.15]),
       make: {
         let stepper = UIStepper()
         change(stepper)
         return stepper
       })
}

private func segmentSpec(_ example: String, _ source: String, titles: [String] = ["One", "Two", "Three"], width: CGFloat? = nil, numbers: Facts = [:], slots: [String: [Any]] = [:], _ change: @escaping (UISegmentedControl) -> Void) -> Spec {
  Spec(kind: "segmented-control", variant: nil, example: example, source: "UISegmentedControl.\(source)", frame: width.map { CGSize(width: $0, height: 0) },
       ownProbes: across(["row": 0.15, "low": 0.5]),
       slots: ["content": titles.enumerated().map { inner("segment", state: $0 == 0 ? ["selected"] : [], ["label": [$1]]) }].merging(slots) { $1 }, numbers: numbers,
       make: {
         let control = UISegmentedControl(items: titles)
         control.selectedSegmentIndex = 0
         change(control)
         return control
       })
}

/// The round button at the end of a new field fades in.
private let clearFades: TimeInterval = 0.7

private func fieldSpec(_ example: String, _ source: String, states: [[String]] = [[], ["disabled"]], bordered: Bool = false, slots: [String: [Any]] = [:], numbers: Facts = [:], moves: TimeInterval = 0, _ change: @escaping (UITextField) -> Void) -> Spec {
  Spec(kind: "text-field", variant: bordered ? nil : "borderless", example: example, source: "UITextField.\(source)", states: states, frame: CGSize(width: 160, height: 0),
       ownProbes: { view in across(["row": 0.5, "top": 0.05])(view).merging(numbers["clear-button"] == nil ? [:] : clearProbes(view)) { $1 } }, slots: slots, numbers: numbers, moves: moves,
       make: {
         let field = UITextField()
         field.text = "Text"
         change(field)
         return field
       })
}

private func growing(_ example: String, _ words: String, style: some TextFieldStyle, lines: ClosedRange<Int>? = nil) -> Spec {
  Spec(kind: "text-field", variant: example.hasPrefix("rounded") ? nil : "borderless", example: example, source: "SwiftUI.TextField.init(_:text:axis:)",
       ownProbes: { view in rowProbes(view).merging(fieldProbes(view)) { $1 } }, slots: ["text": [words]], numbers: ["grows": 1],
       make: { hosted(TextField("Label", text: .constant(words), axis: .vertical).textFieldStyle(style).lineLimit(lines ?? 1...20).frame(width: 160)) })
}

private let long = "One two three four five six seven eight"

/// The second of three pages is shown.
private func pagesSpec(_ example: String, _ source: String, _ slots: [Any], _ change: @escaping (UIPageControl) -> Void) -> Spec {
  Spec(kind: "page-indicator", variant: nil, example: example, source: "UIPageControl.\(source)", slots: ["content": slots], numbers: ["count": 3, "index": 1], background: "#000000",
       make: { pageDots(change) })
}
private let dot = inner("page-dot")
/// A picture for the shown page alone takes the room of the usual one.
private let shown = inner("page-dot", ["content": [box(9.67, 9.67)]])

let partImageSpecs: [Spec] = [
  pagesSpec("picture-one", "setIndicatorImage(_:forPage:)", [box(12, 8), dot, dot]) { $0.setIndicatorImage(blockImage(12, 8), forPage: 0) },
  pagesSpec("picture-shown", "setIndicatorImage(_:forPage:)", [dot, box(12, 8), dot]) { $0.setIndicatorImage(blockImage(12, 8), forPage: 1) },
  pagesSpec("picture-current", "preferredCurrentPageIndicatorImage", [dot, shown, dot]) { $0.preferredCurrentPageIndicatorImage = blockImage(12, 8) },
  pagesSpec("picture-both", "preferredCurrentPageIndicatorImage, preferredIndicatorImage", [box(8, 6), box(8, 6), box(8, 6)]) {
    ($0.preferredCurrentPageIndicatorImage, $0.preferredIndicatorImage) = (blockImage(12, 8), blockImage(8, 6))
  },
  pagesSpec("picture-current-one", "setCurrentPageIndicatorImage(_:forPage:)", [dot, shown, dot]) { $0.setCurrentPageIndicatorImage(blockImage(12, 8), forPage: 1) },
  pagesSpec("picture-current-other", "setCurrentPageIndicatorImage(_:forPage:)", [dot, dot, dot]) { $0.setCurrentPageIndicatorImage(blockImage(12, 8), forPage: 2) },
  sliderSpec("track-pictures", "setMinimumTrackImage(_:for:), setMaximumTrackImage(_:for:)", slots: ["start-track": [block(greenColor, height: 20)], "end-track": [block(orangeColor, height: 20)]]) {
    $0.setMinimumTrackImage(green, for: .normal)
    $0.setMaximumTrackImage(orange, for: .normal)
  },
  sliderSpec("start-picture", "setMinimumTrackImage(_:for:)", slots: ["start-track": [block(greenColor, height: 4)]]) { $0.setMinimumTrackImage(plate(0, 0.6, 0.4, CGSize(width: 20, height: 6)), for: .normal) },
  sliderSpec("end-picture", "setMaximumTrackImage(_:for:)", slots: ["end-track": [block(orangeColor, height: 4)]]) { $0.setMaximumTrackImage(plate(1, 0.6, 0, CGSize(width: 20, height: 6)), for: .normal) },
  sliderSpec("thumb-picture", "setThumbImage(_:for:)", slots: ["thumb": [block(plumColor, width: 20, height: 28)]]) { $0.setThumbImage(plum(20, 28), for: .normal) },
  sliderSpec("all-pictures", "setThumbImage(_:for:), setMinimumTrackImage(_:for:), setMaximumTrackImage(_:for:)", slots: ["thumb": [block(plumColor, width: 20, height: 28)], "start-track": [block(greenColor, height: 6)], "end-track": [block(orangeColor, height: 6)]]) {
    $0.setThumbImage(plum(20, 28), for: .normal)
    $0.setMinimumTrackImage(plate(0, 0.6, 0.4, CGSize(width: 20, height: 6)), for: .normal)
    $0.setMaximumTrackImage(plate(1, 0.6, 0, CGSize(width: 20, height: 6)), for: .normal)
  },
  sliderSpec("thumbless", "sliderStyle", numbers: ["no-thumb": 1]) { $0.sliderStyle = .thumbless },
  barSpec("track-picture", "trackImage", slots: ["track": [block(orangeColor)]]) { $0.trackImage = orange },
  barSpec("progress-picture", "progressImage", slots: ["progress": [block(greenColor)]]) { $0.progressImage = green },
  barSpec("both-pictures", "trackImage, progressImage", slots: ["track": [block(orangeColor)], "progress": [block(greenColor)]]) { ($0.trackImage, $0.progressImage) = (orange, green) },
  barSpec("bar", "Style.bar") { $0.progressViewStyle = .bar },
  stepperSpec("marks", "setIncrementImage(_:for:), setDecrementImage(_:for:)") {
    $0.setIncrementImage(plum(16, 12), for: .normal)
    $0.setDecrementImage(plate(0, 0.6, 0.4, CGSize(width: 10, height: 14)), for: .normal)
  },
  stepperSpec("marks-template", "setIncrementImage(_:for:), setDecrementImage(_:for:)") {
    $0.setIncrementImage(blockImage(16, 12), for: .normal)
    $0.setDecrementImage(blockImage(10, 14), for: .normal)
  },
  stepperSpec("background", "setBackgroundImage(_:for:)") { $0.setBackgroundImage(pale, for: .normal) },
  stepperSpec("divider", "setDividerImage(_:forLeftSegmentState:rightSegmentState:)") { $0.setDividerImage(plum(6, 32), forLeftSegmentState: .normal, rightSegmentState: .normal) },
  stepperSpec("background-divider", "setBackgroundImage(_:for:), setDividerImage(_:forLeftSegmentState:rightSegmentState:)") {
    $0.setBackgroundImage(pale, for: .normal)
    $0.setDividerImage(plum(6, 32), forLeftSegmentState: .normal, rightSegmentState: .normal)
  },
  segmentSpec("background", "setBackgroundImage(_:for:barMetrics:)", slots: ["segment-background": [block(paleColor, height: 20)]]) { $0.setBackgroundImage(pale, for: .normal, barMetrics: .default) },
  segmentSpec("backgrounds", "setBackgroundImage(_:for:barMetrics:)", slots: ["segment-background": [block(paleColor, height: 20)], "segment-background-selected": [block(orangeColor, height: 20)]]) {
    $0.setBackgroundImage(pale, for: .normal, barMetrics: .default)
    $0.setBackgroundImage(orange, for: .selected, barMetrics: .default)
  },
  segmentSpec("divider", "setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)", numbers: ["divider": 6]) {
    $0.setDividerImage(plum(6, 32), forLeftSegmentState: .normal, rightSegmentState: .normal, barMetrics: .default)
  },
  segmentSpec("backgrounds-divider", "setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)", numbers: ["divider": 6], slots: ["segment-background": [block(paleColor, height: 20)], "segment-background-selected": [block(orangeColor, height: 20)]]) {
    $0.setBackgroundImage(pale, for: .normal, barMetrics: .default)
    $0.setBackgroundImage(orange, for: .selected, barMetrics: .default)
    $0.setDividerImage(plum(6, 32), forLeftSegmentState: .normal, rightSegmentState: .normal, barMetrics: .default)
  },
  segmentSpec("by-content", "apportionsSegmentWidthsByContent", titles: ["A", "Longer title", "Two"], numbers: ["by-content": 1]) { $0.apportionsSegmentWidthsByContent = true },
  segmentSpec("by-content-wide", "apportionsSegmentWidthsByContent", titles: ["A", "Longer title", "Two"], width: 320, numbers: ["by-content": 1]) { $0.apportionsSegmentWidthsByContent = true },
  segmentSpec("by-content-pair", "apportionsSegmentWidthsByContent", titles: ["A", "Longer title"], numbers: ["by-content": 1]) { $0.apportionsSegmentWidthsByContent = true },
  segmentSpec("by-content-same", "apportionsSegmentWidthsByContent", titles: ["Two", "Two", "Two"], numbers: ["by-content": 1]) { $0.apportionsSegmentWidthsByContent = true },
  segmentSpec("by-content-pair-wide", "apportionsSegmentWidthsByContent", titles: ["A", "Longer title"], width: 320, numbers: ["by-content": 1]) { $0.apportionsSegmentWidthsByContent = true },
  segmentSpec("equal-wide", "init(items:)", titles: ["A", "Longer title", "Two"], width: 320) { _ in },
  fieldSpec("background", "background", slots: ["background": [block(paleColor)]]) { $0.background = pale },
  fieldSpec("background-rounded", "background, borderStyle", bordered: true, slots: ["background": [block(paleColor)]]) { ($0.background, $0.borderStyle) = (pale, .roundedRect) },
  fieldSpec("backgrounds", "background, disabledBackground", slots: ["background": [block(paleColor)], "background-disabled": [block(orangeColor)]]) { ($0.background, $0.disabledBackground) = (pale, orange) },
  fieldSpec("disabled-background", "disabledBackground", slots: ["background-disabled": [block(orangeColor)]]) { $0.disabledBackground = orange },
  fieldSpec("clear", "clearButtonMode", bordered: true, numbers: ["clear-button": 1], moves: clearFades) { ($0.borderStyle, $0.clearButtonMode) = (.roundedRect, .always) },
  fieldSpec("clear-borderless", "clearButtonMode", numbers: ["clear-button": 1], moves: clearFades) { $0.clearButtonMode = .always },
  growing("rounded-lines", long, style: .roundedBorder), growing("rounded-line", "One", style: .roundedBorder),
  growing("lines", long, style: .plain), growing("line", "One", style: .plain), growing("limited", long, style: .plain, lines: 1...2),
  growing("reserved", "One", style: .plain, lines: 3...5),
  Spec(kind: "switch", variant: nil, example: "pictures", source: "UISwitch.onImage, offImage", states: [[], ["checked"]],
       make: {
         let control = UISwitch()
         (control.onImage, control.offImage) = (green, orange)
         return control
       }),
]
