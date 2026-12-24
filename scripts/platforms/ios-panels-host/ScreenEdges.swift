// What the system draws at the edges of the screen as a page asks for it: without the status bar, and
// without the line at the bottom that leads home.
import UIKit

private final class Edged: UIViewController {
  var (hidesBar, hidesHome) = (false, false)
  override var prefersStatusBarHidden: Bool { hidesBar }
  override var prefersHomeIndicatorAutoHidden: Bool { hidesHome }
}

@MainActor private func page(_ color: UIColor, _ change: (Edged) -> Void) -> UIViewController {
  let page = Edged()
  page.view.backgroundColor = color
  change(page)
  return page
}
private let sky = UIColor(red: 0.8, green: 0.9, blue: 1, alpha: 1)

@MainActor let edgeCases: [PanelCase] = [
  PanelCase(id: "status-bar-hidden", source: "UIViewController.prefersStatusBarHidden", isFull: true) { page(sky) { $0.hidesBar = true } },
  PanelCase(id: "home-indicator-hidden", source: "UIViewController.prefersHomeIndicatorAutoHidden", isFull: true) { page(sky) { $0.hidesHome = true } },
]
