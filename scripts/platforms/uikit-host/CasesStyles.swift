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
  probes["words.label"] = .markOnFill(view.bounds.insetBy(dx: view.bounds.height > 21 ? 11 : 0, dy: view.bounds.height > 21 ? 5 : 0), least: 6)
  return probes
}

private let styledButtons: [Spec] = buttonStyles.flatMap { style -> [Spec] in
  controlSizes.flatMap { name, size in
    [false, true].map { isOff in
      Spec(kind: "button", variant: style.name, example: name == "medium" ? nil : name, source: "SwiftUI.\(style.source)", size: name,
           states: [isOff ? ["disabled"] : []], ownProbes: styleProbes, slots: ["label": ["Button"]],
           make: { hosted(style.view(title()).controlSize(size).disabled(isOff)) })
    }
  }
}

/// A button that destroys something.
private let destructiveButtons: [Spec] = buttonStyles.flatMap { style in
  [false, true].map { isOff in
    Spec(kind: "button", variant: style.name, example: "destructive", source: "SwiftUI.ButtonRole.destructive", size: "medium", states: [isOff ? ["disabled"] : []],
         ownProbes: styleProbes, slots: ["label": ["Button"]], numbers: ["destructive": 1], make: { hosted(style.view(title(.destructive)).disabled(isOff)) })
  }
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
    Spec(kind: "gauge", variant: style.name, source: "SwiftUI.\(style.source)", ownProbes: styledGaugeProbes(style.name, isNameOnly: false),
         slots: ["label": ["Label"], "value-label": ["40"], "minimum-label": ["0"], "maximum-label": ["9"]], numbers: numbers,
         make: { hosted(style.view(AnyView(full)).frame(width: width)) }),
    Spec(kind: "gauge", variant: style.name, example: "bare", source: "SwiftUI.\(style.source)", ownProbes: styledGaugeProbes(style.name, isNameOnly: true), slots: ["label": ["Label"]], numbers: numbers,
         make: { hosted(style.view(AnyView(Gauge(value: 0.4) { Text("Label") })).frame(width: width)) }),
  ]
}

// --- Menus and groups ---

private let menu = AnyView(Menu("Button") { Button("One") {} })
private let styledMenus: [(variant: String, example: String, source: String, view: AnyView)] = [
  ("borderless", "menu", "Menu", menu),
  ("bordered-accent", "menu", "MenuStyle.button", AnyView(menu.menuStyle(.button).buttonStyle(.bordered))),
  ("bordered-accent", "menu-styled", "View.buttonStyle(_:)", AnyView(menu.buttonStyle(.bordered))),
]
/// A menu is a button with rows that show when it is touched.
private let menus: [Spec] = styledMenus.flatMap { one in
  [false, true].map { isOff in
    Spec(kind: "button", variant: one.variant, example: one.example, source: "SwiftUI.\(one.source)", size: "medium", states: [isOff ? ["disabled"] : []], ownProbes: styleProbes,
         slots: ["label": ["Button"], "menu": [inner("button", variant: "borderless", ["label": ["One"]])]], make: { hosted(one.view.disabled(isOff)) })
  }
}

/// The buttons of a control group: segments of which none is chosen, or buttons that stand apart.
private let groups: [Spec] = [
  Spec(kind: "segmented-control", variant: nil, example: "control-group", source: "SwiftUI.ControlGroupStyle.automatic", frame: CGSize(width: 240, height: 0),
       slots: ["content": [inner("segment", ["label": ["One"]]), inner("segment", ["label": ["Two"]])]],
       make: { hosted(ControlGroup { Button("One") {}; Button("Two") {} }.frame(width: 240)) }),
  Spec(kind: "button-group", variant: "apart", source: "SwiftUI.ControlGroupStyle.navigation", ownProbes: pairWordProbes,
       slots: ["content": [inner("button", variant: "borderless", ["label": ["One"]]), inner("button", variant: "borderless", ["label": ["Two"]])]],
       make: { hosted(ControlGroup { Button("One") {}; Button("Two") {} }.controlGroupStyle(.navigation).fixedSize()) }),
  Spec(kind: "segmented-control", variant: nil, example: "control-group-icons", source: "SwiftUI.ControlGroupStyle.automatic", frame: CGSize(width: 240, height: 0),
       make: { hosted(ControlGroup { Button("One", systemImage: "square.fill") {}; Button("Two", systemImage: "circle.fill") {} }.frame(width: 240)) }),
  // Two blocks as the labels, for the space between them.
  Spec(kind: "button-group", variant: "apart", example: "blocks", source: "SwiftUI.ControlGroupStyle.navigation",
       make: { hosted(ControlGroup { Button {} label: { block(30, 20) }; Button {} label: { block(30, 20) } }.controlGroupStyle(.navigation).fixedSize()) }),
]

