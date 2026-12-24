// The controls of SwiftUI that AppKit has in another form or not at all, and what the tint of a
// view (`tint(_:)`) and its accent color (`accentColor(_:)`) change in each. The app says both on
// the view around the control.
import AppKit
import SwiftUI

let tint = "#2e7d32"
private let green = Color(.sRGB, red: 0x2E / 255.0, green: 0x7D / 255.0, blue: 0x32 / 255.0)
private let on = Binding.constant(true)
private let off = Binding.constant(false)

/// What the app says on the view around the control.
enum Said: String { case nothing = "swiftui", tint, accentColor = "accent" }

/// A view at the top left: SwiftUI would center it in a frame of whole points.
func hosted(_ view: AnyView, _ said: Said) -> NSHostingView<AnyView> {
  let own = AnyView(view.fixedSize().frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading))
  switch said {
  case .nothing: return NSHostingView(rootView: own)
  case .tint: return NSHostingView(rootView: AnyView(own.tint(green)))
  case .accentColor: return NSHostingView(rootView: AnyView(own.accentColor(green)))
  }
}

/// Where the words of a control stand. The comparison leaves this place to the check of texts, so it
/// is no larger than they are.
enum Place { case none, middle, end, start, top, topStart, bottom }

private func wordRect(_ words: String, at place: Place, in view: NSView) -> [NSRect] {
  let points: CGFloat = view.bounds.height < 18 ? 9 : view.bounds.height < 22 && place == .middle ? 11 : 13
  let size = (words as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: points)])
  let (box, width, height) = (view.bounds, size.width.rounded(.up), size.height.rounded(.up))
  let (middleX, middleY) = ((box.width - width) / 2, (box.height - height) / 2)
  let origin: NSPoint? = switch place {
  case .none: nil
  case .middle: NSPoint(x: middleX, y: middleY)
  case .end: NSPoint(x: box.width - width, y: middleY)
  case .start: NSPoint(x: 0, y: middleY)
  case .top: NSPoint(x: middleX, y: 0)
  case .topStart: NSPoint(x: 0, y: 0)
  case .bottom: NSPoint(x: middleX, y: box.height - height)
  }
  return origin.map { [NSRect(origin: $0, size: NSSize(width: width, height: height))] } ?? []
}

struct HostedCase {
  let kind: String
  var variant: String? = nil
  let source: String
  var sizes: [NSControl.ControlSize] = []
  var states: [[String]] = [[], ["disabled"]]
  var given: Facts = [:]
  var counts: Facts = [:]
  var said: [Said] = [.nothing, .tint]
  /// Tells apart two of one kind and variant.
  var part: String? = nil
  var words = ""
  var place = Place.none
  /// Where the words stand, when no `place` says it.
  var rects: ((NSView) -> [NSRect])? = nil
  /// What to read besides the shape and the words.
  var probes: (NSView) -> [String: Probe] = { _ in [:] }
  let view: AnyView
}

/// The shape a control draws and the words on it. The frame is the control's own.
private func shapeProbes(_ view: NSView) -> [String: Probe] {
  let box = view.bounds
  return [
    "fill": .color(5, box.height / 2),
    "shape": .fill(box.insetBy(dx: -6, dy: -6), background: (-7, -7)),
    "ink": .ink(box.insetBy(dx: box.width * 0.25, dy: box.height * 0.25)),
  ]
}

func hostedSpecs(_ one: HostedCase) -> [Spec] {
  let isGlass = one.variant?.contains("glass") ?? false
  return one.said.map { said in
    var spec = Spec(
      kind: one.kind, variant: one.variant, source: one.source, sizes: one.sizes, states: one.states,
      part: [one.part, said.rawValue].compactMap { $0 }.joined(separator: "-"), probes: { shapeProbes($0).merging(isGlass ? glassEdge($0.frame.size) : one.probes($0)) { $1 } }, given: one.given, counts: one.counts,
      words: one.rects ?? { wordRect(one.words, at: one.place, in: $0) }, reads: one.rects == nil ? [one.words] : [], make: { hosted(one.view, said) })
    if said != .nothing { spec.said = [said == .tint ? "tint" : "accentColor": tint] }
    return spec
  }
}

