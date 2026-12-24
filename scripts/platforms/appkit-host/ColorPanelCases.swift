// The color panel with its wheel, made with its public initializer and never ordered in. The
// colors that the user keeps in the panel are not read: a look draws those places empty.
import AppKit

private struct PanelCase {
  var name: String?
  var pickers: NSColorPanel.Options = .wheelModeMask
  /// The buttons of the pickers without anything on them, to measure what they stand on.
  var isBare = false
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
  // A picker gives its button a picture. Those of the system are artwork, so each button has a
  // plain block of the same size.
  for item in panel.toolbar?.items ?? [] { item.image = item.image.map { one.isBare ? NSImage(size: $0.size) : blockImage($0.size.width) } }
  let frame = stagedPanel(panel, scene).frame
  settle(panel, frame)
  panel.displayIfNeeded()
  // The backdrop of the whole window lets nothing of it through offscreen, so what stands on it
  // is drawn alone.
  let bar = stagedBar(panel)
  // From the view around the buttons: an item alone is upside down, and so is the light on it.
  let items = pickerItems(frame).first?.superview.map { [$0] } ?? []
  return Staged(window: panel, frame: frame, layers: [panel.contentView!] + bar.layers + items, ofDisplay: colorViews(panel.contentView!))
}

/// The items of the bar that open the pickers.
private func pickerItems(_ view: NSView) -> [NSView] {
  if let button = view as? NSButton, button.bezelStyle == .toolbar { return [button.superview ?? button] }
  return view.subviews.flatMap(pickerItems)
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

private func probes(_ view: NSView, isBare: Bool) -> [String: Probe] {
  // The rim and the face of each window button, 17 points apart.
  let buttons = ["close", "minimize", "zoom"].enumerated().flatMap { at, name in
    [(name, Probe.color(13 + 17 * CGFloat(at), 13)), (name + "Rim", Probe.color(8.25 + 17 * CGFloat(at), 13))]
  }
  // The plate under the first of the pickers, which is the chosen one.
  let first = !isBare ? nil : pickerItems(view.window?.contentView?.superview ?? view).map { $0.convert($0.bounds, to: nil).minX }.min()
  let plate = first.map { ["shape": Probe.fill(NSRect(x: $0 - 4, y: 22, width: 52, height: 34), background: ($0 - 3, 23))] } ?? [:]
  return Dictionary(uniqueKeysWithValues: buttons).merging(plate) { $1 }.merging([
    "title": .mark(NSRect(x: 100, y: 4, width: 50, height: 17), background: nil),
    "knob": .color(25, view.frame.height - 142), "line": .color(16, view.frame.height - 77.75),
  ]) { $1 }
}

private func panelSpec(_ one: PanelCase) -> Spec {
  var slots: Facts = [:]
  let modes: [NSColorPanel.Options] = [.grayModeMask, .rgbModeMask, .cmykModeMask, .hsbModeMask]
  // The four sliders are one picker.
  let sliders = modes.contains { one.pickers.contains($0) } ? 1 : 0
  let others: [NSColorPanel.Options] = [.wheelModeMask, .colorListModeMask, .customPaletteModeMask, .crayonModeMask]
  let count = sliders + others.filter { one.pickers.contains($0) }.count
  let button: Facts = one.isBare ? ["block": ["width": 24, "height": 24, "color": hex([0, 0, 0, 0])]] : block(24, 24)
  if count > 1 { slots["pickers"] = Array(repeating: button, count: count) }
  slots["accessory"] = one.accessory.map { [block($0.width, $0.height)] }
  let numbers = ["opaque": one.isOpaque ? 1 : nil, "single": one.pickers == .wheelModeMask ? 1 : nil].compactMapValues { $0 as Int? }
  return Spec(
    kind: "color-picker", variant: nil, source: "NSColorPanel", part: one.name, probes: { probes($0, isBare: one.isBare) },
    given: slots, counts: numbers, accent: hexColor(one), stage: { staged(one, $0) }, make: { NSView() })
}

let colorPanelSpecs: [Spec] = [
  PanelCase(), PanelCase(name: "clear", color: (0.8, 0.2, 0.4, 0.5)), PanelCase(name: "white", color: (1, 1, 1, 1)),
  PanelCase(name: "dim", color: (0.2, 0.4, 85.0 / 255, 0.25)), PanelCase(name: "opaque", isOpaque: true),
  PanelCase(name: "accessory", accessory: NSSize(width: 120, height: 30)),
  PanelCase(name: "bare-pickers", pickers: [.wheelModeMask, .rgbModeMask, .crayonModeMask], isBare: true),
  PanelCase(name: "two-pickers", pickers: [.wheelModeMask, .rgbModeMask]),
  PanelCase(name: "pickers", pickers: [.wheelModeMask, .rgbModeMask, .colorListModeMask, .customPaletteModeMask, .crayonModeMask]),
].map(panelSpec)
