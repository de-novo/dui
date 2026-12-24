// What iOS shows only while somebody works with an application: menus, the menu of a text, the ring
// of a list that loads anew, the bars of a page that scrolls, the cursor, the selection and the
// loupe. Each page opens its own by the public call for it. What moves is stopped, so that the picture
// stands still.
import UIKit

private final class Stage: UIViewController {
  private let act: (Stage) -> Void
  init(_ act: @escaping (Stage) -> Void) {
    self.act = act
    super.init(nibName: nil, bundle: nil)
  }
  required init?(coder: NSCoder) { nil }

  private var isDone = false
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
  }
  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    guard !isDone else { return }
    isDone = true
    act(self)
  }

  /// Stops every animation of the window as it stands after some time.
  func stop(after seconds: TimeInterval) {
    DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [view] in
      guard let layer = view?.window?.layer else { return }
      layer.timeOffset = layer.convertTime(CACurrentMediaTime(), from: nil)
      layer.speed = 0
    }
  }
}

@MainActor private func block(_ width: CGFloat, _ height: CGFloat) -> UIImage {
  UIGraphicsImageRenderer(size: CGSize(width: width, height: height)).image { context in
    UIColor.black.setFill()
    context.fill(CGRect(x: 0, y: 0, width: width, height: height))
  }.withRenderingMode(.alwaysTemplate)
}

private func action(_ title: String, _ subtitle: String? = nil, image: UIImage? = nil, _ attributes: UIMenuElement.Attributes = [], state: UIMenuElement.State = .off) -> UIAction {
  UIAction(title: title, subtitle: subtitle, image: image, attributes: attributes, state: state) { _ in }
}

/// A button near the top of the page whose menu opens at once.
@MainActor private func menu(_ content: UIMenu) -> UIViewController {
  Stage { stage in
    var look = UIButton.Configuration.plain()
    look.title = "Menu"
    let button = UIButton(configuration: look)
    button.menu = content
    button.showsMenuAsPrimaryAction = true
    button.frame = CGRect(x: 40, y: 140, width: 80, height: 34)
    stage.view.addSubview(button)
    button.performPrimaryAction()
  }
}

@MainActor private func texts(in stage: Stage, _ select: NSRange) -> UITextView {
  let area = UITextView(frame: CGRect(x: 40, y: 300, width: 320, height: 90))
  area.font = .systemFont(ofSize: 17)
  area.text = "The first line of a text.\nThe second one."
  // No keyboard over the page.
  area.inputView = UIView()
  stage.view.addSubview(area)
  area.becomeFirstResponder()
  area.selectedRange = select
  return area
}

@MainActor private func page(_ style: UIScrollView.IndicatorStyle, _ ground: UIColor) -> UIViewController {
  Stage { stage in
    let page = UIScrollView(frame: CGRect(x: 40, y: 140, width: 300, height: 400))
    page.contentSize = CGSize(width: 900, height: 1600)
    page.indicatorStyle = style
    page.backgroundColor = ground
    stage.view.addSubview(page)
    page.contentOffset = CGPoint(x: 150, y: 300)
    page.flashScrollIndicators()
    stage.stop(after: 0.6)
  }
}

@MainActor private func refreshing(_ change: @escaping (UIRefreshControl) -> Void) -> UIViewController {
  Stage { stage in
    let table = UITableView(frame: CGRect(x: 0, y: 140, width: 402, height: 400))
    let ring = UIRefreshControl()
    change(ring)
    table.refreshControl = ring
    stage.view.addSubview(table)
    table.layoutIfNeeded()
    ring.beginRefreshing()
    table.contentOffset = CGPoint(x: 0, y: -ring.frame.height)
    // The bars reach the opacity that they keep after four seconds.
    stage.stop(after: 4.5)
  }
}

private let teal = UIColor(red: 0, green: 0.5, blue: 0.5, alpha: 1)

