// The window that the UIKit motion host draws in. No scene holds it, so nobody sees it.
import SwiftUI

typealias Window = UIWindow
typealias PlatformView = UIView
typealias PlatformImage = UIImage
typealias PlatformImageView = UIImageView

func stage(_ size: CGSize = CGSize(width: 400, height: 800), _ root: UIViewController = UIViewController()) -> Window {
  // `init(frame:)` is deprecated for windows that show; this one must never show.
  let window = UIWindow(frame: CGRect(origin: .zero, size: size))
  window.overrideUserInterfaceStyle = .light
  window.backgroundColor = .clear
  window.rootViewController = root
  window.isHidden = false
  window.layoutIfNeeded()
  return window
}

/// A window without a color that shows `view` alone.
func window(_ view: some View, _ size: CGSize) -> Window {
  let controller = UIHostingController(rootView: view)
  controller.view.backgroundColor = .clear
  controller.safeAreaRegions = []
  return stage(size, controller)
}

/// What the window shows now, with `scale` pixels for a point and nothing behind it.
func picture(_ window: Window, _ scale: CGFloat) -> Picture {
  let format = UIGraphicsImageRendererFormat()
  format.scale = scale
  format.preferredRange = .standard
  format.opaque = false
  return Picture(
    UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { _ in
      window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
    }.cgImage!)
}

/// Makes SwiftUI lay its views out, as a window in a scene does for each frame.
func layOut(_ window: Window) {
  window.rootViewController!.view.setNeedsLayout()
  window.layoutIfNeeded()
}

private final class Ticks: NSObject {
  var count = 0
  @objc func tick() { count += 1 }
}

/// Shows the moment that the host holds: SwiftUI goes on with the next frames of the display.
func showFrame(_ window: Window) {
  let ticks = Ticks()
  let link = CADisplayLink(target: ticks, selector: #selector(Ticks.tick))
  link.add(to: .main, forMode: .common)
  while ticks.count < 2 { wait(0.004) }
  link.invalidate()
  layOut(window)
}

func plainView(_ frame: CGRect, yAxis: String?) -> UIView { UIView(frame: frame) }

func layer(of view: UIView) -> CALayer { view.layer }

private let options: [String: UIView.AnimationOptions] = [
  "transitionFlipFromLeft": .transitionFlipFromLeft, "transitionFlipFromRight": .transitionFlipFromRight,
  "transitionFlipFromTop": .transitionFlipFromTop, "transitionFlipFromBottom": .transitionFlipFromBottom, "curveLinear": .curveLinear,
]

/// UIKit's own transition between the contents of a view.
func changeView(_ view: UIView, _ given: Facts, _ change: @escaping () -> Void) throws {
  let chosen = try (given["options"] as! [String]).map { option -> UIView.AnimationOptions in
    guard let found = options[option] else { throw HostError("no such option: \(option)") }
    return found
  }
  UIView.transition(with: view, duration: given["duration"] as! Double, options: UIView.AnimationOptions(chosen), animations: change)
}

/// The radius of the blur over the first content. UIKit's layers do not tell it.
func blurRadius(_ window: Window) -> Double? { nil }

func boxed(_ point: CGPoint) -> NSValue { NSValue(cgPoint: point) }

private func scrollView(_ view: UIView) -> UIScrollView? {
  (view as? UIScrollView) ?? view.subviews.lazy.compactMap(scrollView).first
}

func scroll(_ window: Window, to y: Double) throws {
  guard let scroll = scrollView(window) else { throw HostError("the scroll view is not there") }
  scroll.contentOffset.y = y
}

/// UIKit draws an effect for the time of the display link.
let symbolsGoByMachine = false

/// A symbol of the system for letters of `points`.
func symbolImage(_ name: String, _ points: Double) throws -> UIImage {
  guard let image = UIImage(systemName: name, withConfiguration: UIImage.SymbolConfiguration(pointSize: points)) else {
    throw HostError("no such symbol: \(name)")
  }
  return image
}

func symbolView(_ image: UIImage, in window: Window) -> UIImageView {
  let view = UIImageView(image: image)
  view.frame = window.bounds
  view.contentMode = .center
  view.tintColor = .black
  return view
}
