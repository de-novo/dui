// The ruler over a scroll view: a line with ticks and numbers in one of the four units that
// AppKit knows, markers of the app on it, and a view of the app over it.
import AppKit

private struct RulerCase {
  var name: String? = nil
  var unit = NSRulerView.UnitName.inches
  var variant: String? = nil
  var hasMarkers = false
  var hasAccessory = false
  /// What the app says of the ruler, and the same as the model's numbers.
  var says: (NSRulerView) -> Void = { _ in }
  var counts: Facts = [:]
}

private let area = NSRect(x: 0, y: 0, width: 300, height: 120)
/// Where the two markers stand on the ruler, and how far into its picture that point lies.
private let locations: [CGFloat] = [50, 162]
private let origin: CGFloat = 4
private let side: CGFloat = 8

private func scroll(_ one: RulerCase) -> NSScrollView {
  let view = NSScrollView(frame: area)
  let page = NSView(frame: NSRect(x: 0, y: 0, width: 600, height: 600))
  (view.documentView, view.drawsBackground) = (page, false)
  (view.hasHorizontalRuler, view.hasVerticalRuler, view.rulersVisible) = (true, false, true)
  guard let ruler = view.horizontalRulerView else { return view }
  // A window ends the ruler where the scroll view ends; without that it draws on beside it.
  (ruler.clientView, ruler.measurementUnits, ruler.clipsToBounds) = (page, one.unit, true)
  if one.hasMarkers {
    ruler.markers = locations.map { NSRulerMarker(rulerView: ruler, markerLocation: $0, image: blockImage(side), imageOrigin: NSPoint(x: origin, y: 0)) }
  }
  if one.hasAccessory { ruler.accessoryView = blockView(80, 20) }
  one.says(ruler)
  view.tile()
  return view
}

private func staged(_ one: RulerCase, in scene: Scene) -> Staged {
  let view = scroll(one)
  let all = stagedLayers(view, in: scene)
  return Staged(window: all.window, frame: view.horizontalRulerView ?? view, layers: all.layers)
}

/// The two lines, a long tick beside its number, and the ticks between two numbers from the
/// line down.
private func probes(_ view: NSView) -> [String: Probe] {
  let top = view.bounds.height - 17
  return [
    "line": .extent(150, top), "edge": .extent(150, view.bounds.height - 0.5), "back": .color(150, view.bounds.height - 3), "tick": .extent(0.5, top + 8),
    "ticks": .ticks(top: top + 1, bottom: view.bounds.height - 2),
    "digit": .mark(NSRect(x: 1.5, y: top + 3, width: 8, height: 12), background: (2, top + 12)),
  ]
}

private func given(_ one: RulerCase) -> Facts {
  var slots: Facts = [:]
  if one.hasMarkers {
    slots["markers"] = locations.map { ["kind": "ruler-marker", "numbers": ["location": number($0), "origin": number(origin)], "slots": ["icon": [block(side, side)]]] as Facts }
  }
  // AppKit makes the view as wide as the ruler.
  if one.hasAccessory { slots["accessory"] = [["block": ["height": 20, "color": "#008080"]]] }
  return slots
}

let rulerSpecs: [Spec] = [
  RulerCase(), RulerCase(unit: .points, variant: "points"), RulerCase(unit: .centimeters, variant: "centimeters"), RulerCase(unit: .picas, variant: "picas"),
  RulerCase(name: "markers", hasMarkers: true), RulerCase(name: "accessory", hasAccessory: true),
  RulerCase(name: "thick", says: { $0.ruleThickness = 24 }, counts: ["rule-thickness": 24]), RulerCase(name: "thin", says: { $0.ruleThickness = 12 }, counts: ["rule-thickness": 12]),
  RulerCase(name: "marker-room", hasMarkers: true, says: { $0.reservedThicknessForMarkers = 24 }, counts: ["marker-room": 24]),
  RulerCase(name: "accessory-room", hasAccessory: true, says: { $0.reservedThicknessForAccessoryView = 30 }, counts: ["accessory-room": 30]),
  RulerCase(name: "origin", hasMarkers: true, says: { $0.originOffset = 20 }, counts: ["origin-offset": 20]),
  RulerCase(name: "origin-far", says: { $0.originOffset = 160 }, counts: ["origin-offset": 160]),
  RulerCase(name: "origin-before", unit: .points, variant: "points", says: { $0.originOffset = -30 }, counts: ["origin-offset": -30]),
].map { one in
  Spec(
    kind: "ruler", variant: one.variant, source: "NSRulerView", part: one.name, probes: probes, given: given(one), counts: one.counts, stage: { staged(one, in: $0) }, make: { NSView() })
}
