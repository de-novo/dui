// Draws one control offscreen. The window is never ordered front, so nothing takes focus or
// shows on screen, and the process never becomes active.
import AppKit

/// A window that is never shown. With `key` set it answers as the key and main window, and
/// AppKit draws the active look (accent colors, the default button).
final class OffscreenWindow: NSWindow {
  var key = false
  override var isKeyWindow: Bool { key }
  override var isMainWindow: Bool { key }
}

/// Light or dark, in an active or inactive window.
struct Scene {
  let dark: Bool
  let active: Bool
  var name: String { (dark ? "dark" : "light") + (active ? "" : "-inactive") }
  var appearance: NSAppearance { NSAppearance(named: dark ? .darkAqua : .aqua)! }
  static let all = [true, false].flatMap { active in
    [false, true].map { Scene(dark: $0, active: active) }
  }
}

/// Space around the control's frame in every picture, in points.
let margin: CGFloat = 8

/// Puts `view` into its own window for `scene`, with `margin` on every side. `size` gives
/// the view its frame once it is in the window, where some controls first know their size.
func host(_ view: NSView, in scene: Scene, size: (NSView) -> NSSize) -> OffscreenWindow {
  let window = OffscreenWindow(
    contentRect: NSRect(x: 0, y: 0, width: 100, height: 100), styleMask: [.titled],
    backing: .buffered, defer: false)
  window.isReleasedWhenClosed = false
  window.appearance = scene.appearance
  let content = NSView(frame: NSRect(x: 0, y: 0, width: 100, height: 100))
  window.contentView = content
  content.addSubview(view)
  content.layoutSubtreeIfNeeded()
  view.setFrameSize(size(view))
  let outer = NSSize(width: view.frame.width + 2 * margin, height: view.frame.height + 2 * margin)
  window.setContentSize(outer)
  content.setFrameSize(outer)
  view.setFrameOrigin(NSPoint(x: margin, y: margin))
  if scene.active {
    window.key = true
    // Tells this window's views that it is key. It does not reach the window server.
    window.becomeKey()
    window.becomeMain()
  }
  content.layoutSubtreeIfNeeded()
  return window
}

/// The window's content on the window background, `scale` pixels per point.
func picture(of window: NSWindow, scale: CGFloat) -> NSBitmapImageRep {
  let content = window.contentView!
  // A view that has not drawn yet, such as a table row, draws nothing into the first capture.
  content.layoutSubtreeIfNeeded()
  window.displayIfNeeded()
  let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: Int((content.bounds.width * scale).rounded()),
    pixelsHigh: Int((content.bounds.height * scale).rounded()), bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)!
  rep.size = content.bounds.size
  window.appearance!.performAsCurrentDrawingAppearance {
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSColor.windowBackgroundColor.setFill()
    content.bounds.fill()
    NSGraphicsContext.restoreGraphicsState()
    content.cacheDisplay(in: content.bounds, to: rep)
  }
  return sRGB(rep)
}

/// The picture in sRGB, so its bytes compare with other renderers.
func sRGB(_ rep: NSBitmapImageRep) -> NSBitmapImageRep {
  rep.converting(to: .sRGB, renderingIntent: .relativeColorimetric) ?? rep
}

func write(_ rep: NSBitmapImageRep, to url: URL) throws {
  guard let data = rep.representation(using: .png, properties: [:]) else {
    throw HostError("cannot encode \(url.lastPathComponent)")
  }
  try data.write(to: url)
}

struct HostError: Error, CustomStringConvertible {
  let description: String
  init(_ description: String) { self.description = description }
}
