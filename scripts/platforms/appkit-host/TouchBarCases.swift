// The items of a Touch Bar. AppKit shows the bar itself only on a Mac that has one, but each
// item gives its view, which draws in any window: buttons, a list of choices and a slider as
// they look there, the stepper, the suggestions and the scrubber as they look on the bar.
import AppKit

private struct TouchCase {
  let kind: String
  let source: String
  var variant: String? = nil
  var part: String? = nil
  var given: Facts = [:]
  var counts: Facts = [:]
  var states: [String] = []
  /// Where its texts stand, for the view.
  var words: (NSView) -> [NSRect] = { [$0.bounds.insetBy(dx: 6, dy: 2)] }
  var probes: (NSView) -> [String: Probe] = { _ in [:] }
  let item: () -> NSTouchBarItem
}

private final class Target: NSObject {
  static let shared = Target()
  @objc func act(_ sender: Any?) {}
}
private let act = #selector(Target.act(_:))
private let side: CGFloat = 16
private let name = NSTouchBarItem.Identifier("item")

private func button(_ title: String?, _ image: NSImage?, isEnabled: Bool = true) -> NSTouchBarItem {
  let item = NSButtonTouchBarItem(identifier: name)
  (item.target, item.action, item.isEnabled) = (Target.shared, act, isEnabled)
  if let title { item.title = title }
  if let image { item.image = image }
  return item
}

private func popover(_ label: String?, _ image: NSImage?) -> NSTouchBarItem {
  let item = NSPopoverTouchBarItem(identifier: name)
  if let label { item.collapsedRepresentationLabel = label }
  if let image { item.collapsedRepresentationImage = image }
  return item
}

private func picker(_ look: NSPickerTouchBarItem.ControlRepresentation, isEnabled: Bool = true) -> NSTouchBarItem {
  let item = NSPickerTouchBarItem(identifier: name, labels: ["Day", "Week"], selectionMode: .selectOne, target: Target.shared, action: act)
  (item.controlRepresentation, item.isEnabled) = (look, isEnabled)
  // A closed list with a choice shows that in place of its label.
  if look == .collapsed { item.collapsedRepresentationLabel = "View" } else { item.selectedIndex = 1 }
  return item
}

private func accessory(_ image: NSImage, _ isEnabled: Bool) -> NSSliderAccessory {
  let end = NSSliderAccessory(image: image)
  end.isEnabled = isEnabled
  return end
}
private func accessoryFacts(_ states: [String]) -> Facts {
  let end: Facts = ["kind": "touch-bar-item", "variant": "accessory", "state": states, "slots": ["icon": [block(side, side)]]]
  return ["leading": [end], "trailing": [end]]
}

private func slider(_ label: String?, _ image: NSImage?, isEnabled: Bool = true) -> NSTouchBarItem {
  let item = NSSliderTouchBarItem(identifier: name)
  (item.slider.minValue, item.slider.maxValue, item.doubleValue, item.label) = (0, 1, 0.5, label)
  if let image { (item.minimumValueAccessory, item.maximumValueAccessory) = (accessory(image, isEnabled), accessory(image, isEnabled)) }
  return item
}

private func stepper(_ value: Double) -> NSTouchBarItem {
  let item = NSStepperTouchBarItem(identifier: name, formatter: NumberFormatter())
  (item.minValue, item.maxValue, item.value) = (0, 10, 3)
  item.value = value
  return item
}

private func suggestions(_ words: [NSString], isCollapsed: Bool = false) -> NSTouchBarItem {
  let item = NSCandidateListTouchBarItem<NSString>(identifier: name)
  item.setCandidates(words, forSelectedRange: NSRange(location: 0, length: 0), in: nil)
  item.isCollapsed = isCollapsed
  return item
}

private let image = blockImage(side)
private let icon: Facts = ["icon": [block(side, side)]]
private let choices: Facts = ["content": ["Day", "Week"].map { ["kind": "segment", "state": $0 == "Week" ? ["selected"] : [], "slots": ["label": [$0]]] as Facts }]

