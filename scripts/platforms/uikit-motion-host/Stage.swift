// The window that the motion host draws in. No scene holds it, so nobody sees it.
import UIKit

typealias Facts = [String: Any]

/// Lets the application run: animations go on and layouts happen.
func wait(_ seconds: Double) {
  RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
}

func stage(_ size: CGSize = CGSize(width: 400, height: 800), _ root: UIViewController = UIViewController()) -> UIWindow {
  // `init(frame:)` is deprecated for windows that show; this one must never show.
  let window = UIWindow(frame: CGRect(origin: .zero, size: size))
  window.overrideUserInterfaceStyle = .light
  window.rootViewController = root
  window.isHidden = false
  window.layoutIfNeeded()
  return window
}

func rounded(_ value: Double, _ places: Double = 1e4) -> Double {
  (value * places).rounded() / places
}

struct HostError: Error, CustomStringConvertible {
  let description: String
  init(_ description: String) { self.description = description }
}