private let menuGroup = ControlGroup { Button("One") {}; Button("Two") {} } label: { Text("Button") }
/// A group that shows as a menu stands under its own label.
private let groupMenus: [Spec] = [
  ("menu", AnyView(menuGroup.controlGroupStyle(.menu))), ("compactMenu", AnyView(menuGroup.controlGroupStyle(.compactMenu))), ("palette", AnyView(menuGroup.controlGroupStyle(.palette))),
].map { name, view in
  Spec(kind: "button", variant: "borderless", example: "group-\(name)", source: "SwiftUI.ControlGroupStyle.\(name)", size: "medium", ownProbes: styleProbes, slots: ["label": ["Button"]], make: { hosted(view) })
}

// --- Pages ---

/// Pages that are swiped, black so that their white dots show. The dots are the pictures of the tabs, if these have any.
private func pages(_ pictures: Bool, _ style: (AnyView) -> AnyView = { $0 }) -> UIView {
  let tabs = TabView {
    ForEach(0..<3, id: \.self) { at in
      Color.black.tabItem { if pictures { Label { Text("Page") } icon: { Image(uiImage: blockImage(12, 8)) } } else { Text("Page") } }
    }
  }
  return hosted(style(AnyView(tabs.tabViewStyle(.page))), size: CGSize(width: 320, height: 200))
}

/// Where the dots stand: along the row through the middle of the control that UIKit makes for them.
private func pageProbes(_ view: UIView) -> [String: Probe] {
  guard let dots = firstView(UIPageControl.self, in: view) else { return [:] }
  let frame = dots.convert(dots.bounds, to: view)
  return ["dots": .fill(frame, background: CGPoint(x: 160, y: 20)), "row": .segments(frame.midY), "capsule": .extent(CGPoint(x: frame.minX + 14, y: frame.midY))]
}

private let pageSpecs: [Spec] = [
  ("dots", "TabViewStyle.page", [:], [:], pages(false)),
  ("prominent", "IndexViewStyle.page(backgroundDisplayMode:)", ["variant": "prominent"], [:], pages(false) { AnyView($0.indexViewStyle(.page(backgroundDisplayMode: .always))) }),
  ("pictures", "TabViewStyle.page", [:], ["content": [box(12, 8), box(12, 8), box(12, 8)]], pages(true)),
].map { (example: String, source: String, facts: Facts, slots: [String: [Any]], view: UIView) in
  let dots = inner("page-indicator", slots).merging(facts.merging(["numbers": ["count": 3, "index": 0]]) { $1 }) { $1 }
  return Spec(kind: "page", variant: nil, example: example, source: "SwiftUI.\(source)", ownProbes: pageProbes, slots: ["page-indicator": [dots]], background: "#000000", make: { view })
}

// --- Titles ---

/// The bar of a page whose large title stands in the row of the buttons. A bar alone does not draw it: it takes a
/// page, and on a Mac that begins 10 points above its bar and shows no buttons in it.
private let inlineTitle = Spec(
  kind: "navigation-bar", variant: "inline-large", source: "SwiftUI.ToolbarTitleDisplayMode.inlineLarge", slots: ["title": ["Title"]],
  make: {
    let page = Color.clear.navigationTitle("Title").toolbarTitleDisplayMode(.inlineLarge)
    let stack = hosted(NavigationStack { page }, size: CGSize(width: 390, height: 64))
    stack.frame.origin.y = -10
    let bar = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: 54))
    bar.clipsToBounds = true
    bar.addSubview(stack)
    return bar
  })

// --- Columns ---

/// A split view whose sidebar is not shown: the button that brings it back stands over the page.
private let hiddenSidebar = Spec(
  kind: "split-view", variant: nil, example: "hidden-sidebar", source: "SwiftUI.NavigationSplitViewStyle.prominentDetail",
  ownProbes: { _ in ["button": .fill(CGRect(x: 0, y: 0, width: 80, height: 70), background: CGPoint(x: 300, y: 150)), "mark": .markOnFill(CGRect(x: 16, y: 16, width: 32, height: 32)), "face": .color(CGPoint(x: 14, y: 32))] },
  slots: ["content": []], numbers: ["hiddenSidebar": 1],
  make: { hosted(NavigationSplitView { Color.clear } detail: { Color.clear }.navigationSplitViewStyle(.prominentDetail), size: CGSize(width: 1024, height: 300)) })

let styleSpecs = menus + [inlineTitle, hiddenSidebar] + pageSpecs + groups + groupMenus + styledButtons + destructiveButtons + shapedButtons + toggles + styledGauges
