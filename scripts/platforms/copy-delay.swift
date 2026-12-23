// When the copies of a CAReplicatorLayer play the animations of its content: white squares over
// black, drawn by a CARenderer that shows nothing on the screen. The frame's time is an input, so
// load does not move it. Prints for each case the share of every copy that shows at every time.
import Metal
import QuartzCore

let SIDE = 10
let COPIES = 4
let WIDTH = 64
let times = stride(from: -0.5, through: 3, by: 0.125).map { $0 }

func square() -> CALayer {
  let layer = CALayer()
  layer.frame = CGRect(x: 0, y: 0, width: SIDE, height: SIDE)
  layer.backgroundColor = CGColor(red: 1, green: 1, blue: 1, alpha: 1)
  return layer
}

func replicator(_ count: Int, step: Int, delay: Double, over content: CALayer) -> CAReplicatorLayer {
  let layer = CAReplicatorLayer()
  layer.frame = CGRect(x: 0, y: 0, width: WIDTH, height: SIDE)
  layer.instanceCount = count
  layer.instanceDelay = delay
  layer.instanceTransform = CATransform3DMakeTranslation(CGFloat(step), 0, 0)
  layer.addSublayer(content)
  return layer
}

/// A fade from 0.2 to 0.8 in a second, which begins at `start`; the square shows wholly without it.
func fade(_ start: Double) -> CABasicAnimation {
  let fade = CABasicAnimation(keyPath: "opacity")
  fade.fromValue = 0.2
  fade.toValue = 0.8
  fade.duration = 1
  fade.beginTime = start
  return fade
}

func shares(_ content: CALayer, at start: Double) -> [[Double]] {
  let root = CALayer()
  root.frame = CGRect(x: 0, y: 0, width: WIDTH, height: SIDE)
  root.backgroundColor = CGColor(red: 0, green: 0, blue: 0, alpha: 1)
  root.addSublayer(content)
  let format = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: WIDTH, height: SIDE, mipmapped: false)
  format.usage = [.renderTarget, .shaderRead]
  format.storageMode = .shared
  let picture = MTLCreateSystemDefaultDevice()!.makeTexture(descriptor: format)!
  let queue = picture.device.makeCommandQueue()!
  let renderer = CARenderer(mtlTexture: picture, options: [
    kCARendererColorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, kCARendererMetalCommandQueue: queue,
  ])
  renderer.layer = root
  renderer.bounds = root.bounds
  CATransaction.flush()
  return times.map { time in
    renderer.beginFrame(atTime: start + time, timeStamp: nil)
    renderer.addUpdate(renderer.bounds)
    renderer.render()
    renderer.endFrame()
    let done = queue.makeCommandBuffer()!
    done.commit()
    done.waitUntilCompleted()
    return (0..<COPIES).map { copy in
      var pixel = [UInt8](repeating: 0, count: 4)
      picture.getBytes(&pixel, bytesPerRow: WIDTH * 4, from: MTLRegionMake2D(copy * 16 + SIDE / 2, SIDE / 2, 1, 1), mipmapLevel: 0)
      return (Double(pixel[1]) / 255 * 1000).rounded() / 1000
    }
  }
}

func plain(_ delay: Double, _ change: (CABasicAnimation) -> Void = { _ in }) -> [[Double]] {
  let start = CACurrentMediaTime() + 1
  let content = square()
  let animation = fade(start)
  change(animation)
  content.add(animation, forKey: nil)
  return shares(replicator(COPIES, step: 16, delay: delay, over: content), at: start)
}

func nested(_ outer: Double, _ inner: Double) -> [[Double]] {
  let start = CACurrentMediaTime() + 1
  let content = square()
  content.add(fade(start), forKey: nil)
  let pair = replicator(2, step: 16, delay: inner, over: content)
  return shares(replicator(2, step: 32, delay: outer, over: pair), at: start)
}

let cases: [[String: Any]] = [
  ["name": "one after another", "delayMs": 250, "at": plain(0.25)],
  ["name": "all at once", "delayMs": 0, "at": plain(0)],
  ["name": "each earlier", "delayMs": -250, "at": plain(-0.25)],
  ["name": "kept at its end", "delayMs": 250, "kept": true, "at": plain(0.25) { $0.isRemovedOnCompletion = false }],
  ["name": "first value before it begins", "delayMs": 250, "fill": "both", "at": plain(0.25) { $0.fillMode = .both; $0.isRemovedOnCompletion = false }],
  ["name": "to and fro without end", "delayMs": 250, "endless": true, "at": plain(0.25) { $0.autoreverses = true; $0.repeatCount = .infinity }],
  ["name": "pairs of pairs", "delayMs": 1000, "innerDelayMs": 250, "at": nested(1, 0.25)],
]
print(String(data: try JSONSerialization.data(withJSONObject: ["times": times.map { $0 * 1000 }, "rows": cases], options: [.sortedKeys]), encoding: .utf8)!)
