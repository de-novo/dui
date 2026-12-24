// Draws one view offscreen under Mac Catalyst. The window is never attached to a scene,
// so the system never shows it, and the process is a background-only app.
import UIKit

/// Light or dark, in an active or inactive window.
struct Scene {
  let dark: Bool
  let active: Bool
  var name: String { (dark ? "dark" : "light") + (active ? "" : "-inactive") }
  static let all = [true, false].flatMap { active in
    [false, true].map { Scene(dark: $0, active: active) }
  }
}

/// The scene of the picture that is made now. A view that a controller has to lay out in a window
/// of its own takes its colors there, so that window has the same traits.
var drawnScene = Scene.all[0]

/// The color of an app that tints everything: `--tint #2e7d32` gives it to the window of each case
/// (`UIView.tintColor`) and to the SwiftUI views in it (`View.tint(_:)`).
let appTint: CGColor? = {
  guard let index = arguments.firstIndex(of: "--tint"), index + 1 < arguments.count else { return nil }
  guard let value = UInt32(arguments[index + 1].dropFirst(), radix: 16) else { return nil }
  let part = { (shift: UInt32) in CGFloat((value >> shift) & 255) / 255 }
  return CGColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
}()

extension UIWindow {
  func take(_ scene: Scene) {
    if let appTint { tintColor = UIColor(cgColor: appTint) }
    traitOverrides.userInterfaceStyle = scene.dark ? .dark : .light
    traitOverrides.activeAppearance = scene.active ? .active : .inactive
  }
}

/// Space around the view's frame in every picture, in points.
let margin: CGFloat = 8

/// A window that no scene holds, with the scene's traits. `size` gives the view its frame
/// once it is in the window.
func host(_ view: UIView, in scene: Scene, size: (UIView) -> CGSize) -> UIWindow {
  // `init(frame:)` is deprecated for windows that show; this one must never show, and
  // `init(windowScene:)` would attach it to a scene that does.
  let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 100, height: 100))
  window.take(scene)
  let content = UIView(frame: window.bounds)
  content.backgroundColor = .systemBackground
  window.addSubview(content)
  content.addSubview(view)
  window.isHidden = false
  view.frame.size = size(view)
  let outer = CGSize(width: view.frame.width + 2 * margin, height: view.frame.height + 2 * margin)
  window.frame.size = outer
  content.frame = CGRect(origin: .zero, size: outer)
  view.frame.origin = CGPoint(x: margin, y: margin)
  window.layoutIfNeeded()
  return window
}

/// The window's content, `scale` pixels per point, in sRGB.
func picture(of window: UIWindow, scale: CGFloat) -> UIImage {
  let format = UIGraphicsImageRendererFormat()
  format.scale = scale
  format.preferredRange = .standard
  let content = window.subviews[0]
  return UIGraphicsImageRenderer(bounds: content.bounds, format: format).image { _ in
    _ = content.drawHierarchy(in: content.bounds, afterScreenUpdates: true)
  }
}

struct HostError: Error, CustomStringConvertible {
  let description: String
  init(_ description: String) { self.description = description }
}
