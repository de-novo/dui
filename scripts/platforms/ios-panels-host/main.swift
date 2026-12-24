// The reference host of the panels of iOS: an application for the simulator that opens one panel
// after the other over an empty page, and writes where the panel and its texts stand. The picture is
// taken from outside, because other processes draw most of these panels. It asks for a panel by its
// name in Documents/ask.txt, so that the application is opened once: `<number> <name>`, or
// `<number> page` for the page alone.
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

private let documents = URL(fileURLWithPath: NSHomeDirectory() + "/Documents/")
/// The panel that is asked for now, for the reason of an exception.
nonisolated(unsafe) private var asked = "page"
@MainActor private var allCases: [PanelCase] {
  panelCases + sheetCases + barCases + columnCases + popoverCases + knobCases + statusBarCases + pasteCases + glassCases
    + interactionCases + edgeCases + fileCases + partCases
}

private final class Page: UIViewController {
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    guard presentedViewController == nil else { return }
    let name = asked
    guard let one = allCases.first(where: { $0.id == name }) else { return write(view, source: "", as: name) }
    let panel = one.make()
    if one.isFull { panel.modalPresentationStyle = .fullScreen }
    present(panel, animated: false)
    DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
      // What a page opens itself, such as a popover, stands in its place.
      self.write(panel.presentedViewController?.view ?? panel.view, source: one.source, as: name)
    }
  }

  private func write(_ view: UIView, source: String, as name: String) {
    guard name == asked else { return }
    let facts = Facts(source: source, frame: .init(view.convert(view.bounds, to: nil)), labels: labels(in: view))
    try? JSONEncoder().encode(facts).write(to: documents.appendingPathComponent("\(name).json"), options: .atomic)
  }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?
  private var question = ""
  private var clock: Timer?

  func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
    guard let scene = scene as? UIWindowScene else { return }
    show("page", in: scene)
    clock = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
      MainActor.assumeIsolated { self?.look(in: scene) }
    }
  }

  private func look(in scene: UIWindowScene) {
    guard let next = try? String(contentsOf: documents.appendingPathComponent("ask.txt"), encoding: .utf8), next != question,
          let name = next.split(separator: " ").last else { return }
    question = next
    show(String(name), in: scene)
  }

  /// A window of its own for every panel: nothing that the one before opened stays.
  private func show(_ name: String, in scene: UIWindowScene) {
    asked = name
    let before = scene.windows
    let next = UIWindow(windowScene: scene)
    next.rootViewController = Page()
    next.makeKeyAndVisible()
    window = next
    for old in before {
      old.isHidden = true
      old.rootViewController = nil
      old.windowScene = nil
    }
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
  let reason = exception.reason ?? exception.name.rawValue
  try? reason.write(toFile: NSHomeDirectory() + "/Documents/\(asked).txt", atomically: true, encoding: .utf8)
}
MainActor.assumeIsolated {
  if let one = sceneCases.first(where: { $0.id == ProcessInfo.processInfo.environment["DUI_PANEL"] }) {
    one.start()
  } else {
    _ = UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
  }
}
