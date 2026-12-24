// What the system draws at the edges of the screen as a page asks for it: the time and the marks of
// the status bar, and the line at the bottom that leads home.
import UIKit

private final class Edged: UIViewController {
  var bar = UIStatusBarStyle.default
  var (hidesBar, hidesHome) = (false, false)
  override var preferredStatusBarStyle: UIStatusBarStyle { bar }
  override var prefersStatusBarHidden: Bool { hidesBar }
  override var prefersHomeIndicatorAutoHidden: Bool { hidesHome }
}

@MainActor private func page(_ color: UIColor, _ change: (Edged) -> Void) -> UIViewController {
  let page = Edged()
  page.view.backgroundColor = color
  change(page)
  return page
}
private let (sky, navy) = (UIColor(red: 0.8, green: 0.9, blue: 1, alpha: 1), UIColor(red: 0, green: 0.1, blue: 0.3, alpha: 1))

@MainActor let edgeCases: [PanelCase] = [
  PanelCase(id: "status-bar", source: "UIStatusBarStyle.default", isFull: true) { page(sky) { $0.bar = .default } },
  PanelCase(id: "status-bar-dark-content", source: "UIStatusBarStyle.darkContent", isFull: true) { page(sky) { $0.bar = .darkContent } },
  PanelCase(id: "status-bar-light-content", source: "UIStatusBarStyle.lightContent", isFull: true) { page(navy) { $0.bar = .lightContent } },
  PanelCase(id: "status-bar-hidden", source: "UIViewController.prefersStatusBarHidden", isFull: true) { page(sky) { $0.hidesBar = true } },
  PanelCase(id: "home-indicator-hidden", source: "UIViewController.prefersHomeIndicatorAutoHidden", isFull: true) { page(sky) { $0.hidesHome = true } },
]
