// What to read from the pictures of controls that show a number, a color or a page, and of the
// parts an application adds to them.
import UIKit

private func rects(_ size: CGSize, _ width: CGFloat, y: CGFloat) -> CGRect {
  CGRect(x: (size.width - width) / 2, y: y, width: width, height: 22)
}

/// The filled and the empty part of the bar, and the texts around it.
func gaugeProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  let full = size.height > 50
  let middle = full ? size.height / 2 : size.height - 6
  var probes: [String: Probe] = [
    "fill": .extent(CGPoint(x: 40, y: middle)), "track": .extent(CGPoint(x: size.width - 40, y: middle)),
    "words.label": .text(rects(size, 60, y: 0), "Label"),
  ]
  guard full else { return probes }
  probes["words.minimum"] = .text(CGRect(x: 0, y: middle - 11, width: 14, height: 22), "0")
  probes["words.maximum"] = .text(CGRect(x: size.width - 14, y: middle - 11, width: 14, height: 22), "9")
  probes["words.value"] = .text(rects(size, 40, y: size.height - 21), "40")
  return probes
}

/// The rim of a color well, the color inside it, and where its corner begins.
func wellProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  let well = CGRect(x: size.width - 48, y: size.height / 2 - 12, width: 48, height: 24)
  return [
    "shape": .fill(well, background: around), "rim": .extent(CGPoint(x: well.midX, y: well.minY + 0.75)),
    "color": .extent(CGPoint(x: well.midX, y: well.midY)),
    "words.label": .text(CGRect(x: 0, y: 0, width: 60, height: size.height), "Label"),
  ]
}

/// Each dot of a page control, on the color behind them.
func dotProbes(_ view: UIView) -> [String: Probe] {
  Dictionary(uniqueKeysWithValues: views(named: "_UIPageIndicatorView", in: view).enumerated().map { place, frame in
    ("dot.\(place)", .fill(frame.insetBy(dx: -2, dy: -2), background: CGPoint(x: 2, y: 2)))
  })
}

/// The frames of UIKit's own views of a class, from left to right.
private func views(named name: String, in view: UIView) -> [CGRect] {
  var found: [CGRect] = []
  func walk(_ one: UIView) {
    if String(describing: type(of: one)) == name { found.append(one.convert(one.bounds, to: view)) }
    one.subviews.forEach(walk)
  }
  walk(view)
  return found.sorted { $0.minX < $1.minX }
}

/// The box of a group, read at its edges, its title and the content.
func boxProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return [
    "fill": .color(CGPoint(x: size.width / 2, y: 4)), "corner": .faint(CGPoint(x: size.width / 2, y: 2.25)),
    "content": .extent(CGPoint(x: size.width / 2, y: size.height - 26)),
    "words.label": .text(CGRect(x: 8, y: 8, width: 80, height: 26), "Label"),
  ]
}

/// The ticks under a slider, and the pictures at its ends.
func sliderPartProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return ["words.minimum": .text(CGRect(x: 0, y: 2, width: 14, height: size.height - 4), "0"), "words.maximum": .text(CGRect(x: size.width - 14, y: 2, width: 14, height: size.height - 4), "9"), "ticks": .segments(25.25), "tick": .extent(CGPoint(x: size.width / 2 - 0.5, y: 25.25)), "icon": .color(CGPoint(x: 4, y: size.height / 2)), "bar": .segments(17)]
}

/// The color UIKit gives the pictures at the ends of a field.
func fieldIconProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = ["icon": .color(CGPoint(x: 8, y: view.bounds.midY)), "fill": .color(CGPoint(x: view.bounds.midX + 20, y: view.bounds.midY))]
  if let field = view as? UITextField { probes["words.text"] = .text(field.textRect(forBounds: field.bounds), field.text ?? "") }
  return probes
}

/// The arrows of a button that opens a list, and the color of its second line.
func buttonPartProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  let half = CGRect(x: size.width - 26, y: 6, width: 18, height: size.height / 2 - 6)
  var probes: [String: Probe] = ["up": .markOnFill(half), "down": .markOnFill(half.offsetBy(dx: 0, dy: half.height))]
  if let frame = labelFrame("Subtitle", in: view) { probes["subtitle"] = .markOnFill(frame) }
  if let picture = pictureFrames(in: view).first { probes["icon"] = .color(CGPoint(x: picture.midX, y: picture.midY)) }
  return probes
}
