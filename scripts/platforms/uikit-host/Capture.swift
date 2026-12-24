// Draws one view offscreen, under Mac Catalyst or in the bare runtime of an iPhone. The window is
// never attached to a scene, so the system never shows it, and the process is a background-only app.
import UIKit

/// Whether the host runs alone in the runtime of an iPhone, without a device that is started.
var standsAlone = false

/// The pixels of a point on an iPhone.
private let phoneScale: CGFloat = 3

/// The bare runtime has no screen and says that one point is one pixel. SwiftUI asks the screen and
/// not the traits: it would draw its texts and shapes that coarsely, to be enlarged in the picture.
func takeScreenOfPhone() {
  guard let scale = class_getInstanceMethod(UIScreen.self, #selector(getter: UIScreen.scale)) else { return }
  let answer: @convention(block) (UIScreen) -> CGFloat = { _ in phoneScale }
  method_setImplementation(scale, imp_implementationWithBlock(answer))
}

/// Light or dark, in an active or inactive window.
struct Scene {
  let dark: Bool
  let active: Bool
  var name: String { (dark ? "dark" : "light") + (active ? "" : "-inactive") }
  /// Only a Mac window is ever inactive.
  static let all = (standsAlone ? [true] : [true, false]).flatMap { active in
    [false, true].map { Scene(dark: $0, active: active) }
  }
}

/// The scene of the picture that is made now. A view that a controller has to lay out in a window
/// of its own takes its colors there, so that window has the same traits.
var drawnScene = Scene.all[0]

/// The color of an app that tints everything, when the host is given one.
var appTint: CGColor?

extension UIWindow {
  func take(_ scene: Scene) {
    if let appTint { tintColor = UIColor(cgColor: appTint) }
    traitOverrides.userInterfaceStyle = scene.dark ? .dark : .light
    traitOverrides.activeAppearance = scene.active ? .active : .inactive
    guard standsAlone else { return }
    traitOverrides.userInterfaceIdiom = .phone
    traitOverrides.displayScale = phoneScale
    traitOverrides.horizontalSizeClass = .compact
    traitOverrides.verticalSizeClass = .regular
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

/// The window's content, `scale` pixels per point, in sRGB. The bare runtime has no server that
/// draws: there the layers draw themselves, all but glass and blur. What one of them clears shows the
/// window again.
func picture(of window: UIWindow, scale: CGFloat) -> UIImage {
  let format = UIGraphicsImageRendererFormat()
  format.scale = scale
  format.preferredRange = .standard
  let content = window.subviews[0]
  return UIGraphicsImageRenderer(bounds: content.bounds, format: format).image { context in
    if standsAlone { return draw(content, in: context) }
    _ = content.drawHierarchy(in: content.bounds, afterScreenUpdates: true)
  }
}

/// The server of a device ends a box that is as round as half its side in half a circle. Layers that
/// draw themselves keep the continuous curve there, which makes a rounded square of a circle.
private func roundEnds(of layer: CALayer) {
  if layer.cornerCurve == .continuous, layer.cornerRadius >= min(layer.bounds.width, layer.bounds.height) / 2 - 0.01 {
    layer.cornerCurve = .circular
  }
  for inner in (layer.sublayers ?? []) + [layer.mask].compactMap({ $0 }) { roundEnds(of: inner) }
}

private func draw(_ content: UIView, in context: UIGraphicsImageRendererContext) {
  roundEnds(of: content.layer)
  content.layer.render(in: context.cgContext)
  content.backgroundColor?.resolvedColor(with: content.traitCollection).setFill()
  context.fill(content.bounds, blendMode: .destinationOver)
}

struct HostError: Error, CustomStringConvertible {
  let description: String
  init(_ description: String) { self.description = description }
}