/// The buttons at both ends of the stepper with the lines beside them, and its number.
private func stepperProbes(_ view: NSView) -> [String: Probe] {
  let mark = { (x: CGFloat) in Probe.markOnFill(NSRect(x: x, y: 4, width: 26, height: 22)) }
  return ["fill": .extent(40, 15), "corner": .corner(fill: (20, 24), column: 20), "line": .extent(36.5, 15), "endLine": .extent(115.5, 15), "arrow": mark(6), "endArrow": mark(120)]
}

private func suggestionProbes(_ view: NSView) -> [String: Probe] {
  let line = { (x: CGFloat) in Probe.runs(x: x, top: 1, bottom: 29) }
  return [
    "fill": .color(24, 5), "corner": .corner(fill: (60, 24), column: 60), "line": .extent(15.75, 15), "secondLine": .extent(140.5, 15), "arrow": .markOnFill(NSRect(x: 2, y: 4, width: 12, height: 22)), "inLine": line(15.75),
    "wordInk": .markOnFill(NSRect(x: 30, y: 4, width: 100, height: 22)),
  ]
}

/// The two marks of the button that a closed list of suggestions leaves: they are white, so only
/// a dark window shows them.
private func closedProbes(_ view: NSView) -> [String: Probe] {
  ["fill": .color(24, 4), "chevron": .markOnFill(NSRect(x: 3, y: 6, width: 9, height: 18)), "keyboard": .markOnFill(NSRect(x: 12, y: 6, width: 30, height: 18))]
}

/// The wheel of colors, clockwise from the top.
private let wheel = (middle: CGPoint(x: 19.5, y: 12.25), radius: CGFloat(5.75))
private func colorProbes(_ view: NSView) -> [String: Probe] {
  var probes: [String: Probe] = ["fill": .color(6, 12), "shape": .fill(view.bounds, background: (-margin / 2, -margin / 2)), "middle": .color(wheel.middle.x, wheel.middle.y)]
  for step in 0..<12 {
    let turn = CGFloat(step) / 6 * .pi
    probes["hue\(step)"] = .color(wheel.middle.x + wheel.radius * sin(turn), wheel.middle.y - wheel.radius * cos(turn))
  }
  return probes
}
/// The colors in the middle of the legs and the bar of the letter.
private func letterProbes(_ view: NSView) -> [String: Probe] {
  ["fill": .color(6, 12), "startLeg": .color(15.25, 13.25), "endLeg": .color(19.25, 12.25), "bar": .color(17.75, 13.75)]
}

private func colors(_ item: NSColorPickerTouchBarItem, isEnabled: Bool = true) -> NSTouchBarItem {
  item.isEnabled = isEnabled
  return item
}

