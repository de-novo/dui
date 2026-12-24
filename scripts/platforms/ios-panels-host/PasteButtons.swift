// The button that pastes in its displays and corners, one below the other. Another process draws it, so
// only the screen of a running application shows it.
import UIKit

private typealias Look = (display: UIPasteControl.DisplayMode, corners: UIButton.Configuration.CornerStyle)

private let looks: [Look] = [
  (.iconAndLabel, .dynamic), (.iconOnly, .dynamic), (.labelOnly, .dynamic), (.iconAndLabel, .small), (.iconAndLabel, .medium),
  (.iconAndLabel, .large), (.iconAndLabel, .fixed), (.iconAndLabel, .capsule),
]

private final class Pasting: UIViewController {
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    // Something to paste: without it the button is disabled.
    UIPasteboard.general.string = "Text"
    pasteConfiguration = UIPasteConfiguration(forAccepting: NSString.self)
    for (at, look) in looks.enumerated() { add(look, at: at) }
  }

  private func add(_ look: Look, at: Int) {
    let configuration = UIPasteControl.Configuration()
    configuration.displayMode = look.display
    configuration.cornerStyle = look.corners
    let button = UIPasteControl(configuration: configuration)
    button.target = self
    button.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(button)
    NSLayoutConstraint.activate([
      button.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 40),
      button.topAnchor.constraint(equalTo: view.topAnchor, constant: 100 + CGFloat(at) * 80),
    ])
  }
}

@MainActor let pasteCases: [PanelCase] = [
  PanelCase(id: "paste-buttons", source: "UIPasteControl.Configuration", isFull: true) { Pasting() },
]
