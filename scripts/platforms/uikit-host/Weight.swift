// The weight a control draws a text in where its label's font does not answer it, such as the
// title of a selected segment: the system font weight whose ink, drawn alone at the same size
// and scale, covers as much as the text does in the picture.
import UIKit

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

/// The ink of `text` drawn alone in black on white in the system font.
func drawnAlone(_ text: String, size: CGFloat, weight: UIFont.Weight, scale: CGFloat) -> Pixels {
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

typealias SystemFont = UIFont

/// The sizes of the system's text styles at the standard text size.
let textSizes: [CGFloat] = [11, 12, 13, 15, 16, 17, 20, 22, 28, 34]

func lineHeight(_ size: CGFloat, _ weight: UIFont.Weight) -> CGFloat { UIFont.systemFont(ofSize: size, weight: weight).lineHeight }