private let touchCases: [TouchCase] = [
  TouchCase(kind: "button", source: "NSButtonTouchBarItem", part: "touch-title", given: ["label": ["Save"]]) { button("Save", nil) },
  TouchCase(kind: "button", source: "NSButtonTouchBarItem", part: "touch-image", given: icon, words: { _ in [] }) { button(nil, image) },
  TouchCase(kind: "button", source: "NSPopoverTouchBarItem", part: "touch-popover", given: ["label": ["More"]]) { popover("More", nil) },
  TouchCase(kind: "button", source: "NSPickerTouchBarItem", part: "touch-picker", given: ["label": ["View"]]) { picker(.collapsed) },
  TouchCase(kind: "segmented-control", source: "NSPickerTouchBarItem", part: "touch-picker", given: choices, counts: ["equal": 1], words: { equalWords(["Day", "Week"], size: .regular, in: $0.bounds) }) { picker(.expanded) },
  TouchCase(kind: "touch-bar-item", source: "NSSliderTouchBarItem", variant: "slider", given: ["label": ["Size"]], counts: ["minimum": 0, "maximum": 1, "value": 0.5], words: { [NSRect(x: 5, y: 0, width: 32, height: $0.frame.height)] }) { slider("Size", nil) },
  TouchCase(kind: "touch-bar-item", source: "NSSliderTouchBarItem", variant: "slider", part: "images", given: accessoryFacts([]), counts: ["minimum": 0, "maximum": 1, "value": 0.5], words: { _ in [] }, probes: { _ in ["picture": .color(18, 8)] }) { slider(nil, image) },
  TouchCase(kind: "touch-bar-item", source: "NSSliderTouchBarItem", variant: "slider", part: "images-off", given: accessoryFacts(["disabled"]), counts: ["minimum": 0, "maximum": 1, "value": 0.5], words: { _ in [] }, probes: { _ in ["picture": .color(18, 8)] }) { slider(nil, image, isEnabled: false) },
  TouchCase(kind: "touch-bar-item", source: "NSStepperTouchBarItem", variant: "stepper", given: ["content": ["3"]], counts: ["minimum": 0, "maximum": 10, "value": 3], words: { _ in [NSRect(x: 42, y: 2, width: 68, height: 26)] }, probes: stepperProbes) { stepper(3) },
  TouchCase(kind: "touch-bar-item", source: "NSStepperTouchBarItem", variant: "stepper", part: "first", given: ["content": ["0"]], counts: ["minimum": 0, "maximum": 10, "value": 0], words: { _ in [NSRect(x: 42, y: 2, width: 68, height: 26)] }, probes: stepperProbes) { stepper(0) },
  TouchCase(kind: "touch-bar-item", source: "NSStepperTouchBarItem", variant: "stepper", part: "last", given: ["content": ["10"]], counts: ["minimum": 0, "maximum": 10, "value": 10], words: { _ in [NSRect(x: 42, y: 2, width: 68, height: 26)] }, probes: stepperProbes) { stepper(10) },
  TouchCase(kind: "touch-bar-item", source: "NSCandidateListTouchBarItem", variant: "suggestions", given: ["content": ["one", "two", "three"]], words: { _ in (0..<3).map { NSRect(x: 18 + CGFloat($0) * 125, y: 2, width: 120, height: 26) } }, probes: suggestionProbes) { suggestions(["one", "two", "three"]) },
  TouchCase(kind: "touch-bar-item", source: "NSCandidateListTouchBarItem", variant: "suggestions", part: "one", given: ["content": ["one"]], words: { _ in [NSRect(x: 18, y: 2, width: 360, height: 26)] }) { suggestions(["one"]) },
  TouchCase(kind: "touch-bar-item", source: "NSCandidateListTouchBarItem", variant: "suggestions", part: "collapsed", counts: ["collapsed": 1], words: { _ in [] }, probes: closedProbes) { suggestions(["one"], isCollapsed: true) },
  TouchCase(kind: "touch-bar-item", source: "NSColorPickerTouchBarItem", variant: "color", words: { _ in [] }, probes: colorProbes) { colors(.colorPicker(withIdentifier: name)) },
  TouchCase(kind: "touch-bar-item", source: "NSColorPickerTouchBarItem", variant: "color", states: ["disabled"], words: { _ in [] }, probes: colorProbes) { colors(.colorPicker(withIdentifier: name), isEnabled: false) },
  TouchCase(kind: "touch-bar-item", source: "NSColorPickerTouchBarItem", variant: "color-stroke", words: { _ in [] }, probes: colorProbes) { colors(.strokeColorPicker(withIdentifier: name)) },
  TouchCase(kind: "touch-bar-item", source: "NSColorPickerTouchBarItem", variant: "color-text", words: { _ in [] }, probes: letterProbes) { colors(.textColorPicker(withIdentifier: name)) },
]

/// The view of an item in the size it asks for; one that names no height is as high as the bar.
private func view(_ item: NSTouchBarItem) -> NSView {
  guard let view = item.view else { return NSView() }
  let size = view.fittingSize
  view.frame.size = NSSize(width: size.width, height: size.height > 0 ? size.height : 30)
  return view
}

/// Items that are on the scene: a view does not keep its item.
nonisolated(unsafe) private var kept: [NSTouchBarItem] = []

let touchBarSpecs: [Spec] = touchCases.map { one in
  Spec(
    kind: one.kind, variant: one.variant, source: one.source, states: [one.states], part: one.part, probes: one.probes, given: one.given, counts: one.counts, words: one.words,
    stage: { scene in
      let item = one.item()
      kept.append(item)
      return stagedLayers(view(item), in: scene)
    }, make: { NSView() })
}
