// The reference host of the panels of iOS: an application for the simulator that opens one panel,
// named by DUI_PANEL, over an empty page, and writes where the panel and its texts stand. The
// picture is taken from outside, because other processes draw most of these panels.
import UIKit

private struct Facts: Encodable {
  struct Rect: Encodable {
    let x, y, width, height: Double
    init(_ rect: CGRect) {
      let round = { (value: CGFloat) in (Double(value) * 1000).rounded() / 1000 }
      (x, y, width, height) = (round(rect.minX), round(rect.minY), round(rect.width), round(rect.height))
    }
  }
  struct Label: Encodable {
    let text: String
    let frame: Rect
    let size: Double
    let weight: Double
  }
  let source: String
  let frame: Rect
  let labels: [Label]
}

@MainActor private func labels(in view: UIView) -> [Facts.Label] {
  guard !view.isHidden, view.alpha > 0 else { return [] }
  let own = (view as? UILabel).map { label in
    let traits = label.font.fontDescriptor.object(forKey: .traits) as? [UIFontDescriptor.TraitKey: Any]
    return Facts.Label(text: label.text ?? "", frame: .init(label.convert(label.bounds, to: nil)), size: Double(label.font.pointSize), weight: (traits?[.weight] as? Double) ?? 0)
  }
  return (own.map { [$0] } ?? []) + view.subviews.flatMap { labels(in: $0) }
}

private final class Page: UIViewController {
  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    guard presentedViewController == nil, let one = (panelCases + sheetCases + barCases + columnCases + popoverCases + knobCases + statusBarCases + edgeCases + fileCases + partCases).first(where: { $0.id == ProcessInfo.processInfo.environment["DUI_PANEL"] }) else { return }
    let panel = one.make()
    if one.isFull { panel.modalPresentationStyle = .fullScreen }
    present(panel, animated: false)
    DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
      // What a page opens itself, such as a popover, stands in its place.
      let shown: UIView = panel.presentedViewController?.view ?? panel.view
      let facts = Facts(source: one.source, frame: .init(shown.convert(shown.bounds, to: nil)), labels: labels(in: shown))
      let place = URL(fileURLWithPath: NSHomeDirectory() + "/Documents/\(one.id).json")
      try? JSONEncoder().encode(facts).write(to: place)
    }
  }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?
  func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
    guard let scene = scene as? UIWindowScene else { return }
    let page = Page()
    page.view.backgroundColor = .systemBackground
    window = UIWindow(windowScene: scene)
    window?.rootViewController = page
    window?.makeKeyAndVisible()
  }
}

final class Delegate: UIResponder, UIApplicationDelegate {
  func application(_ application: UIApplication, configurationForConnecting session: UISceneSession, options: UIScene.ConnectionOptions) -> UISceneConfiguration {
    let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
    configuration.delegateClass = SceneDelegate.self
    return configuration
  }
}

// What UIKit throws ends the application, so its reason is written first.
NSSetUncaughtExceptionHandler { exception in
  let id = ProcessInfo.processInfo.environment["DUI_PANEL"] ?? "page"
  let reason = exception.reason ?? exception.name.rawValue
  try? reason.write(toFile: NSHomeDirectory() + "/Documents/\(id).txt", atomically: true, encoding: .utf8)
}
MainActor.assumeIsolated {
  if let one = sceneCases.first(where: { $0.id == ProcessInfo.processInfo.environment["DUI_PANEL"] }) {
    one.start()
  } else {
    _ = UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
  }
}