private func button(_ variant: String, _ style: String, sizes: [NSControl.ControlSize] = [], said: [Said] = [.nothing, .tint], counts: Facts = [:], part: String? = nil, _ styled: (Button<Text>) -> some View) -> HostedCase {
  HostedCase(kind: "button", variant: variant, source: "SwiftUI.PrimitiveButtonStyle.\(style)", sizes: sizes, given: ["label": ["Save"]], counts: counts, said: said, part: part, words: "Save", place: .middle, view: AnyView(styled(Button("Save") {})))
}

private func toggle(_ kind: String, _ style: String, variant: String? = "swiftui", states: [String], said: [Said] = [.nothing, .tint], _ place: Place, _ view: some View) -> HostedCase {
  HostedCase(kind: kind, variant: variant, source: "SwiftUI.ToggleStyle.\(style)", sizes: sizesShown, states: [states, states + ["disabled"]], given: ["label": ["On"]], said: said, part: states.isEmpty ? "off" : nil, words: "On", place: place, view: AnyView(view))
}

private func gauge(_ variant: String, _ style: String, _ place: Place, _ view: some View) -> HostedCase {
  HostedCase(kind: "gauge", variant: variant, source: "SwiftUI.GaugeStyle.\(style)", states: [[]], given: ["label": ["G"]], counts: ["value": 0.5, "minimum": 0, "maximum": 1], words: "G", place: place, view: AnyView(view))
}

private let meter = Gauge(value: 0.5) { Text("G") }
let sizesShown: [NSControl.ControlSize] = [.mini, .small, .regular, .large, .extraLarge]

private let shown: [HostedCase] = [
  button("push", "bordered", sizes: sizesShown) { $0.buttonStyle(.bordered) },
  button("bordered-prominent", "borderedProminent", sizes: sizesShown, said: [.nothing, .tint, .accentColor]) { $0.buttonStyle(.borderedProminent) },
  button("borderless", "borderless", sizes: sizesShown, counts: ["close": 1]) { $0.buttonStyle(.borderless) },
  button("undecorated", "plain") { $0.buttonStyle(.plain) },
  button("link", "link") { $0.buttonStyle(.link) },
  button("accessory-bar-plain", "accessoryBar") { $0.buttonStyle(.accessoryBar) },
  button("accessory-bar-action", "accessoryBarAction") { $0.buttonStyle(.accessoryBarAction) },
  button("glass", "glass", sizes: sizesShown, counts: ["pale-text": 1]) { $0.buttonStyle(.glass) },
  button("glass", "glass(_:)", sizes: [.regular], counts: ["pale-text": 1, "clear": 1], part: "clear") { $0.buttonStyle(.glass(.clear)) },
  button("glass", "glass(_:)", sizes: [.regular], counts: ["pale-text": 1, "no-glass": 1], part: "none") { $0.buttonStyle(.glass(.identity)) },
  button("prominent-glass", "glassProminent", sizes: sizesShown) { $0.buttonStyle(.glassProminent) },
  toggle("checkbox", "checkbox", states: ["checked"], said: [.nothing, .tint, .accentColor], .end, Toggle("On", isOn: on).toggleStyle(.checkbox)),
  toggle("switch", "switch", variant: nil, states: ["checked"], .start, Toggle("On", isOn: on).toggleStyle(.switch)),
  toggle("toggle-button", "button", states: ["checked"], said: [.nothing, .tint, .accentColor], .middle, Toggle("On", isOn: on).toggleStyle(.button)),
  toggle("toggle-button", "button", states: [], .middle, Toggle("On", isOn: off).toggleStyle(.button)),
  HostedCase(kind: "slider", source: "SwiftUI.Slider", counts: ["value": 0.5, "minimum": 0, "maximum": 1], view: AnyView(Slider(value: .constant(0.5)).frame(width: 120))),
  HostedCase(kind: "progress-bar", source: "SwiftUI.ProgressViewStyle.linear", states: [[]], counts: ["value": 0.5, "minimum": 0, "maximum": 1], said: [.nothing, .tint, .accentColor], view: AnyView(ProgressView(value: 0.5).frame(width: 120))),
  HostedCase(kind: "progress-ring", source: "SwiftUI.ProgressViewStyle.circular", states: [[]], counts: ["value": 0.5, "minimum": 0, "maximum": 1], said: [.nothing, .tint, .accentColor], view: AnyView(ProgressView(value: 0.5).progressViewStyle(.circular))),
  gauge("linear", "linearCapacity", .top, meter.gaugeStyle(.linearCapacity).frame(width: 120)),
]

let swiftUISpecs: [Spec] = (shown + plainCases).flatMap(hostedSpecs)
