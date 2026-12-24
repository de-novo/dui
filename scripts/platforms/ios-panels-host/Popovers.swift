// Popovers with their arrow at each side, on a page of their own that opens them. An iPhone shows a
// popover as a sheet unless its delegate says otherwise.
import UIKit

private final class Stay: NSObject, UIPopoverPresentationControllerDelegate {
  static let shared = Stay()
  func adaptivePresentationStyle(for controller: UIPresentationController, traitCollection: UITraitCollection) -> UIModalPresentationStyle { .none }
}

/// A ground of the application in place of the one of the system: plain blocks.
private final class Ground: UIPopoverBackgroundView {
  private let (body, arrow) = (UIView(), UIView())
  private var (offset, direction) = (CGFloat(0), UIPopoverArrowDirection.up)
  override var arrowOffset: CGFloat { get { offset } set { offset = newValue; setNeedsLayout() } }
  override var arrowDirection: UIPopoverArrowDirection { get { direction } set { direction = newValue; setNeedsLayout() } }
  override static func arrowHeight() -> CGFloat { 16 }
  override static func arrowBase() -> CGFloat { 30 }
  override static func contentViewInsets() -> UIEdgeInsets { UIEdgeInsets(top: 8, left: 8, bottom: 8, right: 8) }
  override func layoutSubviews() {
    super.layoutSubviews()
    if body.superview == nil {
      (body.backgroundColor, arrow.backgroundColor) = (UIColor(red: 1, green: 0.8, blue: 0, alpha: 1), UIColor(red: 0, green: 0.4, blue: 0.8, alpha: 1))
      addSubview(body)
      addSubview(arrow)
    }
    body.frame = bounds.inset(by: UIEdgeInsets(top: 16, left: 0, bottom: 0, right: 0))
    arrow.frame = CGRect(x: bounds.midX + offset - 15, y: 0, width: 30, height: 16)
  }
}

private final class Opener: UIViewController {
  var opens: (Opener, UIPopoverPresentationController) -> Void = { _, _ in }
  let anchor = UIView()
  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    guard presentedViewController == nil else { return }
    let content = UIViewController()
    let label = UILabel(frame: CGRect(x: 20, y: 40, width: 100, height: 24))
    label.text = "Popover"
    content.view.addSubview(label)
    content.preferredContentSize = CGSize(width: 200, height: 120)
    content.modalPresentationStyle = .popover
    guard let popover = content.popoverPresentationController else { return }
    popover.delegate = Stay.shared
    opens(self, popover)
    present(content, animated: false)
  }
}

/// A page with a block at `place`, from which the popover opens.
@MainActor private func opener(at place: CGRect, _ change: @escaping (UIPopoverPresentationController) -> Void) -> UIViewController {
  let page = Opener()
  page.view.backgroundColor = .systemBackground
  page.anchor.frame = place
  page.anchor.backgroundColor = UIColor(red: 0, green: 128 / 255, blue: 128 / 255, alpha: 1)
  page.view.addSubview(page.anchor)
  page.opens = { page, popover in
    popover.sourceView = page.anchor
    popover.sourceRect = page.anchor.bounds
    change(popover)
  }
  return page
}

@MainActor private func fromBar() -> UIViewController {
  let page = Opener()
  page.view.backgroundColor = .systemBackground
  let item = UIBarButtonItem(title: "More", style: .plain, target: nil, action: nil)
  page.navigationItem.rightBarButtonItem = item
  page.opens = { _, popover in popover.sourceItem = item }
  return UINavigationController(rootViewController: page)
}

private let middle = CGRect(x: 181, y: 417, width: 40, height: 40)

@MainActor let popoverCases: [PanelCase] = [
  PanelCase(id: "popover-up", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { opener(at: middle) { $0.permittedArrowDirections = .up } },
  PanelCase(id: "popover-down", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { opener(at: middle) { $0.permittedArrowDirections = .down } },
  PanelCase(id: "popover-left", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { opener(at: CGRect(x: 40, y: 417, width: 40, height: 40)) { $0.permittedArrowDirections = .left } },
  PanelCase(id: "popover-right", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { opener(at: CGRect(x: 322, y: 417, width: 40, height: 40)) { $0.permittedArrowDirections = .right } },
  PanelCase(id: "popover-corner", source: "UIPopoverPresentationController.sourceRect", isFull: true) { opener(at: CGRect(x: 20, y: 200, width: 40, height: 40)) { $0.permittedArrowDirections = .up } },
  PanelCase(id: "popover-part", source: "UIPopoverPresentationController.sourceRect", isFull: true) {
    opener(at: CGRect(x: 101, y: 380, width: 200, height: 100)) { ($0.permittedArrowDirections, $0.sourceRect) = (.up, CGRect(x: 0, y: 0, width: 100, height: 50)) }
  },
  PanelCase(id: "popover-no-arrow", source: "UIPopoverPresentationController.permittedArrowDirections", isFull: true) { opener(at: middle) { $0.permittedArrowDirections = [] } },
  PanelCase(id: "popover-item", source: "UIPopoverPresentationController.sourceItem", isFull: true) { fromBar() },
  PanelCase(id: "popover-ground", source: "UIPopoverPresentationController.popoverBackgroundViewClass", isFull: true) {
    opener(at: middle) { ($0.permittedArrowDirections, $0.popoverBackgroundViewClass) = (.up, Ground.self) }
  },
]
