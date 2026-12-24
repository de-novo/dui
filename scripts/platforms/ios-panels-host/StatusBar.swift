// The status bar of a screen, whose marks a view controller asks to be black or white, and the sheets
// of actions of the older class, which can be told to be black.
import UIKit

private final class Under: UIViewController {
  let style: UIStatusBarStyle
  let color: UIColor
  init(_ style: UIStatusBarStyle, _ color: UIColor) {
    (self.style, self.color) = (style, color)
    super.init(nibName: nil, bundle: nil)
  }
  required init?(coder: NSCoder) { nil }

  override var preferredStatusBarStyle: UIStatusBarStyle { style }
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = color
    // Tells the screen from the empty page.
    let block = UIView(frame: CGRect(x: 151, y: 400, width: 100, height: 40))
    block.backgroundColor = .systemGray
    view.addSubview(block)
  }
}

private final class Acting: UIViewController {
  let style: UIActionSheetStyle
  init(_ style: UIActionSheetStyle) {
    self.style = style
    super.init(nibName: nil, bundle: nil)
  }
  required init?(coder: NSCoder) { nil }

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
  }
  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    let sheet = UIActionSheet(title: "Title", delegate: nil, cancelButtonTitle: "Cancel", destructiveButtonTitle: "Delete")
    sheet.addButton(withTitle: "One")
    sheet.actionSheetStyle = style
    sheet.show(in: view)
  }
}

private let blue = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)

@MainActor let statusBarCases: [PanelCase] = [
  PanelCase(id: "status-bar", source: "UIViewController.preferredStatusBarStyle", isFull: true) { Under(.default, .systemBackground) },
  PanelCase(id: "status-bar-light", source: "UIStatusBarStyle.lightContent", isFull: true) { Under(.lightContent, blue) },
  PanelCase(id: "status-bar-dark", source: "UIStatusBarStyle.darkContent", isFull: true) { Under(.darkContent, blue) },
  PanelCase(id: "action-sheet-older", source: "UIActionSheet", isFull: true) { Acting(.automatic) },
  PanelCase(id: "action-sheet-older-black", source: "UIActionSheet.actionSheetStyle", isFull: true) { Acting(.blackTranslucent) },
  PanelCase(id: "action-sheet-older-opaque", source: "UIActionSheet.actionSheetStyle", isFull: true) { Acting(.blackOpaque) },
]
