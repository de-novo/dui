// The styles that SwiftUI gives a control on iOS and that no class of UIKit has: its buttons, the
// button that stays on, and the gauges of the lock screen.
import SwiftUI
import UIKit

private typealias Style = (name: String, source: String, view: (AnyView) -> AnyView)

private let buttonStyles: [Style] = [
  ("borderless", "PrimitiveButtonStyle.borderless", { AnyView($0.buttonStyle(.borderless)) }),
  ("undecorated", "PrimitiveButtonStyle.plain", { AnyView($0.buttonStyle(.plain)) }),
  ("bordered-accent", "PrimitiveButtonStyle.bordered", { AnyView($0.buttonStyle(.bordered)) }),
  ("prominent", "PrimitiveButtonStyle.borderedProminent", { AnyView($0.buttonStyle(.borderedProminent)) }),
]

private let controlSizes: [(String, ControlSize)] = [("small", .small), ("medium", .regular), ("large", .large)]

private func title(_ role: ButtonRole? = nil) -> AnyView { AnyView(Button("Button", role: role) {}) }

/// The words of a control on its fill, and the fill as a shape on the window.
private func styleProbes(_ view: UIView) -> [String: Probe] {
  var probes = surfaceProbes(view, clearX: 6)
  probes["shape"] = .fill(view.bounds, background: around)
  probes["title"] = .markOnFill(view.bounds.insetBy(dx: view.bounds.height > 21 ? 11 : 0, dy: view.bounds.height > 21 ? 5 : 0), least: 6)
  return probes
}

private let styledButtons: [Spec] = buttonStyles.flatMap { style -> [Spec] in
  let sized = style.name == "undecorated" || style.name == "borderless" ? [controlSizes[1]] : controlSizes
  return sized.flatMap { name, size in
    [false, true].map { isOff in
      Spec(kind: "button", variant: style.name, example: name == "medium" ? nil : name, source: "SwiftUI.\(style.source)", size: name,
           states: [isOff ? ["disabled"] : []], ownProbes: styleProbes, slots: ["label": ["Button"]],
           make: { hosted(style.view(title()).controlSize(size).disabled(isOff)) })
    }
  }
}

/// A button that destroys something.
private let destructiveButtons: [Spec] = buttonStyles.map { style in
  Spec(kind: "button", variant: style.name, example: "destructive", source: "SwiftUI.ButtonRole.destructive", size: "medium", ownProbes: styleProbes,
       slots: ["label": ["Button"]], numbers: ["destructive": 1], make: { hosted(style.view(title(.destructive))) })
}

/// The outlines that an application can give a bordered button instead of the capsule.
private let shapedButtons: [Spec] = controlSizes.map { name, size in
  Spec(kind: "button", variant: "bordered-accent", example: "rectangle-\(name)", source: "SwiftUI.ButtonBorderShape.roundedRectangle", size: name, ownProbes: styleProbes,
       slots: ["label": ["Button"]], numbers: ["rectangle": 1], make: { hosted(title().buttonStyle(.bordered).buttonBorderShape(.roundedRectangle).controlSize(size)) })
} + [
  Spec(kind: "button", variant: "bordered-accent", example: "radius", source: "SwiftUI.ButtonBorderShape.roundedRectangle(radius:)", size: "medium", ownProbes: styleProbes,
       slots: ["label": ["Button"]], numbers: ["rectangle": 1, "radius": 4],
       make: { hosted(title().buttonStyle(.bordered).buttonBorderShape(.roundedRectangle(radius: 4))) }),
]

private let toggles: [Spec] = [[], ["checked"], ["disabled"], ["checked", "disabled"]].flatMap { states in
  controlSizes.map { name, size in
    Spec(kind: "toggle-button", variant: nil, example: name == "medium" ? nil : name, source: "SwiftUI.ToggleStyle.button", size: name, states: [states], ownProbes: styleProbes,
         slots: ["label": ["Button"]],
         make: { hosted(Toggle("Button", isOn: .constant(states.contains("checked"))).toggleStyle(.button).controlSize(size).disabled(states.contains("disabled"))) })
  }
}

private let gaugeStyles: [Style] = [
  ("accessory-linear", "GaugeStyle.accessoryLinear", { AnyView($0.gaugeStyle(.accessoryLinear)) }),
  ("accessory-linear-capacity", "GaugeStyle.accessoryLinearCapacity", { AnyView($0.gaugeStyle(.accessoryLinearCapacity)) }),
  ("accessory-circular", "GaugeStyle.accessoryCircular", { AnyView($0.gaugeStyle(.accessoryCircular)) }),
  ("accessory-circular-capacity", "GaugeStyle.accessoryCircularCapacity", { AnyView($0.gaugeStyle(.accessoryCircularCapacity)) }),
]

private let styledGauges: [Spec] = gaugeStyles.flatMap { style -> [Spec] in
  let width: CGFloat? = style.name.contains("linear") ? 200 : nil
  let full = Gauge(value: 0.4) { Text("Label") } currentValueLabel: { Text("40") } minimumValueLabel: { Text("0") } maximumValueLabel: { Text("9") }
  let numbers: Facts = ["value": 0.4, "minimum": 0, "maximum": 1]
  return [
    Spec(kind: "gauge", variant: style.name, source: "SwiftUI.\(style.source)", ownProbes: styledGaugeProbes,
         slots: ["label": ["Label"], "value-label": ["40"], "minimum-label": ["0"], "maximum-label": ["9"]], numbers: numbers,
         make: { hosted(style.view(AnyView(full)).frame(width: width)) }),
    Spec(kind: "gauge", variant: style.name, example: "bare", source: "SwiftUI.\(style.source)", ownProbes: styledGaugeProbes, slots: ["label": ["Label"]], numbers: numbers,
         make: { hosted(style.view(AnyView(Gauge(value: 0.4) { Text("Label") })).frame(width: width)) }),
  ]
}

let styleSpecs = styledButtons + destructiveButtons + shapedButtons + toggles + styledGauges