@MainActor let interactionCases: [PanelCase] = [
  PanelCase(id: "menu-plain", source: "UIMenu", isFull: true) { menu(UIMenu(children: [action("One"), action("Two"), action("Three")])) },
  PanelCase(id: "menu-titled", source: "UIMenu.title", isFull: true) { menu(UIMenu(title: "Title", children: [action("One"), action("Two")])) },
  PanelCase(id: "menu-items", source: "UIAction", isFull: true) {
    menu(UIMenu(children: [
      action("Image", image: block(20, 16)), action("Subtitle", "Second line"), action("Checked", state: .on), action("Mixed", state: .mixed),
      action("Delete", image: block(20, 16), .destructive), action("Off", nil, .disabled), UIMenu(title: "More", children: [action("Inner")]),
    ]))
  },
  PanelCase(id: "menu-sections", source: "UIMenu.Options.displayInline", isFull: true) {
    menu(UIMenu(children: [
      UIMenu(title: "Section", options: .displayInline, children: [action("One"), action("Two")]), UIMenu(options: .displayInline, children: [action("Three")]),
    ]))
  },
  PanelCase(id: "menu-icons", source: "UIAction.image", isFull: true) {
    menu(UIMenu(children: [action("Image", image: block(20, 16)), action("Tall", image: block(16, 24)), action("Plain"), UIMenu(title: "More", subtitle: "Second line", image: block(20, 16), children: [action("Inner")])]))
  },
  PanelCase(id: "menu-checks", source: "UIMenuElement.State", isFull: true) {
    menu(UIMenu(children: [action("Checked", state: .on), action("Off", nil, .disabled, state: .on), action("Plain"), action("Delete", nil, .destructive)]))
  },
  PanelCase(id: "menu-headers", source: "UIMenu.Options.displayInline", isFull: true) {
    menu(UIMenu(title: "Title", children: [
      UIMenu(title: "First", options: .displayInline, children: [action("One")]), UIMenu(title: "Second", options: .displayInline, children: [action("Two", image: block(20, 16))]),
    ]))
  },
  PanelCase(id: "menu-long", source: "UIMenuElement.title", isFull: true) {
    menu(UIMenu(children: [action("A title that is much longer than the menu is wide", "And a second line that is longer than the menu, too"), action("One")]))
  },
  PanelCase(id: "menu-small", source: "UIMenu.ElementSize.small", isFull: true) {
    menu(UIMenu(children: [
      UIMenu(options: .displayInline, preferredElementSize: .small, children: (0..<4).map { action("\($0)", image: block(20, 16)) }), action("One"),
    ]))
  },
  PanelCase(id: "menu-medium", source: "UIMenu.ElementSize.medium", isFull: true) {
    menu(UIMenu(children: [
      UIMenu(options: .displayInline, preferredElementSize: .medium, children: ["Copy", "Share", "Mark"].map { action($0, image: block(20, 16)) }), action("One"),
    ]))
  },
  PanelCase(id: "menu-palette", source: "UIMenu.Options.displayAsPalette", isFull: true) {
    menu(UIMenu(children: [
      UIMenu(options: [.displayInline, .displayAsPalette], children: (0..<5).map { action("\($0)", image: block(16, 16), state: $0 == 1 ? .on : .off) }), action("One"),
    ]))
  },
  PanelCase(id: "edit-menu", source: "UIEditMenuInteraction", isFull: true) {
    Stage { stage in
      let interaction = UIEditMenuInteraction(delegate: EditMenu.shared)
      stage.view.addInteraction(interaction)
      interaction.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: CGPoint(x: 201, y: 400)))
    }
  },
  PanelCase(id: "text-cursor", source: "UIStandardTextCursorView", isFull: true) {
    Stage { stage in
      for (at, color) in [nil, teal].enumerated() {
        let cursor = UIStandardTextCursorView()
        if let color { cursor.tintColor = color }
        cursor.frame = CGRect(x: 60 + CGFloat(at) * 40, y: 200, width: 2, height: 21)
        cursor.isBlinking = false
        stage.view.addSubview(cursor)
      }
      _ = texts(in: stage, NSRange(location: 4, length: 0))
      stage.stop(after: 0.3)
    }
  },
  PanelCase(id: "text-selection", source: "UITextSelectionDisplayInteraction", isFull: true) {
    Stage { _ = texts(in: $0, NSRange(location: 4, length: 25)) }
  },
  PanelCase(id: "text-loupe", source: "UITextLoupeSession", isFull: true) {
    Stage { stage in
      let area = texts(in: stage, NSRange(location: 4, length: 0))
      EditMenu.shared.loupe = UITextLoupeSession.begin(at: CGPoint(x: 100, y: 20), fromSelectionWidgetView: nil, in: area)
    }
  },
  PanelCase(id: "scroll-indicators", source: "UIScrollView.flashScrollIndicators()", isFull: true) { page(.default, .systemBackground) },
  PanelCase(id: "scroll-indicators-white", source: "UIScrollView.IndicatorStyle.white", isFull: true) { page(.white, teal) },
  PanelCase(id: "scroll-indicators-black", source: "UIScrollView.IndicatorStyle.black", isFull: true) { page(.black, teal) },
  PanelCase(id: "refresh", source: "UIRefreshControl", isFull: true) { refreshing { _ in } },
  PanelCase(id: "refresh-titled", source: "UIRefreshControl.attributedTitle", isFull: true) { refreshing { $0.attributedTitle = NSAttributedString(string: "Loading") } },
  PanelCase(id: "refresh-tinted", source: "UIRefreshControl.tintColor", isFull: true) { refreshing { $0.tintColor = teal } },
]

@MainActor private final class EditMenu: NSObject, @preconcurrency UIEditMenuInteractionDelegate {
  static let shared = EditMenu()
  /// The loupe lasts as long as somebody holds it.
  var loupe: UITextLoupeSession?
  func editMenuInteraction(_ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
    UIMenu(children: [action("Cut"), action("Copy"), action("Paste")])
  }
}
