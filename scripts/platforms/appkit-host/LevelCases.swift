// The level indicators the host draws: capacity bars, whose color follows the warning and
// critical values, and rows of stars.
import AppKit
import SwiftUI

private typealias Level = NSLevelIndicator

private struct LevelCase {
  var style: Level.Style = .continuousCapacity
  var name: String? = nil
  var value = 4.0
  var minimum = 0.0
  var maximum = 10.0
  var warning = 0.0
  var critical = 0.0
  /// What the control says besides, by the name of the number a look takes.
  var says: Set<String> = []
  var states: [[String]] = [[]]
  /// The sides of the picture of a filled and an empty place, in place of the stars.
  var images: (filled: CGFloat, empty: CGFloat?)? = nil
}

private func level(_ one: LevelCase) -> Level {
  let level = Level()
  level.levelIndicatorStyle = one.style
  level.minValue = one.minimum
  level.maxValue = one.maximum
  level.warningValue = one.warning
  level.criticalValue = one.critical
  level.doubleValue = one.value
  level.drawsTieredCapacityLevels = one.says.contains("tiered")
  if one.says.contains("filled-only") { level.placeholderVisibility = .whileEditing }
  if let images = one.images {
    level.ratingImage = blockImage(images.filled)
    if let empty = images.empty { level.ratingPlaceholderImage = blockImage(empty) }
  }
  return level
}

/// A bar: its fill at the start, the empty track at the end, the line around it, and the
/// area it covers, from which its corner follows.
func level(_ view: NSView) -> [String: Probe] {
  guard view is NSLevelIndicator else { return [:] }
  let middle = (view.frame.height - view.alignmentRectInsets.bottom) / 2
  let width = view.frame.width
  return [
    "filled": .color(4, middle), "rest": .color(width - 4, middle), "restEdge": .color(width - 0.25, middle),
    "shape": .fill(NSRect(x: 0, y: 0, width: width, height: middle * 2), background: (-margin / 2, -margin / 2)),
  ]
}

/// The first star, which is filled, and the last, which is not.
func stars(_ view: NSView) -> [String: Probe] {
  let side = view.frame.height
  let middle = side * 0.6
  return [
    "filled": .color(side / 2, middle), "rest": .color(view.frame.width - side / 2, middle),
    "star": .mark(NSRect(x: 0, y: 0, width: side, height: side), background: nil),
  ]
}

private let levelCases: [LevelCase] = [
  LevelCase(value: 4, warning: 7, critical: 9, states: [[], ["disabled"]]),
  LevelCase(name: "warning", value: 7, warning: 7, critical: 9), LevelCase(name: "critical", value: 9, warning: 7, critical: 9),
  LevelCase(name: "low-warning", value: 3, warning: 3, critical: 1), LevelCase(name: "low-critical", value: 1, warning: 3, critical: 1),
  LevelCase(name: "low-fine", value: 5, warning: 3, critical: 1), LevelCase(name: "same", value: 8, warning: 7, critical: 7),
  LevelCase(name: "minimum", value: 4, minimum: 1, maximum: 9), LevelCase(name: "full", value: 10), LevelCase(name: "none", value: 0),
  LevelCase(style: .discreteCapacity), LevelCase(style: .discreteCapacity, name: "warning", value: 8, warning: 7, critical: 9),
  LevelCase(style: .discreteCapacity, name: "critical", value: 10, warning: 7, critical: 9),
  LevelCase(style: .discreteCapacity, name: "minimum", value: 4, minimum: 1, maximum: 9),
  LevelCase(style: .discreteCapacity, name: "part", value: 3.7, maximum: 4.6),
  LevelCase(style: .discreteCapacity, name: "tiered", value: 8, maximum: 10, warning: 5, critical: 7, says: ["tiered"]),
  LevelCase(style: .discreteCapacity, name: "tiered-low", value: 8, maximum: 10, warning: 5, critical: 3, says: ["tiered"]),
  LevelCase(style: .rating, name: "filled-only", value: 3, maximum: 5, says: ["filled-only"]),
  LevelCase(style: .rating, name: "warning", value: 4, maximum: 5, warning: 2, critical: 5), LevelCase(style: .rating, name: "critical", value: 4, maximum: 5, warning: 2, critical: 3),
  LevelCase(style: .rating, value: 3, maximum: 5), LevelCase(style: .rating, name: "half", value: 2.5, maximum: 5),
  LevelCase(style: .rating, name: "less", value: 2.4, minimum: 1, maximum: 5),
  LevelCase(style: .rating, name: "images", value: 2, maximum: 4, images: (12, 8)),
  LevelCase(style: .rating, name: "large-images", value: 2, maximum: 3, images: (20, 12)),
  LevelCase(style: .rating, name: "image", value: 2, maximum: 4, images: (12, nil)),
]

/// SwiftUI draws its linear gauge with a level indicator, and labels around it.
private func labelled(_ name: String?, _ given: Facts, _ view: some View) -> Spec {
  Spec(
    kind: "gauge", variant: "linear", source: "SwiftUI.GaugeStyle.linearCapacity", part: name, width: 200, given: given,
    counts: ["value": 40, "minimum": 0, "maximum": 100],
    words: { view in
      // The rows above and below the bar, and the ends beside it.
      let (width, height) = (view.frame.width, view.frame.height)
      let sides = given["minimum-label"] == nil ? [] : [
        NSRect(x: 0, y: 24, width: 12, height: 16), NSRect(x: width - 18, y: 24, width: 18, height: 16),
      ]
      return [NSRect(x: 0, y: 0, width: width, height: 17), NSRect(x: 0, y: 44, width: width, height: max(0, height - 44))] + sides
    },
    make: { NSHostingView(rootView: view) })
}

private let gaugeSpecs: [Spec] = [
  labelled(nil, ["label": ["Heat"]], Gauge(value: 40, in: 0...100) { Text("Heat") }),
  labelled(
    "all", ["label": ["Heat"], "value-label": ["40"], "minimum-label": ["0"], "maximum-label": ["99"]],
    Gauge(value: 40, in: 0...100) { Text("Heat") } currentValueLabel: { Text("40") } minimumValueLabel: { Text("0") }
      maximumValueLabel: { Text("99") }),
]

let levelSpecs: [Spec] = gaugeSpecs + levelCases.map { one in
  let isRating = one.style == .rating
  var slots: Facts = [:]
  if let images = one.images {
    slots["filled-icon"] = [block(images.filled, images.filled)]
    if let empty = images.empty { slots["empty-icon"] = [block(empty, empty)] }
  }
  let style = one.style == .continuousCapacity ? "continuous" : "discrete"
  return Spec(
    kind: isRating ? "rating-bar" : "gauge", variant: isRating ? nil : style,
    source: "NSLevelIndicator.Style.\(isRating ? "rating" : "\(style)Capacity")", states: one.states, part: one.name,
    width: isRating ? nil : 160, given: slots, counts: Dictionary(uniqueKeysWithValues: one.says.map { ($0, 1) }), words: { _ in [] }, make: { level(one) })
}
