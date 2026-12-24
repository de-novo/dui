// A text that no label answers for, such as one SwiftUI draws: the system font whose ink, drawn alone
// at the same scale, is as large as that of the text in the picture. Shared by the AppKit and UIKit
// hosts: each names its `SystemFont`, the sizes of its text styles (`textSizes`) and the height of a
// line, and draws a text alone (`drawnAlone`).
import CoreGraphics

let weights: [(String, SystemFont.Weight)] = [
  ("regular", .regular), ("medium", .medium), ("semibold", .semibold), ("bold", .bold),
]

/// The ink of a block of device pixels: each pixel's share of the way from the block's most
/// frequent color to its most different one, summed and given in square points.
func coverage(_ rep: some Raster, _ xs: Range<Int>, _ ys: Range<Int>) -> Double {
  guard let background = mostFrequent(rep, xs, ys, apartFrom: nil) else { return 0 }
  let spread = { (color: [Int]) in (0..<3).map { abs(color[$0] - background[$0]) }.max() ?? 0 }
  var ink = 0
  for y in ys { for x in xs { ink = max(ink, spread(rep.pixel(x, y))) } }
  guard ink > 0 else { return 0 }
  var total = 0.0
  for y in ys { for x in xs { total += Double(spread(rep.pixel(x, y))) / Double(ink) } }
  return total / Double(rep.scale * rep.scale)
}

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
      found.append((size, name, lineHeight(size, weight), ink))
    }
  }
  candidates[key] = found
  return found
}

/// A text no label answers for, such as one SwiftUI draws: the box of its ink inside `rect`, on
/// the color at the rect's corner, its color, and the system font size and weight whose ink
/// has the same width and height and the closest area. A picture tells where ink ends only to a
/// pixel, and a digit is few pixels wide: so what is less than a pixel counts a quarter, and a font
/// of another weight, whose ink covers more, does not win by it.
func textInk(_ pixels: some Raster, in rect: CGRect, text: String) -> Facts? {
  guard var found = mark(pixels, in: rect, on: (rect.minX, rect.minY)),
    let width = found["width"] as? Double, let height = found["height"] as? Double,
    let area = found["area"] as? Double
  else { return nil }
  var best = Double.infinity
  let pixel = 1 / Double(pixels.scale)
  for (size, weight, line, own) in candidates(of: text, scale: pixels.scale) {
    guard let ownWidth = own["width"] as? Double, let ownHeight = own["height"] as? Double,
      let ownArea = own["area"] as? Double
    else { continue }
    let ends = [abs(ownWidth - width), abs(ownHeight - height)]
    let distance = ends.reduce(0) { $0 + max(0, $1 - pixel) + min($1, pixel) / 4 } + abs(ownArea - area) / max(area, 1)
    guard distance < best else { continue }
    best = distance
    found.merge(["fontSize": Double(size), "weight": weight, "lineHeight": number(line)]) { $1 }
    found["bearing"] = own["x"]
    found["top"] = own["y"]
  }
  found["distance"] = number(CGFloat(best))
  return found
}
