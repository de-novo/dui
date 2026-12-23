// Draws views from their layers, which is what a screen shows. `cacheDisplay` asks each view for
// `draw(_:)` instead: it leaves out glass, materials, spinners, shadows and the bezels of a
// toolbar, and it paints the title of a label or a classic button twice, once in the control
// and once in the view inside that holds it. `CARenderer`, public API of QuartzCore, draws a
// layer tree into a texture, so no window has to reach the screen.
import AppKit
import Metal
import QuartzCore

let metal = MTLCreateSystemDefaultDevice()
let metalQueue = metal?.makeCommandQueue()

/// A layer the size of `size` points with `margin` on every side, in the window color of the
/// scene, that holds the views where they stand in `frame`, y up. Moving a layer takes it out
/// of its window, which is never shown.
func stage(_ views: [NSView], in frame: NSView, size: NSSize, scene: Scene, scale: CGFloat) -> CALayer {
  let root = CALayer()
  root.frame = CGRect(x: 0, y: 0, width: (size.width + 2 * margin) * scale, height: (size.height + 2 * margin) * scale)
  scene.appearance.performAsCurrentDrawingAppearance {
    root.backgroundColor = NSColor.windowBackgroundColor.cgColor
  }
  for view in views {
    guard let layer = view.layer else { continue }
    let place = view.convert(view.bounds, to: frame)
    let top = frame.isFlipped ? place.minY : frame.bounds.height - place.maxY
    let holder = CALayer()
    holder.anchorPoint = .zero
    // The texture's first row is the picture's top, so y runs down. A layer whose own y runs
    // down says so, unless it takes that from the layer around it, which stays behind.
    let isDown = view.isFlipped && !layer.isGeometryFlipped
    holder.bounds = CGRect(origin: layer.frame.origin, size: place.size)
    let edge = isDown ? top : top + place.height
    holder.position = CGPoint(x: (margin + place.minX) * scale, y: (margin + edge) * scale)
    holder.transform = CATransform3DMakeScale(scale, isDown ? scale : -scale, 1)
    holder.addSublayer(layer)
    root.addSublayer(holder)
  }
  return root
}

/// The views on the window background, `scale` pixels per point, in sRGB.
func layerPicture(_ views: [NSView], in frame: NSView, size: NSSize, scene: Scene, scale: CGFloat) throws -> NSBitmapImageRep {
  guard let metal, let metalQueue else { throw HostError("no Metal device") }
  let width = Int((size.width + 2 * margin) * scale)
  let height = Int((size.height + 2 * margin) * scale)
  let description = MTLTextureDescriptor.texture2DDescriptor(
    pixelFormat: .rgba8Unorm, width: width, height: height, mipmapped: false)
  description.usage = [.renderTarget, .shaderRead]
  description.storageMode = .shared
  guard let texture = metal.makeTexture(descriptor: description),
    let space = CGColorSpace(name: CGColorSpace.sRGB)
  else { throw HostError("no texture of \(width) by \(height)") }
  let renderer = CARenderer(
    mtlTexture: texture,
    options: [kCARendererColorSpace: space, kCARendererMetalCommandQueue: metalQueue])
  CATransaction.begin()
  CATransaction.setDisableActions(true)
  let root = stage(views, in: frame, size: size, scene: scene, scale: scale)
  renderer.layer = root
  renderer.bounds = root.bounds
  CATransaction.commit()
  CATransaction.flush()
  renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
  renderer.addUpdate(renderer.bounds)
  renderer.render()
  renderer.endFrame()
  // The renderer's commands went into the queue before this one.
  let commands = metalQueue.makeCommandBuffer()
  commands?.commit()
  commands?.waitUntilCompleted()
  return try bitmap(of: texture, width: width, height: height)
}

private func bitmap(of texture: MTLTexture, width: Int, height: Int) throws -> NSBitmapImageRep {
  guard let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: width * 4, bitsPerPixel: 32), let bytes = rep.bitmapData
  else { throw HostError("no bitmap of \(width) by \(height)") }
  texture.getBytes(
    bytes, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
  // The texture already holds sRGB bytes.
  return rep.retagging(with: .sRGB) ?? rep
}
