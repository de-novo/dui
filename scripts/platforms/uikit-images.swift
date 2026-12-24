// The pictures that UIKit's image contexts and renderers make, for the drawing converters
// (docs/en/source-model.md, Drawings): how many pixels a point has in each and where its drawing
// begins. Each picture is then shown at two pixels a point beside one made by drawing the same
// into a bitmap of that many pixels.
// `node scripts/platforms/drawing-measures.mjs images` runs it as a Mac Catalyst app.
import UIKit

typealias Facts = [String: Any]
let size = CGSize(width: 40, height: 30)

func bytes(_ image: CGImage) -> [UInt8] {
  var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
  let onto = CGContext(
    data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  onto.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
  return bytes
}
func off(_ one: [UInt8], _ other: [UInt8]) -> Int { zip(one, other).map { abs(Int($0) - Int($1)) }.max()! }

/// What the application draws: a red oval and a blue line that is not at whole pixels.
func content() {
  UIColor(red: 1, green: 0, blue: 0, alpha: 1).setFill()
  UIBezierPath(ovalIn: CGRect(x: 3, y: 4, width: 30, height: 20)).fill()
  UIColor(red: 0, green: 0, blue: 1, alpha: 0.5).setFill()
  UIRectFill(CGRect(x: 5.3, y: 10.3, width: 31, height: 1.4))
}

func bitmap(_ scale: CGFloat, isOpaque: Bool = false, _ draw: () -> Void) -> CGImage {
  let info = (isOpaque ? CGImageAlphaInfo.noneSkipLast : .premultipliedLast).rawValue
  let context = CGContext(data: nil, width: Int(size.width * scale), height: Int(size.height * scale), bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: info)!
  context.translateBy(x: 0, y: size.height * scale)
  context.scaleBy(x: scale, y: -scale)
  UIGraphicsPushContext(context)
  draw()
  UIGraphicsPopContext()
  return context.makeImage()!
}

func shown(_ image: UIImage) -> [UInt8] { bytes(bitmap(2) { image.draw(at: .zero) }) }

func row(_ name: String, _ image: UIImage) -> Facts {
  let same = UIImage(cgImage: bitmap(image.scale) { content() }, scale: image.scale, orientation: .up)
  return [
    "name": name, "scale": Double(image.scale), "size": [image.size.width, image.size.height],
    "off": off(shown(image), shown(same)), "offAtScreenPixels": off(shown(image), bytes(bitmap(2) { content() })),
  ]
}

@MainActor func begun(_ begin: () -> Void) -> UIImage {
  begin()
  content()
  let image = UIGraphicsGetImageFromCurrentImageContext()!
  UIGraphicsEndImageContext()
  return image
}

@main struct Main {
  @MainActor static func main() throws {
    let format = { (scale: CGFloat) -> UIGraphicsImageRendererFormat in
      let format = UIGraphicsImageRendererFormat()
      format.scale = scale
      return format
    }
    let trait = { (scale: CGFloat) in UITraitCollection(displayScale: scale) }
    let device = UIDevice.current
    let ran = UIGraphicsImageRenderer(size: size, format: format(2))
    var kept: UIImage?
    try ran.runDrawingActions({ _ in content() }) { kept = ($0 as! UIGraphicsImageRendererContext).currentImage }
    let rows = [
      row("UIGraphicsBeginImageContext(_:)", begun { UIGraphicsBeginImageContext(size) }),
      row("UIGraphicsBeginImageContextWithOptions(_:_:_:) of 1", begun { UIGraphicsBeginImageContextWithOptions(size, false, 1) }),
      row("UIGraphicsBeginImageContextWithOptions(_:_:_:) of 3", begun { UIGraphicsBeginImageContextWithOptions(size, false, 3) }),
      row("UIGraphicsBeginImageContextWithOptions(_:_:_:) of 0", begun { UIGraphicsBeginImageContextWithOptions(size, false, 0) }),
      row("UIGraphicsImageRenderer.init(size:)", UIGraphicsImageRenderer(size: size).image { _ in content() }),
      row("UIGraphicsImageRenderer.init(size:format:) of 1", UIGraphicsImageRenderer(size: size, format: format(1)).image { _ in content() }),
      row("UIGraphicsImageRenderer.init(size:format:) of 3", UIGraphicsImageRenderer(size: size, format: format(3)).image { _ in content() }),
      row("UIGraphicsImageRenderer.init(bounds:format:) from 10, 20", UIGraphicsImageRenderer(bounds: CGRect(origin: CGPoint(x: 10, y: 20), size: size), format: format(2)).image {
        $0.cgContext.translateBy(x: 10, y: 20)
        content()
      }),
      row("UIGraphicsImageRendererFormat.init(for:) of 3", UIGraphicsImageRenderer(size: size, format: UIGraphicsImageRendererFormat(for: trait(3))).image { _ in content() }),
      row("UIGraphicsImageRendererFormat.init(for:) of 1", UIGraphicsImageRenderer(size: size, format: UIGraphicsImageRendererFormat(for: trait(1))).image { _ in content() }),
      row("UIGraphicsRenderer.runDrawingActions(_:completionActions:)", kept!),
    ]
    let measured: Facts = ["system": device.systemVersion, "screen": Double(UIScreen.main.scale), "rows": rows]
    FileHandle.standardOutput.write(try JSONSerialization.data(withJSONObject: measured, options: [.sortedKeys]))
  }
}
