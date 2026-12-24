// The button that pastes in its displays and corners, one below the other. Another process draws it, so
// only the screen of a running application shows it.
import SwiftUI
import UIKit

private typealias Look = (display: UIPasteControl.DisplayMode, corners: UIButton.Configuration.CornerStyle)

private let looks: [Look] = [
  (.iconAndLabel, .dynamic), (.iconOnly, .dynamic), (.labelOnly, .dynamic), (.iconAndLabel, .small), (.iconAndLabel, .medium),
  (.iconAndLabel, .large), (.iconAndLabel, .fixed), (.iconAndLabel, .capsule),
]

/// The button of SwiftUI in the same rows, beside those of UIKit.
private struct PasteColumn: View {
  private let button = PasteButton(payloadType: String.self) { _ in }
  private var all: [AnyView] {
    [
      AnyView(button), AnyView(button.labelStyle(.iconOnly)), AnyView(button.labelStyle(.titleOnly)), AnyView(button.buttonBorderShape(.capsule)),
      AnyView(button.buttonBorderShape(.roundedRectangle)), AnyView(button.buttonBorderShape(.roundedRectangle(radius: 12))),
      AnyView(button.tint(Color(.sRGB, red: 0, green: 128 / 255, blue: 128 / 255))), AnyView(button.controlSize(.large)),
    ]
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 0) { ForEach(all.indices, id: \.self) { at in all[at].frame(height: 80, alignment: .top) } }
  }
}

private final class Pasting: UIViewController {
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    // Something to paste: without it the button is disabled.
    UIPasteboard.general.string = "Text"
    pasteConfiguration = UIPasteConfiguration(forAccepting: NSString.self)
    for (at, look) in looks.enumerated() { add(look, at: at) }
    let column = UIHostingController(rootView: PasteColumn().fixedSize())
    addChild(column)
    view.addSubview(column.view)
    column.view.frame = CGRect(origin: CGPoint(x: 220, y: 100), size: column.view.intrinsicContentSize)
    column.didMove(toParent: self)
  }

  private func add(_ look: Look, at: Int) {
    let configuration = UIPasteControl.Configuration()
    configuration.displayMode = look.display
    configuration.cornerStyle = look.corners
    place(configuration, for: self, in: view, at: at)
  }
}

/// Puts a button that pastes into `target` in the row `at` of a page.
@MainActor private func place(_ configuration: UIPasteControl.Configuration, for target: UIPasteConfigurationSupporting?, in view: UIView, at: Int) {
  let button = UIPasteControl(configuration: configuration)
  button.target = target
  button.translatesAutoresizingMaskIntoConstraints = false
  view.addSubview(button)
  NSLayoutConstraint.activate([
    button.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 40),
    button.topAnchor.constraint(equalTo: view.topAnchor, constant: 100 + CGFloat(at) * 80),
  ])
}

/// What an application sets on the button besides: nothing it could paste into, colors, a radius and
/// the side of the icon.
private final class PastingOtherwise: UIViewController {
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    UIPasteboard.general.string = "Text"
    pasteConfiguration = UIPasteConfiguration(forAccepting: NSString.self)
    place(UIPasteControl.Configuration(), for: nil, in: view, at: 0)
    let settings: [(UIPasteControl.Configuration) -> Void] = [
      { $0.baseBackgroundColor = UIColor(red: 0, green: 128 / 255, blue: 128 / 255, alpha: 1) },
      { ($0.baseBackgroundColor, $0.baseForegroundColor) = (UIColor(red: 1, green: 221 / 255, blue: 0, alpha: 1), .black) },
      { ($0.cornerStyle, $0.cornerRadius) = (.fixed, 10) },
      { $0.imagePlacement = .trailing },
      { $0.imagePlacement = .top },
      { $0.imagePlacement = .bottom },
    ]
    for (at, set) in settings.enumerated() {
      let configuration = UIPasteControl.Configuration()
      set(configuration)
      place(configuration, for: self, in: view, at: at + 1)
    }
  }
}

@MainActor let pasteCases: [PanelCase] = [
  PanelCase(id: "paste-buttons", source: "UIPasteControl.Configuration", isFull: true) { Pasting() },
  PanelCase(id: "paste-buttons-set", source: "UIPasteControl.Configuration", isFull: true) { PastingOtherwise() },
]
