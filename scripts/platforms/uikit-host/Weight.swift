// The weight a control draws a text in where its label's font does not answer it, such as the
// title of a selected segment: the system font weight whose ink, drawn alone at the same size
// and scale, covers as much as the text does in the picture.
import UIKit

private let weights: [(String, UIFont.Weight)] = [
  ("regular", .regular), ("medium", .medium), ("semibold", .semibold), ("bold", .bold),
]

/// The system font weight that sets text as wide as `font` does. The weight a text style's font
/// reports is not always the one it draws: an emphasized body answers bold and draws semibold.
func drawnWeight(of font: UIFont) -> String? {
  let width = { (font: UIFont) in
    ("Hamburgefonstiv 0123456789" as NSString).size(withAttributes: [.font: font]).width
  }
  let own = width(font)
  return weights.first {
    abs(width(.systemFont(ofSize: font.pointSize, weight: $0.1)) - own) < 0.01
  }?.0
}

/// The ink of a block of device pixels: each pixel's share of the way from the block's most
/// frequent color to its most different one, summed and given in square points.
private func coverage(_ rep: some Raster, _ xs: Range<Int>, _ ys: Range<Int>) -> Double {
  guard let background = mostFrequent(rep, xs, ys, apartFrom: nil) else { return 0 }
  let spread = { (color: [Int]) in (0..<3).map { abs(color[$0] - background[$0]) }.max() ?? 0 }
  var ink = 0
  for y in ys { for x in xs { ink = max(ink, spread(rep.pixel(x, y))) } }
  guard ink > 0 else { return 0 }
  var total = 0.0
  for y in ys { for x in xs { total += Double(spread(rep.pixel(x, y))) / Double(ink) } }
  return total / Double(rep.scale * rep.scale)
}

/// The ink of `text` drawn alone in black on white in the system font.
private func drawnAlone(_ text: String, size: CGFloat, weight: UIFont.Weight, scale: CGFloat) -> Pixels {
  let format = UIGraphicsImageRendererFormat()
  format.scale = scale
  format.opaque = true
  let attributes: [NSAttributedString.Key: Any] = [
    .font: UIFont.systemFont(ofSize: size, weight: weight), .foregroundColor: UIColor.black,
  ]
  let box = (text as NSString).size(withAttributes: attributes)
  let canvas = CGSize(width: ceil(box.width) + 2 * margin, height: ceil(box.height) + 2 * margin)
  return Pixels(UIGraphicsImageRenderer(size: canvas, format: format).image { context in
    UIColor.white.setFill()
    context.fill(CGRect(origin: .zero, size: canvas))
    (text as NSString).draw(at: CGPoint(x: margin, y: margin), withAttributes: attributes)
  })
}

private func block(_ pixels: Pixels, _ rect: CGRect) -> (Range<Int>, Range<Int>) {
  (pixels.device(rect.minX)..<min(pixels.device(rect.maxX), pixels.width),
   pixels.device(rect.minY)..<min(pixels.device(rect.maxY), pixels.height))
}

/// The weight among the system font's whose ink is closest to that of `text` inside `rect`.
func textWeight(_ pixels: Pixels, in rect: CGRect, text: String, size: CGFloat) -> Facts {
  let (xs, ys) = block(pixels, rect)
  let seen = coverage(pixels, xs, ys)
  var drawn: Facts = [:]
  var best = (name: "", distance: Double.infinity)
  for (name, weight) in weights {
    let alone = drawnAlone(text, size: size, weight: weight, scale: pixels.scale)
    let own = coverage(alone, 0..<alone.width, 0..<alone.height)
    drawn[name] = number(CGFloat(own))
    if abs(own - seen) < best.distance { best = (name, abs(own - seen)) }
  }
  return ["weight": best.name, "ink": number(CGFloat(seen)), "drawn": drawn]
}

/// The sizes of the system's text styles at the standard text size.
private let textSizes: [CGFloat] = [11, 12, 13, 15, 16, 17, 20, 22, 28, 34]

/// The marks of the candidates of a text, which every scene of a case compares with.
private var candidates: [String: [(size: CGFloat, weight: String, line: CGFloat, ink: Facts)]] = [:]

private func candidates(of text: String, scale: CGFloat) -> [(size: CGFloat, weight: String, line: CGFloat, ink: Facts)] {
  let key = "\(text)@\(scale)"
  if let known = candidates[key] { return known }
  var found: [(size: CGFloat, weight: String, line: CGFloat, ink: Facts)] = []
  for size in textSizes {
    for (name, weight) in weights {
      let alone = drawnAlone(text, size: size, weight: weight, scale: scale)
      let whole = CGRect(x: 0, y: 0, width: CGFloat(alone.width) / scale - 2 * margin, height: CGFloat(alone.height) / scale - 2 * margin)
      guard let ink = mark(alone, in: whole, on: (-margin / 2, -margin / 2)) else { continue }
      found.append((size, name, UIFont.systemFont(ofSize: size, weight: weight).lineHeight, ink))
    }
  }
  candidates[key] = found
  return found
}

/// A text no label answers for, such as one SwiftUI draws: the box of its ink inside `rect`, on
/// the color at the rect's corner, its color, and the system font size and weight whose ink
/// has the same width and height and the closest area.
func textInk(_ pixels: Pixels, in rect: CGRect, text: String) -> Facts? {
  guard var found = mark(pixels, in: rect, on: (rect.minX, rect.minY)),
    let width = found["width"] as? Double, let height = found["height"] as? Double,
    let area = found["area"] as? Double
  else { return nil }
  var best = Double.infinity
  for (size, weight, line, own) in candidates(of: text, scale: pixels.scale) {
    guard let ownWidth = own["width"] as? Double, let ownHeight = own["height"] as? Double,
      let ownArea = own["area"] as? Double
    else { continue }
    let distance = abs(ownWidth - width) + abs(ownHeight - height) + abs(ownArea - area) / max(area, 1)
    guard distance < best else { continue }
    best = distance
    found.merge(["fontSize": Double(size), "weight": weight, "lineHeight": number(line)]) { $1 }
    found["bearing"] = own["x"]
    found["top"] = own["y"]
  }
  found["distance"] = number(CGFloat(best))
  return found
}
