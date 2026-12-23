// The shadows of a control, as its layers hold them. A shadow fades over many points, so its
// numbers cannot be read back from a picture.
import AppKit

/// Every layer under `view` that casts a shadow, with its rect in points from the frame's top
/// left. `blur` is the radius Core Animation blurs by, and `y` runs down.
func shadows(_ view: NSView) -> [Facts] {
  guard let root = view.layer else { return [] }
  var found: [Facts] = []
  func visit(_ layer: CALayer) {
    guard !layer.isHidden, layer.opacity > 0 else { return }
    if layer.shadowOpacity > 0, let color = layer.shadowColor?.converted(to: CGColorSpace(name: CGColorSpace.sRGB)!, intent: .defaultIntent, options: nil), let parts = color.components {
      let area = layer.convert(layer.bounds, to: root)
      let top = root.contentsAreFlipped() ? area.minY : root.bounds.height - area.maxY
      let isDown = layer.contentsAreFlipped()
      found.append([
        "frame": rect(NSRect(x: area.minX, y: top, width: area.width, height: area.height)),
        "corner": number(layer.cornerRadius), "blur": number(layer.shadowRadius),
        "x": number(layer.shadowOffset.width), "y": number(isDown ? layer.shadowOffset.height : -layer.shadowOffset.height),
        "color": hex(parts.prefix(3).map { Int((min(max($0, 0), 1) * 255).rounded()) } + [255]),
        "alpha": number(color.alpha * CGFloat(layer.shadowOpacity)),
      ])
    }
    layer.sublayers?.forEach(visit)
  }
  visit(root)
  return found
}
