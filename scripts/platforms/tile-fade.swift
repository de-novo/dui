// How a tile of a CATiledLayer comes in: a white tile over black, drawn by a CARenderer that shows
// nothing on the screen. Prints for each case the seconds since the first look and the share of
// the tile that shows, whenever that changed.
import Metal
import QuartzCore

final class Usual: CATiledLayer {}
final class Slow: CATiledLayer { override class func fadeDuration() -> CFTimeInterval { 1 } }

final class White: NSObject, CALayerDelegate {
  func draw(_ layer: CALayer, in context: CGContext) {
    context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    context.fill(context.boundingBoxOfClipPath)
  }
}

let SIDE = 64

func fade(of tiles: CATiledLayer, for seconds: Double) -> [[Double]] {
  let white = White()
  let root = CALayer()
  root.frame = CGRect(x: 0, y: 0, width: SIDE, height: SIDE)
  root.backgroundColor = CGColor(red: 0, green: 0, blue: 0, alpha: 1)
  tiles.frame = root.bounds
  tiles.tileSize = root.bounds.size
  tiles.delegate = white
  root.addSublayer(tiles)
  let format = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: SIDE, height: SIDE, mipmapped: false)
  format.usage = [.renderTarget, .shaderRead]
  format.storageMode = .shared
  let picture = MTLCreateSystemDefaultDevice()!.makeTexture(descriptor: format)!
  let renderer = CARenderer(mtlTexture: picture, options: [kCARendererColorSpace: CGColorSpace(name: CGColorSpace.sRGB)!])
  renderer.layer = root
  renderer.bounds = root.bounds
  tiles.setNeedsDisplay()
  CATransaction.flush()
  let start = CACurrentMediaTime()
  var seen: [[Double]] = [[0, 0]]
  while CACurrentMediaTime() - start < seconds {
    let now = CACurrentMediaTime()
    renderer.beginFrame(atTime: now, timeStamp: nil)
    renderer.addUpdate(renderer.bounds)
    renderer.render()
    renderer.endFrame()
    CATransaction.flush()
    var pixel = [UInt8](repeating: 0, count: 4)
    picture.getBytes(&pixel, bytesPerRow: SIDE * 4, from: MTLRegionMake2D(SIDE / 2, SIDE / 2, 1, 1), mipmapLevel: 0)
    let share = Double(pixel[1]) / 255
    if seen.last![1] != share { seen.append([now - start, share]) }
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.004))
  }
  return seen.map { $0.map { ($0 * 10000).rounded() / 10000 } }
}

let cases: [[String: Any]] = [
  ["name": "as it comes", "at": fade(of: Usual(), for: 1)],
  ["name": "one second", "fadeDuration": 1, "at": fade(of: Slow(), for: 2)],
]
print(String(data: try JSONSerialization.data(withJSONObject: cases, options: [.sortedKeys]), encoding: .utf8)!)
