// The window that the AppKit motion host draws in. It is never ordered front, so nobody sees it,
// and `CARenderer`, public API of QuartzCore, draws its layers into a texture.
import Metal
import SwiftUI

typealias PlatformView = NSView
typealias PlatformImage = NSImage
typealias PlatformImageView = NSImageView

private let metal = MTLCreateSystemDefaultDevice()!
private let queue = metal.makeCommandQueue()!

final class Window {
  let bounds: CGRect
  let content: NSView
  let window: NSWindow
  private var renderers: [CGFloat: Drawer] = [:]

  init(_ content: NSView, _ size: CGSize, isDark: Bool = false) {
    bounds = CGRect(origin: .zero, size: size)
    self.content = content
    content.frame = bounds
    content.wantsLayer = true
    window = NSWindow(contentRect: bounds, styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.appearance = NSAppearance(named: isDark ? .darkAqua : .aqua)
    window.contentView = content
    content.layoutSubtreeIfNeeded()
  }

  var layer: CALayer { content.layer! }
  var isHidden = false
  /// A flipped view gets a flipped view around it.
  func addSubview(_ view: NSView) {
    let around = view.isFlipped ? Flipped(frame: bounds) : content
    if around !== content { content.addSubview(around) }
    around.addSubview(view)
  }

  func picture(_ scale: CGFloat) -> Picture {
    let drawer = renderers[scale] ?? Drawer(bounds.size, scale)
    renderers[scale] = drawer
    return drawer.picture(of: layer)
  }
}

/// Draws layers of one size at one scale.
private final class Drawer {
  private let (width, height): (Int, Int)
  private let scale: CGFloat
  private let texture: MTLTexture
  private let renderer: CARenderer
  private let root = CALayer()
  private let holder = CALayer()

  init(_ size: CGSize, _ scale: CGFloat) {
    (width, height) = (Int(size.width * scale), Int(size.height * scale))
    self.scale = scale
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]
    description.storageMode = .shared
    texture = metal.makeTexture(descriptor: description)!
    renderer = CARenderer(
      mtlTexture: texture,
      options: [kCARendererColorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, kCARendererMetalCommandQueue: queue])
    root.frame = CGRect(x: 0, y: 0, width: width, height: height)
    // The texture's first row is where y is 0, and the picture's top is where y ends.
    holder.anchorPoint = .zero
    holder.position = CGPoint(x: 0, y: CGFloat(height))
    holder.transform = CATransform3DMakeScale(scale, -scale, 1)
    root.addSublayer(holder)
    renderer.layer = root
    renderer.bounds = root.bounds
  }

  /// The window takes its layer back whenever it lays out, so it is borrowed for each picture.
  func picture(of layer: CALayer) -> Picture {
    var bytes = [UInt8](repeating: 0, count: width * height * 4)
    let all = MTLRegionMake2D(0, 0, width, height)
    texture.replace(region: all, mipmapLevel: 0, withBytes: bytes, bytesPerRow: width * 4)
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    if layer.superlayer !== holder { holder.addSublayer(layer) }
    CATransaction.commit()
    CATransaction.flush()
    renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
    renderer.addUpdate(renderer.bounds)
    renderer.render()
    renderer.endFrame()
    // The renderer's commands went into the queue before this one.
    let commands = queue.makeCommandBuffer()!
    commands.commit()
    commands.waitUntilCompleted()
    texture.getBytes(&bytes, bytesPerRow: width * 4, from: all, mipmapLevel: 0)
    return Picture(width: width, height: height, bytes: bytes)
  }
}

func stage(_ size: CGSize = CGSize(width: 400, height: 800)) -> Window { Window(NSView(), size) }

/// A window that shows `view` alone.
func window(_ view: some View, _ size: CGSize) -> Window {
  let content = NSHostingView(rootView: view)
  content.safeAreaRegions = []
  return Window(content, size)
}

func picture(_ window: Window, _ scale: CGFloat) -> Picture { window.picture(scale) }

/// Makes SwiftUI lay its views out, as a window on the screen does for each frame.
func layOut(_ window: Window) {
  window.content.needsLayout = true
  window.content.layoutSubtreeIfNeeded()
}

/// Shows the moment that the host holds.
func showFrame(_ window: Window) {
  for _ in 0..<2 {
    wait(0.002)
    layOut(window)
  }
}

/// A view with a layer. In AppKit y runs up, so its place is counted from below.
func plainView(_ frame: CGRect, yAxis: String?) -> NSView {
  let view = yAxis == "down" ? Flipped(frame: frame) : NSView(frame: frame)
  view.wantsLayer = true
  return view
}

func layer(of view: NSView) -> CALayer { view.layer! }

func changeView(_ view: NSView, _ given: Facts, _ change: () -> Void) throws {
  throw HostError("AppKit has no UIView.transition")
}

/// The radius of the blur over the first content, as its layer has it: `CARenderer` leaves it out.
func blurRadius(_ window: Window) -> Double? {
  func filters(_ layer: CALayer) -> [Any] { (layer.filters ?? []) + (layer.sublayers ?? []).flatMap(filters) }
  return (filters(window.layer).first as? NSObject)?.value(forKey: "inputRadius") as? Double
}

func boxed(_ point: CGPoint) -> NSValue { NSValue(point: point) }

private func scrollView(_ view: NSView) -> NSScrollView? {
  (view as? NSScrollView) ?? view.subviews.lazy.compactMap(scrollView).first
}

func scroll(_ window: Window, to y: Double) throws {
  guard let scroll = scrollView(window.content) else { throw HostError("the scroll view is not there") }
  scroll.contentView.scroll(to: CGPoint(x: 0, y: y))
  scroll.reflectScrolledClipView(scroll.contentView)
}

/// AppKit draws an effect for the time of the machine whenever it draws the view between two turns
/// of the display link.
let symbolsGoByMachine = true

/// A symbol of the system for letters of `points`.
func symbolImage(_ name: String, _ points: Double) throws -> NSImage {
  let configuration = NSImage.SymbolConfiguration(pointSize: points, weight: .regular)
  guard let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(configuration) else {
    throw HostError("no such symbol: \(name)")
  }
  return image
}

func symbolView(_ image: NSImage, in window: Window) -> NSImageView {
  let view = NSImageView(image: image)
  view.frame = window.bounds
  view.imageScaling = .scaleNone
  view.contentTintColor = .black
  return view
}
