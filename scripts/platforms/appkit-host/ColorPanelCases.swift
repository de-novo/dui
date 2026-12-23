// The color panel with its wheel, made with its public initializer and never ordered in. The
// colors that the user keeps in the panel are not read: a look draws those places empty.
import AppKit

private struct PanelCase {
  var name: String?
  var pickers: NSColorPanel.Options = .wheelModeMask
  var color: (CGFloat, CGFloat, CGFloat, CGFloat) = (0.8, 0.2, 0.4, 1)
  var isOpaque = false
  var accessory: NSSize?
}

private func staged(_ one: PanelCase, _ scene: Scene) -> Staged {
  NSColorPanel.setPickerMask(one.pickers)
  let panel = NSColorPanel()
  panel.appearance = scene.appearance
  panel.mode = .wheel
  panel.showsAlpha = !one.isOpaque
  let (red, green, blue, alpha) = one.color
  // The panel does its sums in the color space of the display: the place of a color on the wheel
  // and what the wheel shows there.
  panel.color = NSColor(colorSpace: display, components: [red, green, blue, alpha], count: 4)
  if let size = one.accessory { panel.accessoryView = blockView(size.width, size.height) }
  keptPanels.append(panel)
  let frame = stagedPanel(panel, scene).frame
  settle(panel, frame)
  panel.displayIfNeeded()
  // The backdrop of the whole window lets nothing of it through offscreen, so what stands on it
  // is drawn alone.
  let bar = stagedBar(panel)
  return Staged(window: panel, frame: frame, layers: [panel.contentView!] + bar.layers, ofDisplay: colorViews(panel.contentView!))
}
/// The wheel, the slider of the brightness below it, and the well.
private func colorViews(_ content: NSView) -> [NSView] {
  var (wheel, sliders, wells): (NSView?, [NSView], [NSView]) = (nil, [], [])
  func visit(_ view: NSView) {
    if view.isHidden { return }
    if view is NSColorWell { return wells.append(view) }
    if view is NSSlider { return sliders.append(view) }
    if view.subviews.isEmpty, !(view is NSControl), view.frame.width == view.frame.height, view.frame.width > 100 { wheel = view }
    view.subviews.forEach(visit)
  }
  visit(content)
  return [wheel].compactMap { $0 } + sliders.prefix(1) + wells
}
private var keptPanels: [NSColorPanel] = []

private func hexColor(_ one: PanelCase) -> String {
  let (red, green, blue, alpha) = one.color
  let bytes = [red, green, blue, alpha].map { String(format: "%02x", Int(($0 * 255).rounded())) }
  return "#" + bytes.prefix(alpha < 1 ? 4 : 3).joined()
}

private func probes(_ view: NSView) -> [String: Probe] {
  // The rim and the face of each window button, 17 points apart.
  let buttons = ["close", "minimize", "zoom"].enumerated().flatMap { at, name in
    [(name, Probe.color(13 + 17 * CGFloat(at), 13)), (name + "Rim", Probe.color(8.25 + 17 * CGFloat(at), 13))]
  }
  return Dictionary(uniqueKeysWithValues: buttons).merging([
    "title": .mark(NSRect(x: 100, y: 4, width: 50, height: 17), background: nil),
    "knob": .color(25, view.frame.height - 142), "line": .color(16, view.frame.height - 77.75),
  ]) { $1 }
}

private func panelSpec(_ one: PanelCase) -> Spec {
  var slots: Facts = [:]
  slots["accessory"] = one.accessory.map { [block($0.width, $0.height)] }
  let numbers = ["opaque": one.isOpaque ? 1 : nil, "single": one.pickers == .wheelModeMask ? 1 : nil].compactMapValues { $0 as Int? }
  return Spec(
    kind: "color-picker", variant: nil, source: "NSColorPanel", part: one.name, probes: probes,
    limits: one.pickers == .wheelModeMask ? [:] : ["*": "the pictures on the buttons of the pickers are Apple's own artwork"],
    given: slots, counts: numbers, accent: hexColor(one), stage: { staged(one, $0) }, make: { NSView() })
}

let colorPanelSpecs: [Spec] = [
  PanelCase(), PanelCase(name: "clear", color: (0.8, 0.2, 0.4, 0.5)), PanelCase(name: "white", color: (1, 1, 1, 1)),
  PanelCase(name: "dim", color: (0.2, 0.4, 85.0 / 255, 0.25)), PanelCase(name: "opaque", isOpaque: true),
  PanelCase(name: "accessory", accessory: NSSize(width: 120, height: 30)),
  PanelCase(name: "pickers", pickers: [.wheelModeMask, .rgbModeMask, .colorListModeMask, .customPaletteModeMask, .crayonModeMask]),
].map(panelSpec)
