// Options of the standard controls that change what AppKit draws: how a control is turned, which
// border it has, and what it leaves out.
import AppKit

private func made<View: NSView>(_ view: View, _ change: (View) -> Void) -> View {
  change(view)
  return view
}

private let enabled: [[String]] = [[], ["disabled"]]

private let buttonOptions: [Spec] = [
  Spec(kind: "button", variant: nil, source: "NSButton.borderShape capsule", sizes: allSizes, states: pressable, part: "capsule", counts: ["capsule": 1],
       make: { made(button("Button", .push)) { $0.borderShape = .capsule } }),
  Spec(kind: "button", variant: "tinted", source: "NSButton.tintProminence secondary", sizes: allSizes, states: pressable,
       make: { made(button("Button", .push)) { $0.tintProminence = .secondary } }),
  Spec(kind: "drop-down-list", variant: nil, source: "NSPopUpButtonCell.arrowPosition noArrow", sizes: allSizes, states: enabled, part: "no-arrow", counts: ["no-arrow": 1],
       make: {
         made(NSPopUpButton(frame: .zero, pullsDown: false)) {
           $0.addItems(withTitles: ["Option", "Other"])
           ($0.cell as? NSPopUpButtonCell)?.arrowPosition = .noArrow
         }
       }),
]

private func slider(_ change: @escaping (NSSlider) -> Void) -> () -> NSView {
  { made(NSSlider(value: 30, minValue: 0, maxValue: 100, target: nil, action: nil), change) }
}

private let sliderOptions: [Spec] = [
  Spec(kind: "slider", variant: nil, source: "NSSlider.isVertical", sizes: allSizes, states: enabled, part: "vertical", counts: ["vertical": 1],
       make: slider { $0.isVertical = true; $0.setFrameSize(NSSize(width: 24, height: 160)) }),
  Spec(kind: "slider", variant: nil, source: "NSSlider.tintProminence none", sizes: allSizes, states: enabled, part: "untinted", width: 160, counts: ["untinted": 1],
       make: slider { $0.tintProminence = .none }),
  Spec(kind: "circular-slider", variant: nil, source: "NSSlider.SliderType.circular", sizes: allSizes, states: enabled, make: slider { $0.sliderType = .circular }),
  Spec(kind: "circular-slider", variant: nil, source: "NSSlider.SliderType.circular", sizes: allSizes, states: enabled, part: "quarter",
       probes: { ["disc": .fill($0.bounds, background: (-4, -4)), "mark": .markOnFill(NSRect(x: $0.bounds.midX, y: $0.bounds.midY - 3, width: $0.bounds.midX - 1, height: 6))] },
       make: slider { $0.sliderType = .circular; $0.doubleValue = 25 }),
  Spec(kind: "circular-slider", variant: nil, source: "NSSlider.SliderType.circular", sizes: [.regular], part: "far", make: slider { $0.sliderType = .circular; $0.doubleValue = 80 }),
]

private let fieldOptions: [Spec] = [
  Spec(kind: "text-field", variant: "borderless", source: "NSTextField.isBezeled false", sizes: allSizes, states: enabled, width: 160,
       make: { made(NSTextField(string: "Text")) { $0.isBezeled = false } }),
  Spec(kind: "text-field", variant: "bordered", source: "NSTextField.isBordered", sizes: allSizes, states: enabled, width: 160, probes: { ["line": .color($0.bounds.midX, 0.25)] },
       make: { made(NSTextField(string: "Text")) { $0.isBezeled = false; $0.isBordered = true } }),
  Spec(kind: "autocomplete-field", variant: "borderless", source: "NSComboBox.isButtonBordered false", sizes: allSizes, states: enabled, width: 160, probes: popUp,
       make: { made(NSComboBox()) { $0.stringValue = "Option"; $0.isButtonBordered = false } }),
]

/// The tokens of a field: how far each reaches, down one and along the row, and its words. Without
/// a fill the words stand alone, with a comma after each but the last.
private func tokenParts(_ variant: String?) -> (NSView) -> [String: Probe] {
  { view in
    let (height, middle) = (view.bounds.height, view.bounds.height / 2)
    let area = { (x: CGFloat, width: CGFloat) in NSRect(x: x, y: 3, width: width, height: height - 6) }
    switch variant {
    case "plain": return ["words": .text(area(4, 100), "Ada,Grace")]
    case "plain-squared": return ["words": .text(area(4, 35), "Ada,"), "second": .text(area(39, 60), "Grace")]
    default:
      let x: CGFloat = variant == nil ? 13 : 8
      return ["token": .color(x, middle), "down": .runs(x: x, top: 2, bottom: height - 2), "along": .segments(middle), "corner": .corner(fill: (x, middle), column: x + 8), "words": .text(area(x, variant == nil ? 40 : 28), "Ada")]
    }
  }
}

private func tokens(_ variant: String?, _ style: NSTokenField.TokenStyle) -> Spec {
  Spec(kind: "token-field", variant: variant, source: "NSTokenField.TokenStyle.\(variant ?? "rounded")", sizes: allSizes, states: enabled, width: 160, probes: tokenParts(variant), given: ["content": ["Ada", "Grace"]],
       make: { made(NSTokenField()) { $0.tokenStyle = style; $0.objectValue = ["Ada", "Grace"] } })
}

private let otherOptions: [Spec] = [
  tokens(nil, .rounded), tokens("plain", .none), tokens("squared", .squared), tokens("plain-squared", .plainSquared),
  Spec(kind: "group-box", variant: nil, source: "NSBox.borderType noBorder", part: "borderless", counts: ["borderless": 1],
       make: { made(NSBox(frame: NSRect(x: 0, y: 0, width: 160, height: 80))) { $0.title = "Title"; $0.borderType = .noBorder } }),
]

/// Read where every control of their kind is, and where the option shows.
let optionSpecs: [Spec] = (buttonOptions + sliderOptions + fieldOptions + otherOptions).map { spec in
  var both = spec
  both.probes = { view in probes(for: spec.kind)(view).merging(spec.probes(view)) { $1 } }
  return both
}
