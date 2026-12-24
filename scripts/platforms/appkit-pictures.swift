// What AppKit draws for a bitmap of each layout, and what Core Animation keeps of a layer's
// drawing in each contents format, for the drawing converters (docs/en/source-model.md, Drawings).
// `node scripts/platforms/drawing-measures.mjs pictures` compiles and runs it. No window is shown:
// `CARenderer` draws the layers into a texture.
import AppKit
import Metal
import QuartzCore

typealias Facts = [String: Any]
let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!

// MARK: bitmaps

func shown(_ rep: NSBitmapImageRep) -> [Int] {
  var bytes = [UInt8](repeating: 0, count: rep.pixelsWide * rep.pixelsHigh * 4)
  let onto = CGContext(data: &bytes, width: rep.pixelsWide, height: rep.pixelsHigh, bitsPerComponent: 8, bytesPerRow: rep.pixelsWide * 4, space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  onto.interpolationQuality = .none
  NSGraphicsContext.current = NSGraphicsContext(cgContext: onto, flipped: false)
  rep.draw(in: NSRect(x: 0, y: 0, width: rep.pixelsWide, height: rep.pixelsHigh))
  return bytes.map { Int($0) }
}

/// A bitmap of 4 × 2 pixels whose first bytes are `bytes`.
func bitmap(_ name: String, bits: Int, samples: Int, alpha: Bool = false, planar: Bool = false, space: NSColorSpaceName = .deviceRGB, format: NSBitmapImageRep.Format = [], row: Int = 0, _ bytes: [UInt8]) -> Facts {
  let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 4, pixelsHigh: 2, bitsPerSample: bits, samplesPerPixel: samples, hasAlpha: alpha, isPlanar: planar, colorSpaceName: space, bitmapFormat: format, bytesPerRow: row, bitsPerPixel: 0)!
  let count = rep.bytesPerPlane * rep.numberOfPlanes
  let data = rep.bitmapData!
  for index in 0..<count { data[index] = index < bytes.count ? bytes[index] : 0 }
  let facts: Facts = [
    "width": 4, "height": 2, "bitsPerSample": bits, "samplesPerPixel": samples, "bitsPerPixel": rep.bitsPerPixel, "bytesPerRow": rep.bytesPerRow,
    "bytesPerPlane": rep.bytesPerPlane, "numberOfPlanes": rep.numberOfPlanes, "hasAlpha": alpha, "colorSpaceName": space.rawValue, "bitmapFormat": rep.bitmapFormat.rawValue,
    "data": Data(bytes: data, count: count).base64EncodedString(),
  ]
  return ["name": name, "bitmap": facts, "shown": shown(rep)]
}

func planes(_ values: [[UInt8]]) -> [UInt8] { values.flatMap { $0 + [UInt8](repeating: 0, count: 64 - $0.count) } }
func raw<Value>(_ values: [Value]) -> [UInt8] { values.withUnsafeBytes { Array($0) } }

let colors: [UInt8] = [200, 100, 50, 255, 100, 50, 25, 128, 0, 0, 0, 0, 10, 20, 30, 255]
let bitmaps = [
  bitmap("four samples", bits: 8, samples: 4, alpha: true, colors),
  bitmap("straight alpha", bits: 8, samples: 4, alpha: true, format: .alphaNonpremultiplied, colors),
  bitmap("alpha first", bits: 8, samples: 4, alpha: true, format: .alphaFirst, [255, 200, 100, 50, 128, 100, 50, 25]),
  bitmap("planes", bits: 8, samples: 3, planar: true, planes([[200, 10], [100, 20], [50, 30]])),
  bitmap("long rows", bits: 8, samples: 4, alpha: true, row: 40, colors + [UInt8](repeating: 0, count: 24) + colors),
  bitmap("gray", bits: 8, samples: 1, space: .deviceWhite, [0, 100, 200, 255]),
  bitmap("single bits", bits: 1, samples: 1, space: .deviceWhite, [0b0101_0000]),
  bitmap("half bytes", bits: 4, samples: 1, space: .deviceWhite, [0x0f, 0x5a]),
  bitmap("two bytes", bits: 16, samples: 4, alpha: true, raw([51400, 25700, 12850, 65535] as [UInt16])),
  bitmap("floats", bits: 32, samples: 4, alpha: true, format: .floatingPointSamples, raw([0.8, 0.4, 1.7, 1] as [Float])),
  bitmap("calibrated", bits: 8, samples: 4, alpha: true, space: .calibratedRGB, colors),
]

// MARK: contents formats

let drawn: [[CGFloat]] = [[1, 0, 0, 1], [0, 1, 0, 1], [0, 0, 1, 1], [0.8, 0.4, 0.2, 1], [0.5, 0.5, 0.5, 1], [0.2, 0.4, 0.8, 0.5], [1, 1, 1, 0], [1, 0.5, 0, 0.25]]

final class Stripes: NSObject, CALayerDelegate {
  func draw(_ layer: CALayer, in context: CGContext) {
    for (index, color) in drawn.enumerated() {
      context.setFillColor(CGColor(colorSpace: sRGB, components: color)!)
      context.fill(CGRect(x: index * 4, y: 0, width: 4, height: 8))
    }
  }
}
let stripes = Stripes()

func kept(_ format: CALayerContentsFormat) -> [[Int]] {
  let (width, height) = (drawn.count * 4, 8)
  let wanted = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
  wanted.usage = [.renderTarget, .shaderRead]
  wanted.storageMode = .shared
  let texture = MTLCreateSystemDefaultDevice()!.makeTexture(descriptor: wanted)!
  let layer = CALayer()
  layer.frame = CGRect(x: 0, y: 0, width: width, height: height)
  (layer.delegate, layer.contentsFormat) = (stripes, format)
  let renderer = CARenderer(mtlTexture: texture, options: [kCARendererColorSpace: sRGB])
  (renderer.layer, renderer.bounds) = (layer, layer.frame)
  layer.setNeedsDisplay()
  layer.displayIfNeeded()
  CATransaction.flush()
  renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
  renderer.addUpdate(renderer.bounds)
  renderer.render()
  renderer.endFrame()
  // The texture is ready when the GPU has worked through the queue.
  Thread.sleep(forTimeInterval: 0.3)
  var bytes = [UInt8](repeating: 0, count: width * height * 4)
  texture.getBytes(&bytes, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
  return drawn.indices.map { stripe in [2, 1, 0, 3].map { Int(bytes[(4 * width + stripe * 4 + 2) * 4 + $0]) } }
}

let page = "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 10 10\n1 0 0 setrgbcolor 0 0 10 10 rectfill\n%%EOF\n"
let version = ProcessInfo.processInfo.operatingSystemVersion
let measured: Facts = [
  "system": "\(version.majorVersion).\(version.minorVersion)", "bitmaps": bitmaps, "opensEncapsulatedPostScript": NSEPSImageRep(data: Data(page.utf8)) != nil,
  "contentsFormats": ["colors": drawn, "RGBA8Uint": kept(.RGBA8Uint), "RGBA16Float": kept(.RGBA16Float), "gray8Uint": kept(.gray8Uint)] as Facts,
]
FileHandle.standardOutput.write(try! JSONSerialization.data(withJSONObject: measured, options: [.sortedKeys]))
