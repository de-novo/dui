// The app that runs on an iOS simulator for what Mac Catalyst does not show: items that snap, pages
// that turn, bars that flash, scroll views under a finger, the keyboard, focus and the tilt of the
// device, and materials. scripts/platforms/uikit-simulator.mjs builds it, Touch.swift moves the finger, and
// the app writes what it saw to `out.json` in its documents. It uses public API only.
import UIKit

typealias Facts = [String: Any]

func rounded(_ value: CGFloat) -> Double { (Double(value) * 1e4).rounded() / 1e4 }

@MainActor func pause(_ seconds: Double) async { try? await Task.sleep(for: .seconds(seconds)) }

@MainActor final class Record {
  static let shared = Record()
  private(set) var facts: Facts = [:]
  private let file = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("out.json")

  /// A second launch goes on with what the first one saw.
  func open() { facts = (try? JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? Facts) ?? [:] }

  func write(_ name: String, _ value: Any) {
    facts[name] = value
    try! JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys]).write(to: file)
  }
}

/// Calls its body for each frame of the display with the seconds since it began.
@MainActor final class Frames: NSObject {
  private var link: CADisplayLink?
  private var body: (Double) -> Void = { _ in }
  private var start = 0.0

  func begin(_ body: @escaping (Double) -> Void) {
    (self.body, start) = (body, CACurrentMediaTime())
    link = CADisplayLink(target: self, selector: #selector(tick))
    link!.add(to: .main, forMode: .common)
  }

  func end() { link?.invalidate() }
  @objc private func tick() { body(link!.targetTimestamp - start) }

  static func during(_ seconds: Double, _ body: @escaping (Double) -> Void) async {
    let frames = Frames()
    frames.begin(body)
    await pause(seconds)
    frames.end()
  }
}

/// What Core Animation was given for a layer.
func animations(of layer: CALayer) -> [Facts] {
  (layer.animationKeys() ?? []).compactMap { key in
    guard let animation = layer.animation(forKey: key) as? CABasicAnimation else { return nil }
    var found: Facts = ["key": key, "duration": animation.duration, "delay": animation.beginTime == 0 ? 0 : animation.beginTime - CACurrentMediaTime()]
    if let spring = animation as? CASpringAnimation {
      found["spring"] = ["mass": spring.mass, "stiffness": spring.stiffness, "damping": spring.damping, "velocity": spring.initialVelocity]
    } else if let curve = animation.timingFunction {
      var ends = [Float](repeating: 0, count: 4)
      curve.getControlPoint(at: 1, values: &ends)
      ends.withUnsafeMutableBufferPointer { curve.getControlPoint(at: 2, values: $0.baseAddress! + 2) }
      found["bezier"] = ends.map { rounded(CGFloat($0)) }
    }
    return found
  }
}

/// A label that Touch.swift waits for.
@MainActor func marked(_ name: String, _ view: UIView) -> UIView {
  let label = UILabel(frame: CGRect(x: 0, y: 40, width: 10, height: 10))
  label.text = "."
  label.accessibilityIdentifier = name
  view.addSubview(label)
  return label
}

/// What the app measures, in this order.
@MainActor private let steps: [(String, @MainActor (UIViewController) async -> Void)] = [
  ("snaps", { _ in await snaps() }), ("pages", { await pages($0, "pages") }), ("pagesRightToLeft", { await pages($0, "pagesRightToLeft") }),
  ("flash", flash), ("zooms", zooms), ("sections", sections), ("keyboard", keyboard), ("alongside", alongside), ("tilts", { _ in tilts() }),
  ("materials", materials), ("knobs", knobs), ("focus", focus), ("touches", { touched($0) }),
]

final class Delegate: UIResponder, UIApplicationDelegate, UIWindowSceneDelegate {
  var window: UIWindow?

  func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
    let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
    configuration.delegateClass = Delegate.self
    return configuration
  }

  func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
    let window = UIWindow(windowScene: scene as! UIWindowScene)
    let root = UIViewController()
    root.view.backgroundColor = .white
    window.rootViewController = root
    window.makeKeyAndVisible()
    self.window = window
    Task { @MainActor in
      await pause(1.5)
      // The steps that Touch.swift asks for add to what earlier launches saw.
      let asked = ProcessInfo.processInfo.environment["STEPS"]?.split(separator: ",").map(String.init) ?? []
      Record.shared.open()
      Record.shared.write("window", [window.bounds.width, window.bounds.height, window.screen.scale])
      for (name, step) in steps where asked.contains(name) { await step(root) }
      _ = marked("ready", root.view)
    }
  }
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
