// The accessory gauges of SwiftUI, which a widget shows and a window draws alike: with every label
// that an app can give one, and with only its name.
import AppKit
import SwiftUI

private let styles: [(name: String, source: String, view: (AnyView) -> AnyView)] = [
  ("accessory-linear", "accessoryLinear", { AnyView($0.gaugeStyle(.accessoryLinear)) }),
  ("accessory-linear-capacity", "accessoryLinearCapacity", { AnyView($0.gaugeStyle(.accessoryLinearCapacity)) }),
  ("accessory-circular", "accessoryCircular", { AnyView($0.gaugeStyle(.accessoryCircular)) }),
  ("accessory-circular-capacity", "accessoryCircularCapacity", { AnyView($0.gaugeStyle(.accessoryCircularCapacity)) }),
]

/// A ring: the ink across its middle, and the texts in it and under it.
private func ringProbes(_ size: NSSize) -> [String: Probe] {
  let (inside, below) = (NSRect(x: 9.5, y: 17, width: 39, height: 24), size.height - 16)
  return [
    "across": .segments(size.height / 2), "ring": .fill(NSRect(origin: .zero, size: size), background: (-4, -4)),
    "rest": .color(2.75, size.height / 2), "filled": .color(size.width - 2.75, size.height / 2),
    "words.value": .text(inside, "40"), "words.inside": .text(inside, "Label"), "words.label": .text(NSRect(x: 14, y: below, width: 30, height: 14), "Label"),
    "words.minimum": .text(NSRect(x: 14, y: below, width: 14, height: 12), "0"), "words.maximum": .text(NSRect(x: 30, y: below, width: 16, height: 12), "9"),
  ]
}

/// A bar: the ink along its middle, the colors of what is filled and what is left, and the texts
/// beside, over and under it.
private func barProbes(_ size: NSSize) -> [String: Probe] {
  let bar = size.height / 2
  let side = NSRect(x: 0, y: max(bar - 10, -6), width: 14, height: 20)
  return [
    "bar": .segments(bar), "filled": .extent(60, bar), "track": .extent(size.width - 40, bar),
    "words.minimum": .text(side, "0"), "words.maximum": .text(side.offsetBy(dx: size.width - 14, dy: 0), "9"),
    "words.label": .text(NSRect(x: side.maxX, y: 0, width: 70, height: 17), "Label"), "words.start": .text(NSRect(x: 0, y: 0, width: 70, height: 17), "Label"),
    "words.value": .text(NSRect(x: side.maxX, y: size.height - 15, width: 40, height: 15), "40"),
  ]
}

/// The probes of a gauge without those of the texts it is not given.
private func probes(_ given: Facts) -> (NSView) -> [String: Probe] {
  let missing = ["value", "minimum", "maximum"].filter { given["\($0)-label"] == nil }.map { "words.\($0)" }
  return { view in
    let size = view.bounds.size
    return (size.width == size.height ? ringProbes(size) : barProbes(size)).filter { !missing.contains($0.key) }
  }
}

/// Texts that are longer than the place in a ring, which SwiftUI draws in smaller letters.
private let longer: [Spec] = [("100", "AQI"), ("1,234", "Speed"), ("12,345.6", "Temperature")].flatMap { value, label -> [Spec] in
  let shown = AnyView(Gauge(value: 0.4) { Text(label) } currentValueLabel: { Text(value) })
  let named = AnyView(Gauge(value: 0.4) { Text(label) })
  return styles.filter { $0.name.contains("circular") }.flatMap { style -> [Spec] in
    [(value, shown, ["label": [label], "value-label": [value]] as Facts), (label, named, ["label": [label]])].map { name, view, given in
      Spec(
        kind: "gauge", variant: style.name, source: "SwiftUI.GaugeStyle.\(style.source)", part: "text-\(name.replacingOccurrences(of: ",", with: ""))",
        given: given, counts: ["value": 0.4, "minimum": 0, "maximum": 1], make: { hosted(style.view(view), .nothing) })
    }
  }
}

let accessorySpecs: [Spec] = longer + styles.flatMap { style -> [Spec] in
  let width: CGFloat? = style.name.contains("linear") ? 200 : nil
  let full = AnyView(Gauge(value: 0.4) { Text("Label") } currentValueLabel: { Text("40") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") })
  let bare = AnyView(Gauge(value: 0.4) { Text("Label") })
  let all: Facts = ["label": ["Label"], "value-label": ["40"], "minimum-label": ["0"], "maximum-label": ["9"]]
  let cases: [(part: String?, view: AnyView, given: Facts, said: Said)] = [(nil, full, all, .nothing), ("bare", bare, ["label": ["Label"]], .nothing), ("tint", full, all, .tint), ("accent", full, all, .accentColor)]
  return cases.map { part, view, given, said in
    var spec = Spec(
      kind: "gauge", variant: style.name, source: "SwiftUI.GaugeStyle.\(style.source)", part: part, probes: probes(given), given: given, counts: ["value": 0.4, "minimum": 0, "maximum": 1],
      make: { hosted(AnyView(style.view(view).frame(width: width)), said) })
    if said != .nothing { spec.said = [said == .tint ? "tint" : "accentColor": tint] }
    return spec
  }
}
