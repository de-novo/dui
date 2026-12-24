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

/// What lies under the views instead of the window, from `--ground rrggbb`. A color that shows its
/// ground looks like a solid one over a single color.
let ground: CGColor? = {
  guard let at = CommandLine.arguments.firstIndex(of: "--ground"), let hex = Int(CommandLine.arguments[at + 1], radix: 16) else { return nil }
  let parts = [16, 8, 0].map { CGFloat(hex >> $0 & 0xff) / 255 }
  return NSColor(colorSpace: display, components: parts + [1], count: 4).cgColor
}()

/// A layer the size of `size` points with `margin` on every side, in the window color of the
/// scene, that holds the views where they stand in `frame`, y up. Moving a layer takes it out
/// of its window, which is never shown.
func stage(_ views: [NSView], in frame: NSView, size: NSSize, scene: Scene, scale: CGFloat) -> CALayer {
  let root = CALayer()
  root.frame = CGRect(x: 0, y: 0, width: (size.width + 2 * margin) * scale, height: (size.height + 2 * margin) * scale)
  scene.appearance.performAsCurrentDrawingAppearance {
    root.backgroundColor = ground ?? NSColor.windowBackgroundColor.cgColor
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

/// The color space of the display, in which its own colors keep their numbers.
let display = NSScreen.main?.colorSpace ?? .sRGB

/// The views of a control on the window background, `scale` pixels per point.
func layerPicture(_ staged: Staged, scene: Scene, scale: CGFloat) throws -> NSBitmapImageRep {
  let picture = try layerPicture(staged, scene: scene, scale: scale, space: NSColorSpace.sRGB.cgColorSpace!)
  guard !staged.ofDisplay.isEmpty, let space = display.cgColorSpace else { return picture }
  let other = try layerPicture(staged, scene: scene, scale: scale, space: space)
  guard let from = other.bitmapData, let to = picture.bitmapData else { return picture }
  for view in staged.ofDisplay {
    let area = place(view, in: staged.frame).offsetBy(dx: margin, dy: margin).applying(CGAffineTransform(scaleX: scale, y: scale)).integral
    for row in Int(area.minY)..<Int(area.maxY) {
      let start = row * picture.bytesPerRow + Int(area.minX) * 4
      memcpy(to + start, from + start, Int(area.width) * 4)
    }
  }
  return picture
}

private func layerPicture(_ staged: Staged, scene: Scene, scale: CGFloat, space: CGColorSpace) throws -> NSBitmapImageRep {
  guard let metal, let metalQueue else { throw HostError("no Metal device") }
  let size = staged.frame.bounds.size
  let width = Int((size.width + 2 * margin) * scale)
  let height = Int((size.height + 2 * margin) * scale)
  let description = MTLTextureDescriptor.texture2DDescriptor(
    pixelFormat: .rgba8Unorm, width: width, height: height, mipmapped: false)
  description.usage = [.renderTarget, .shaderRead]
  description.storageMode = .shared
  guard let texture = metal.makeTexture(descriptor: description) else { throw HostError("no texture of \(width) by \(height)") }
  let renderer = CARenderer(
    mtlTexture: texture,
    options: [kCARendererColorSpace: space, kCARendererMetalCommandQueue: metalQueue])
  CATransaction.begin()
  CATransaction.setDisableActions(true)
  let root = stage(staged.layers, in: staged.frame, size: size, scene: scene, scale: scale)
  renderer.layer = root
  renderer.bounds = root.bounds
  CATransaction.commit()
  CATransaction.flush()
  renderer.beginFrame(atTime: staged.time ?? CACurrentMediaTime(), timeStamp: nil)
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
  // The texture already holds the bytes to compare as sRGB.
  return rep.retagging(with: .sRGB) ?? rep
}
