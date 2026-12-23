// Measures where UIKit's `UIImage.drawAsPattern(in:)` starts its tiles, for the drawing
// converters (docs/en/source-model.md, Drawings): the column and the row of an 8 × 6 image
// that every pixel along a line through a pattern shows, nil outside of it.
// `node scripts/platforms/drawing-measures.mjs uikit` runs it as a Mac Catalyst app.
import UIKit

let format: UIGraphicsImageRendererFormat = {
  let format = UIGraphicsImageRendererFormat()
  format.scale = 1
  return format
}()
func picture(_ width: Int, _ height: Int, _ draw: (CGContext) -> Void) -> UIImage {
  UIGraphicsImageRenderer(size: CGSize(width: width, height: height), format: format)
    .image { draw($0.cgContext) }
}

/// Each texel tells its column in red and its row in green.
let tile = picture(8, 6) { context in
  for y in 0..<6 {
    for x in 0..<8 {
      UIColor(red: CGFloat(x * 30) / 255, green: CGFloat(y * 40) / 255, blue: 0, alpha: 1).setFill()
      context.fill(CGRect(x: x, y: y, width: 1, height: 1))
    }
  }
}

func texels(_ rect: CGRect, _ transform: CGAffineTransform) -> [String: [Int?]] {
  let (width, height) = (40, 30)
  let drawn = picture(width, height) { context in
    context.concatenate(transform)
    tile.drawAsPattern(in: rect)
  }
  var bytes = [UInt8](repeating: 0, count: width * height * 4)
  let onto = CGContext(
    data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  onto.draw(drawn.cgImage!, in: CGRect(x: 0, y: 0, width: width, height: height))
  let start = rect.origin.applying(transform)
  func texel(_ x: Int, _ y: Int, _ channel: Int, _ step: Double) -> Int? {
    let at = (y * width + x) * 4
    return bytes[at + 3] == 0 ? nil : Int((Double(bytes[at + channel]) / step).rounded())
  }
  return [
    "columns": (0..<width).map { texel($0, Int(start.y) + 1, 0, 30) },
    "rows": (0..<height).map { texel(Int(start.x) + 1, $0, 1, 40) },
  ]
}

@main struct Main {
  @MainActor static func main() throws {
    let rect = CGRect(x: 5, y: 3, width: 14, height: 12)
    let patterns = [
      "plain": texels(rect, .identity),
      "translated 3 2": texels(rect, CGAffineTransform(translationX: 3, y: 2)),
      "scaled 2": texels(rect, CGAffineTransform(scaleX: 2, y: 2)),
    ]
    let device = UIDevice.current
    let measured: [String: Any] = [
      "system": device.systemVersion, "tile": [8, 6], "rect": [5, 3, 14, 12],
      "patterns": patterns.mapValues { $0.mapValues { $0.map { $0 ?? NSNull() as Any } } },
    ]
    FileHandle.standardOutput.write(
      try JSONSerialization.data(withJSONObject: measured, options: .sortedKeys))
  }
}
