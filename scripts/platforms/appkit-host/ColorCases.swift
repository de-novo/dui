// Color wells in their three styles. A well opens the color panel only when it is pressed, so
// it is never activated here.
import AppKit
import SwiftUI

private let chosen = NSColor(srgbRed: 0.8, green: 0.2, blue: 0.4, alpha: 1)
private let clear = chosen.withAlphaComponent(0.5)

private func well(_ style: NSColorWell.Style, _ color: NSColor, _ image: NSImage?) -> NSColorWell {
  let well = NSColorWell(style: style)
  well.color = color
  well.image = image
  return well
}

/// What is around the color, the color itself, its line from the outside to the inside at the
/// top, the start and the bottom, and the button of an expanded well with its wheel.
func wells(_ view: NSView) -> [String: Probe] {
  guard let well = view as? NSColorWell else { return [:] }
  let (width, height) = (view.frame.width, view.frame.height)
  let isExpanded = well.colorWellStyle == .expanded
  let (inset, middle): (CGFloat, CGFloat) = (well.colorWellStyle == .default ? 3 : 0, isExpanded ? width / 3 : width / 2)
  var probes: [String: Probe] = [
    "color": .extent(middle, height / 2), "rim": .color(1.5, height / 2),
    "top": .color(middle, inset + 0.25), "topInner": .color(middle, inset + 0.75), "bottom": .color(middle, height - inset - 0.25), "start": .color(inset + 0.25, height / 2),
    "corner": .corner(fill: (middle, height / 2), column: middle),
  ]
  if isExpanded {
    let button = NSRect(x: width - height, y: 0, width: height, height: height)
    probes["button"] = .color(width - 2, height / 2)
    // The room between the edge of the button and the wheel.
    probes["room"] = .extent(button.minX + 1.5, height / 2)
    // Its hues, clockwise from the top, where only the largest one shows them whole.
    for step in 0..<24 {
      let turn = CGFloat(step) / 12 * .pi
      probes["hue\(step)"] = .color(button.midX + height / 3.6 * sin(turn), button.midY - height / 3.6 * cos(turn))
    }
  }
  return probes
}

private func wellSpec(_ variant: String?, _ style: NSColorWell.Style, part: String? = nil, color: NSColor = chosen, image: NSImage? = nil, sizes: [NSControl.ControlSize] = allSizes) -> Spec {
  let hexColor = color.alphaComponent < 1 ? "#cc336680" : "#cc3366"
  return Spec(
    kind: "color-button", variant: variant, source: "NSColorWell", sizes: sizes, states: part == nil ? [[], ["disabled"]] : [[]], part: part,
    accent: hexColor, make: { well(style, color, image) })
}

/// The picker of SwiftUI, which sets its label before a plain well.
private let labelled = Spec(
  kind: "color-button", variant: nil, source: "SwiftUI.ColorPicker", states: [[], ["disabled"]], part: "label",
  given: ["label": ["Tint"]], accent: "#cc3366",
  words: { view in [NSRect(x: 0, y: 0, width: view.frame.width - 48, height: view.frame.height)] },
  make: { NSHostingView(rootView: AnyView(ColorPicker("Tint", selection: .constant(Color(nsColor: chosen))).fixedSize())) })

let colorSpecs: [Spec] = [
  labelled,
  wellSpec(nil, .default), wellSpec("minimal", .minimal), wellSpec("expanded", .expanded),
  wellSpec("expanded", .expanded, part: "image", image: blockImage(14), sizes: [.regular]),
  wellSpec(nil, .default, part: "clear", color: clear, sizes: [.regular]),
  wellSpec("minimal", .minimal, part: "clear", color: clear, sizes: [.regular, .extraLarge]),
  wellSpec("expanded", .expanded, part: "clear", color: clear, sizes: [.regular, .extraLarge]),
]
