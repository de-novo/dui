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
  if standsAlone { return wheelProbes(CGPoint(x: size.width - 14, y: size.height / 2), in: size) }
  let well = CGRect(x: size.width - 48, y: size.height / 2 - 12, width: 48, height: 24)
  return [
    "shape": .fill(well, background: around), "rim": .extent(CGPoint(x: well.midX, y: well.minY + 0.75)),
    "color": .extent(CGPoint(x: well.midX, y: well.midY)),
    "words.label": .text(CGRect(x: 0, y: 0, width: 60, height: size.height), "Label"),
  ]
}

/// The round well of an iPhone: the hues near its edge, clockwise from the top, the ring inside them
/// and the chosen color, which leaves the ring out when there is none.
private func wheelProbes(_ middle: CGPoint, in size: CGSize) -> [String: Probe] {
  let hues = (0..<24).map { at in
    let angle = Double(at) * .pi / 12
    return ("hue\(at)", Probe.color(CGPoint(x: middle.x + 12.5 * sin(angle), y: middle.y - 12.5 * cos(angle))))
  }
  return Dictionary(uniqueKeysWithValues: hues).merging([
    "ring": .extent(CGPoint(x: middle.x - 10, y: middle.y)), "color": .extent(middle),
    "words.label": .text(CGRect(x: 0, y: 0, width: 60, height: size.height), "Label"),
  ]) { $1 }
}

/// Each dot of a page control, on the color behind them: that of its capsule, if it has one.
func dotProbes(_ view: UIView) -> [String: Probe] {
  let behind = CGPoint(x: view.bounds.midX, y: 3)
  let dots = views(named: "_UIPageIndicatorView", in: view).enumerated().map { place, frame in
    ("dot.\(place)", Probe.fill(frame.insetBy(dx: -2, dy: -2), background: behind))
  }
  return Dictionary(uniqueKeysWithValues: dots + [("behind", .color(behind))])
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

/// The accessory gauges: the ink along the middle of the bar or across the ring, the colors of what
/// is filled and what is left, and the texts that the style shows in their places. A gauge that has
/// only a name shows it inside the whole ring, under the open one and over the bar that fills.
func styledGaugeProbes(_ style: String, isNameOnly: Bool) -> (UIView) -> [String: Probe] {
  { view in
    let size = view.bounds.size
    let isRing = style.contains("circular")
    let places = isRing ? ringGaugeWords(size) : barGaugeWords(size, bar: gaugeBar(size))
    let ends = isNameOnly ? [] : ["words.minimum", "words.maximum"]
    let shown =
      switch style {
      case "accessory-linear": ends
      case "accessory-linear-capacity": isNameOnly ? ["words.start"] : ends + ["words.label", "words.value"]
      case "accessory-circular": isNameOnly ? ["words.label"] : ends + ["words.value"]
      default: isNameOnly ? ["words.inside"] : ["words.value"]
      }
    let bar = gaugeBar(size)
    let marks: [String: Probe] =
      isRing
      ? [
        "across": .segments(size.height / 2), "ring": .fill(view.bounds, background: around),
        "rest": .color(CGPoint(x: 2.75, y: size.height / 2)), "filled": .color(CGPoint(x: size.width - 2.75, y: size.height / 2)),
      ]
      : ["bar": .segments(bar), "filled": .extent(CGPoint(x: 60, y: bar)), "track": .extent(CGPoint(x: size.width - 40, y: bar))]
    return marks.merging(places.filter { shown.contains($0.key) }) { $1 }
  }
}

/// The middle of the bar of a linear gauge, which has a name over it when it is higher.
private func gaugeBar(_ size: CGSize) -> CGFloat { size.height > 20 ? 26.5 : size.height / 2 }

private func ringGaugeWords(_ size: CGSize) -> [String: Probe] {
  let (inside, below) = (CGRect(x: 9.5, y: 17, width: 39, height: 24), size.height - 16)
  // The digits begin a little under the ends of the ring, which stand beside them.
  let ends = below + 5 / 3
  return [
    "words.value": .text(inside, "40"), "words.inside": .text(inside, "Label"), "words.label": .text(CGRect(x: 14, y: below, width: 30, height: 14), "Label"),
    "words.minimum": .text(CGRect(x: 9, y: ends, width: 14, height: 11), "0"), "words.maximum": .text(CGRect(x: 36, y: ends, width: 14, height: 11), "9"),
  ]
}

private func barGaugeWords(_ size: CGSize, bar: CGFloat) -> [String: Probe] {
  let side = CGRect(x: 0, y: max(bar - 14, -6), width: 14, height: 20)
  return [
    "words.minimum": .text(side, "0"), "words.maximum": .text(side.offsetBy(dx: size.width - 14, dy: 0), "9"),
    "words.label": .text(CGRect(x: side.maxX, y: 0, width: 70, height: 22), "Label"), "words.start": .text(CGRect(x: 0, y: 0, width: 70, height: 22), "Label"),
    "words.value": .text(CGRect(x: side.maxX, y: size.height - 15, width: 40, height: 15), "40"),
  ]
}
