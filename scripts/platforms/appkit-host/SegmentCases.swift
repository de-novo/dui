// The segmented controls the host draws: texts and pictures, and which segments are chosen.
import AppKit

private struct SegmentCase {
  var name: String? = nil
  var labels = ["One", "Two", "Three"]
  /// The side of the picture on the segments that have one.
  var picture: CGFloat = 14
  var pictures: Set<Int> = []
  var chosen: Set<Int> = [0]
  var disabled: Set<Int> = []
  var isEqual = false
  var isCapsule = false
  var width: CGFloat? = nil
  var sizes: [NSControl.ControlSize] = [.regular]
  var states: [[String]] = [[]]
}

private func segmented(_ one: SegmentCase) -> NSSegmentedControl {
  let control = NSSegmentedControl(
    labels: one.labels, trackingMode: one.chosen.count > 1 ? .selectAny : .selectOne, target: nil, action: nil)
  if one.isEqual { control.segmentDistribution = .fillEqually }
  if one.isCapsule { control.borderShape = .capsule }
  for at in one.pictures { control.setImage(blockImage(one.picture), forSegment: at) }
  for at in one.chosen { control.setSelected(true, forSegment: at) }
  for at in one.disabled { control.setEnabled(false, forSegment: at) }
  return control
}

private func given(_ one: SegmentCase) -> Facts {
  ["content": one.labels.enumerated().map { at, label in
    var slots: Facts = [:]
    if !label.isEmpty { slots["label"] = [label] }
    if one.pictures.contains(at) { slots["icon"] = [block(one.picture, one.picture)] }
    let states = (one.chosen.contains(at) ? ["selected"] : []) + (one.disabled.contains(at) ? ["disabled"] : [])
    return ["kind": "segment", "state": states, "slots": slots] as Facts
  }]
}

/// Where the line before "Three" stands in each size.
private let lines: [NSControl.ControlSize: CGFloat] = [.mini: 66, .small: 81, .regular: 92, .large: 100, .extraLarge: 116]

/// The control as a filled shape, its track, the chosen first segment, the line before the last
/// one, the texts of both kinds, and a picture in the first segment.
func segments(_ view: NSView) -> [String: Probe] {
  let (width, height) = (view.frame.width, view.frame.height)
  let outside = (-margin / 2, -margin / 2)
  let middle = NSRect(x: 4, y: height / 2 - 6, width: width - 8, height: 12)
  let line = lines[(view as? NSSegmentedControl)?.controlSize ?? .regular] ?? 0
  return [
    "line": .extent(line, height / 2), "picture": .extent(12, height / 2),
    "shape": .fill(view.bounds, background: outside), "track": .color(width - 3, height / 2),
    "chosen": .color(3, height / 2), "chosenInk": .markOnFill(middle.divided(atDistance: height, from: .minXEdge).slice),
    "ink": .mark(middle.divided(atDistance: height * 1.2, from: .maxXEdge).slice, background: nil),
  ]
}

private let segmentCases: [SegmentCase] = [
  SegmentCase(sizes: allSizes, states: [[], ["disabled"]]),
  SegmentCase(name: "capsule", isCapsule: true, sizes: allSizes, states: [[], ["disabled"]]), SegmentCase(name: "capsule-second", chosen: [1], isCapsule: true), SegmentCase(name: "capsule-last", chosen: [2], isCapsule: true),
  SegmentCase(name: "second", chosen: [1]), SegmentCase(name: "last", chosen: [2]),
  SegmentCase(name: "none", chosen: [], sizes: allSizes), SegmentCase(name: "both", chosen: [0, 1]),
  SegmentCase(name: "wide", chosen: [1], width: 240), SegmentCase(name: "equal", labels: ["A", "Longer words"], chosen: [1], isEqual: true), SegmentCase(name: "part-disabled", disabled: [1]),
  SegmentCase(name: "pictures", labels: ["", "", ""], pictures: [0, 1, 2], sizes: allSizes),
  SegmentCase(name: "picture", pictures: [0], sizes: allSizes),
  SegmentCase(name: "empty", labels: ["", "", ""], chosen: [1]),
]

let segmentSpecs: [Spec] = segmentCases.map { one in
  Spec(
    kind: "segmented-control", variant: nil, source: "NSSegmentedControl(labels:trackingMode:target:action:)",
    sizes: one.sizes, states: one.states, part: one.name, width: one.width, given: given(one), counts: one.isEqual ? ["equal": 1] : one.isCapsule ? ["capsule": 1] : [:],
    words: { view in
      if one.labels.allSatisfy(\.isEmpty) { return [] }
      if one.isEqual { return equalWords(one.labels, size: .regular, in: view.bounds) }
      // A picture stands two points before its text.
      let pictures = Dictionary(uniqueKeysWithValues: one.pictures.map { ($0, one.picture + 2) })
      return segmentWords(one.labels, size: (view as? NSSegmentedControl)?.controlSize ?? .regular, in: view.bounds, pictures: pictures)
    },
    make: { segmented(one) })
}
