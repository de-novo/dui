// A popover, which an iPhone shows as a bubble only when the application asks for it. It stands at a
// block in the middle of the page.
import UIKit

private final class Asking: UIViewController, UIPopoverPresentationControllerDelegate {
  let shown = UIViewController()
  let change: (UIPopoverPresentationController, UIView) -> Void
  private let source = UIView(frame: CGRect(x: 151, y: 400, width: 100, height: 40))

  init(_ change: @escaping (UIPopoverPresentationController, UIView) -> Void) {
    self.change = change
    super.init(nibName: nil, bundle: nil)
  }
  required init?(coder: NSCoder) { nil }

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    source.backgroundColor = .systemGray
    view.addSubview(source)
    let text = UILabel(frame: CGRect(x: 20, y: 40, width: 120, height: 24))
    text.text = "Inside"
    shown.view.addSubview(text)
    shown.preferredContentSize = CGSize(width: 200, height: 120)
  }
  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    shown.modalPresentationStyle = .popover
    guard let place = shown.popoverPresentationController else { return }
    place.delegate = self
    place.sourceView = source
    change(place, source)
    present(shown, animated: false)
  }
  func adaptivePresentationStyle(for controller: UIPresentationController, traitCollection: UITraitCollection) -> UIModalPresentationStyle { .none }
}

@MainActor private func popover(_ change: @escaping (UIPopoverPresentationController, UIView) -> Void = { _, _ in }) -> UIViewController { Asking(change) }

@MainActor let popoverCases: [PanelCase] = [
  PanelCase(id: "popover", source: "UIPopoverPresentationController.sourceView", isFull: true) { popover() },
  PanelCase(id: "popover-up", source: "UIPopoverPresentationController.arrowDirection", isFull: true) { popover { place, _ in place.permittedArrowDirections = .up } },
  PanelCase(id: "popover-down", source: "UIPopoverPresentationController.arrowDirection", isFull: true) { popover { place, _ in place.permittedArrowDirections = .down } },
  PanelCase(id: "popover-right", source: "UIPopoverPresentationController.arrowDirection", isFull: true) { popover { place, _ in place.permittedArrowDirections = .left; place.sourceRect = CGRect(x: -100, y: 0, width: 40, height: 40) } },
  PanelCase(id: "popover-left", source: "UIPopoverPresentationController.arrowDirection", isFull: true) { popover { place, _ in place.permittedArrowDirections = .right; place.sourceRect = CGRect(x: 160, y: 0, width: 40, height: 40) } },
  PanelCase(id: "popover-bare", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { popover { place, _ in place.permittedArrowDirections = [] } },
  PanelCase(id: "popover-rect", source: "UIPopoverPresentationController.sourceRect", isFull: true) {
    popover { place, source in
      place.permittedArrowDirections = .up
      place.sourceRect = CGRect(x: -100, y: 0, width: 40, height: 100)
    }
  },
  PanelCase(id: "popover-color", source: "UIPopoverPresentationController.backgroundColor", isFull: true) {
    popover { place, _ in
      place.permittedArrowDirections = .up
      place.backgroundColor = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)
    }
  },
]
