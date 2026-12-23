// The weight a control draws a text in where its label's font does not answer it, such as the
// title of a selected segment: the system font weight whose ink, drawn alone at the same size
// and scale, covers as much as the text does in the picture.
import UIKit

private let weights: [(String, UIFont.Weight)] = [
  ("regular", .regular), ("medium", .medium), ("semibold", .semibold), ("bold", .bold),
]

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

/// The weight among the system font's whose ink is closest to that of `text` inside `rect`.
func textWeight(_ pixels: Pixels, in rect: CGRect, text: String, size: CGFloat) -> Facts {
  let xs = pixels.device(rect.minX)..<min(pixels.device(rect.maxX), pixels.width)
  let ys = pixels.device(rect.minY)..<min(pixels.device(rect.maxY), pixels.height)
  let seen = coverage(pixels, xs, ys)
  let format = UIGraphicsImageRendererFormat()
  format.scale = pixels.scale
  format.opaque = true
  var drawn: Facts = [:]
  var best = (name: "", distance: Double.infinity)
  for (name, weight) in weights {
    let attributes: [NSAttributedString.Key: Any] = [
      .font: UIFont.systemFont(ofSize: size, weight: weight), .foregroundColor: UIColor.black,
    ]
    let box = (text as NSString).size(withAttributes: attributes)
    let canvas = CGSize(width: ceil(box.width) + 2 * margin, height: ceil(box.height) + 2 * margin)
    let image = UIGraphicsImageRenderer(size: canvas, format: format).image { context in
      UIColor.white.setFill()
      context.fill(CGRect(origin: .zero, size: canvas))
      (text as NSString).draw(at: CGPoint(x: margin, y: margin), withAttributes: attributes)
    }
    let alone = Pixels(image)
    let own = coverage(alone, 0..<alone.width, 0..<alone.height)
    drawn[name] = number(CGFloat(own))
    if abs(own - seen) < best.distance { best = (name, abs(own - seen)) }
  }
  return ["weight": best.name, "ink": number(CGFloat(seen)), "drawn": drawn]
}
